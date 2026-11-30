//! Carte officielle toujours affichée (image fortnite-api + points d'intérêt).
//!
//! La carte est chargée une fois, au démarrage, et reste affichée en
//! permanence : aucun état vide « démo », aucun contour inventé. En cas
//! d'échec réseau, le message d'erreur de l'API est affiché tel quel.

use iced::widget::{canvas, column, container, image, row, scrollable, text, Space};
use iced::{mouse, Alignment, Color, Element, Length, Point, Rectangle, Size, Task, Theme};

use crate::app::Shared;
use crate::core::api;
use crate::core::log::Level;
use crate::theme::{self, Palette};
use crate::ui;

pub struct State {
    pub map: Option<api::GameMap>,
    pub image: Option<image::Handle>,
    pub busy: bool,
    pub error: Option<String>,
    pub updated: Option<String>,
    pub latency: u128,
}

impl Default for State {
    fn default() -> Self {
        Self {
            map: None,
            image: None,
            busy: false,
            error: None,
            updated: None,
            latency: 0,
        }
    }
}

#[derive(Debug, Clone)]
pub enum Message {
    Refresh,
    Loaded(api::Outcome<api::GameMap>),
    Image(Result<Vec<u8>, String>),
}

pub fn update(state: &mut State, message: Message, shared: &Shared) -> Task<Message> {
    match message {
        Message::Refresh => {
            if state.busy {
                return Task::none();
            }
            state.busy = true;
            state.error = None;
            shared.note(Level::Net, "chargement de la carte officielle");
            let api = shared.api.clone();
            Task::perform(api.game_map(), Message::Loaded)
        }
        Message::Loaded(outcome) => {
            state.busy = false;
            state.latency = outcome.ms;
            match outcome.result {
                Ok(map) => {
                    shared.note(
                        Level::Net,
                        format!("carte: {} lieux relevés ({} ms)", map.pois.len(), outcome.ms),
                    );
                    state.updated = Some(crate::core::hms(crate::core::unix_now()));
                    let url = map.image_url.clone();
                    state.map = Some(map);
                    match url {
                        Some(url) => {
                            let api = shared.api.clone();
                            Task::perform(api.fetch_png(url), Message::Image)
                        }
                        None => Task::none(),
                    }
                }
                Err(err) => {
                    shared.note(Level::Warn, format!("carte indisponible: {err}"));
                    state.error = Some(err);
                    Task::none()
                }
            }
        }
        Message::Image(result) => {
            match result {
                Ok(png) => state.image = Some(image::Handle::from_bytes(png)),
                Err(err) => {
                    shared.note(Level::Warn, format!("fond de carte: {err}"));
                    state.error = Some(err);
                }
            }
            Task::none()
        }
    }
}

/// Panneau complet : carte dessinée + légende numérotée des lieux.
pub fn panel<'a, M: 'a>(
    state: &'a State,
    p: Palette,
    scale: f32,
    canvas_height: f32,
    title: &'a str,
) -> Element<'a, M> {
    let pois: &[api::MapPoi] = state
        .map
        .as_ref()
        .map(|map| map.pois.as_slice())
        .unwrap_or(&[]);

    let drawing = canvas(MapCanvas {
        image: state.image.clone(),
        pois,
        accent: p.accent(),
        grid: p.border(),
        surface: p.surface_hi(),
        label: p.fg(),
    })
    .width(Length::Fill)
    .height(Length::Fixed(canvas_height));

    let mut legend = column![].spacing(3);
    if pois.is_empty() {
        legend = legend.push(ui::hint(
            if state.busy {
                "chargement de la carte officielle…"
            } else {
                "aucun lieu renvoyé par l'API"
            },
            p,
            scale,
        ));
    } else {
        for chunk in pois.chunks(4) {
            let mut line = row![].spacing(14);
            let start = pois
                .iter()
                .position(|candidate| std::ptr::eq(candidate, &chunk[0]))
                .unwrap_or(0);
            for (offset, poi) in chunk.iter().enumerate() {
                let number = start + offset + 1;
                line = line.push(
                    row![
                        container(
                            text(format!("{number:02}"))
                                .size(8.5)
                                .font(theme::MONO_BOLD)
                                .line_height(theme::LINE)
                                .color(p.on_accent()),
                        )
                        .padding([1, 6])
                        .style(move |_| container::Style {
                            background: Some(p.accent().into()),
                            border: iced::Border {
                                radius: 999.0.into(),
                                ..iced::Border::default()
                            },
                            ..container::Style::default()
                        }),
                        text(poi.name.as_str())
                            .size(10.0)
                            .font(theme::MONO)
                            .line_height(theme::LINE)
                            .color(p.muted()),
                    ]
                    .spacing(6)
                    .align_y(Alignment::Center),
                );
            }
            legend = legend.push(line);
        }
    }

    let meta = if let Some(err) = &state.error {
        format!("erreur · {err}")
    } else if let Some(at) = &state.updated {
        format!("{at} · {} lieux", pois.len())
    } else {
        "fortnite-api /v1/map".to_string()
    };

    ui::panel(
        column![
            ui::panel_header(title, meta.clone(), p, scale),
            Space::new().height(Length::Fixed(10.0)),
            drawing,
            Space::new().height(Length::Fixed(10.0)),
            scrollable(legend).height(Length::Fixed(92.0)),
        ]
        .spacing(0),
        p,
    )
}

struct MapCanvas<'a> {
    image: Option<image::Handle>,
    pois: &'a [api::MapPoi],
    accent: Color,
    grid: Color,
    surface: Color,
    label: Color,
}

impl<M> canvas::Program<M> for MapCanvas<'_> {
    type State = ();

    fn draw(
        &self,
        _state: &Self::State,
        renderer: &iced::Renderer,
        _theme: &Theme,
        bounds: Rectangle,
        _cursor: mouse::Cursor,
    ) -> Vec<canvas::Geometry> {
        let mut frame = canvas::Frame::new(renderer, bounds.size());

        // Carré centré : l'image officielle est carrée (2048 × 2048).
        let side = bounds.width.min(bounds.height);
        let origin = Point::new(
            (bounds.width - side) / 2.0,
            (bounds.height - side) / 2.0,
        );
        let area = Rectangle::new(origin, Size::new(side, side));

        match &self.image {
            Some(handle) => frame.draw_image(area, canvas::Image::new(handle.clone())),
            None => {
                frame.fill_rectangle(origin, Size::new(side, side), self.surface);
                for step in 1..8 {
                    let t = step as f32 / 8.0;
                    let stroke = canvas::Stroke::default()
                        .with_color(self.grid)
                        .with_width(1.0);
                    frame.stroke(
                        &canvas::Path::line(
                            Point::new(origin.x + side * t, origin.y),
                            Point::new(origin.x + side * t, origin.y + side),
                        ),
                        stroke,
                    );
                    frame.stroke(
                        &canvas::Path::line(
                            Point::new(origin.x, origin.y + side * t),
                            Point::new(origin.x + side, origin.y + side * t),
                        ),
                        stroke,
                    );
                }
            }
        }

        // Repères numérotés, alignés sur la légende.
        for (index, poi) in self.pois.iter().enumerate() {
            let center = Point::new(
                origin.x + poi.x * side,
                origin.y + poi.y * side,
            );
            frame.fill(&canvas::Path::circle(center, 8.0), self.accent);
            frame.fill_text(canvas::Text {
                content: format!("{:02}", index + 1),
                // Décalage manuel : centre du texte sur le repère.
                position: Point::new(center.x - 4.5, center.y - 5.0),
                color: Color::WHITE,
                size: 8.0.into(),
                font: theme::MONO_BOLD,
                ..canvas::Text::default()
            });
            let _ = self.label;
        }

        vec![frame.into_geometry()]
    }
}

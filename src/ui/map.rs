//! Carte officielle toujours affichée : navigation à la souris, zoom et noms
//! des points d'intérêt.
//!
//! La carte est chargée une fois, au démarrage, et reste affichée en
//! permanence : aucun état vide « démo », aucun contour inventé. Le dessin est
//! borné au cadre de la carte (`Frame::with_clip`) : aucun repère ne peut
//! déborder sur les autres panneaux.

use iced::widget::canvas::{self, Action};
use iced::widget::text::{Alignment as TextAlignment, Wrapping};
use iced::widget::{button, column, container, row, scrollable, text, Space};
use iced::{
    alignment, mouse, Alignment, Color, Element, Length, Point, Rectangle, Size, Task, Theme,
};

use crate::app::Shared;
use crate::core::api;
use crate::core::log::Level;
use crate::theme::{self, Palette};
use crate::ui;

/// Zoom minimal : la carte entière est visible.
const MIN_ZOOM: f32 = 1.0;
/// Zoom maximal : un lieu occupe une bonne partie du cadre.
const MAX_ZOOM: f32 = 8.0;

pub struct State {
    pub map: Option<api::GameMap>,
    pub image: Option<iced::widget::image::Handle>,
    pub busy: bool,
    pub error: Option<String>,
    pub updated: Option<String>,
    pub latency: u128,
    /// Zoom courant (1 = carte entière).
    pub zoom: f32,
    /// Point de la carte (0..1) affiché au centre du cadre.
    pub center: Point,
    /// Noms affichés à côté des repères (masqués sur les petites cartes).
    pub show_names: bool,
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
            zoom: MIN_ZOOM,
            center: Point::new(0.5, 0.5),
            show_names: true,
        }
    }
}

#[derive(Debug, Clone)]
pub enum Message {
    Refresh,
    Loaded(api::Outcome<api::GameMap>),
    Image(Result<Vec<u8>, String>),
    /// Nouveau cadrage émis par la carte (glisser / molette).
    SetView { center: Point, zoom: f32 },
    /// Zoom relatif demandé par les boutons.
    Zoom(f32),
    ResetView,
    ToggleNames,
}

/// Empêche la carte de laisser apparaître du vide sur les bords.
fn clamped_center(center: Point, zoom: f32) -> Point {
    let half = (0.5 / zoom).min(0.5);
    Point::new(
        center.x.clamp(half, 1.0 - half),
        center.y.clamp(half, 1.0 - half),
    )
}

fn clamped_zoom(zoom: f32) -> f32 {
    zoom.clamp(MIN_ZOOM, MAX_ZOOM)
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
                            Task::perform(api.fetch_png(url, 1100), Message::Image)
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
                Ok(png) => state.image = Some(iced::widget::image::Handle::from_bytes(png)),
                Err(err) => {
                    shared.note(Level::Warn, format!("fond de carte: {err}"));
                    state.error = Some(err);
                }
            }
            Task::none()
        }
        Message::SetView { center, zoom } => {
            state.zoom = clamped_zoom(zoom);
            state.center = clamped_center(center, state.zoom);
            Task::none()
        }
        Message::Zoom(factor) => {
            state.zoom = clamped_zoom(state.zoom * factor);
            state.center = clamped_center(state.center, state.zoom);
            Task::none()
        }
        Message::ResetView => {
            state.zoom = MIN_ZOOM;
            state.center = Point::new(0.5, 0.5);
            Task::none()
        }
        Message::ToggleNames => {
            state.show_names = !state.show_names;
            Task::none()
        }
    }
}

/// Panneau complet : carte dessinée, commandes de zoom et légende numérotée.
pub fn panel<'a>(
    state: &'a State,
    p: Palette,
    scale: f32,
    canvas_height: f32,
    title: &'a str,
) -> Element<'a, Message> {
    let pois: &[api::MapPoi] = state
        .map
        .as_ref()
        .map(|map| map.pois.as_slice())
        .unwrap_or(&[]);

    let drawing = iced::widget::canvas(MapCanvas {
        image: state.image.clone(),
        pois,
        zoom: state.zoom,
        center: state.center,
        show_names: state.show_names,
        accent: p.accent(),
        grid: p.border(),
        surface: p.surface_hi(),
        label: p.fg(),
    })
    .width(Length::Fill)
    .height(Length::Fixed(canvas_height));

    let mut legend = column![].spacing(4);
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
        for (row_index, chunk) in pois.chunks(4).enumerate() {
            let mut line = row![].spacing(10);
            for (offset, poi) in chunk.iter().enumerate() {
                let number = row_index * 4 + offset + 1;
                line = line.push(
                    container(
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
                                .size(9.5)
                                .font(theme::MONO)
                                .line_height(theme::LINE)
                                .color(p.muted())
                                .wrapping(Wrapping::WordOrGlyph)
                                .width(Length::Fill),
                        ]
                        .spacing(6)
                        .align_y(Alignment::Center),
                    )
                    .width(Length::FillPortion(1)),
                );
            }
            // Colonnes manquantes : garde un alignement régulier.
            for _ in chunk.len()..4 {
                line = line.push(Space::new().width(Length::FillPortion(1)));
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

    let controls = row![
        small_button("−", p, Message::Zoom(1.0 / 1.35)),
        small_button("+", p, Message::Zoom(1.35)),
        small_button("RESET", p, Message::ResetView),
        small_button(
            if state.show_names { "NOMS ON" } else { "NOMS OFF" },
            p,
            Message::ToggleNames
        ),
    ]
    .spacing(4)
    .align_y(Alignment::Center);

    ui::panel(
        column![
            row![
                ui::panel_header(title, meta.clone(), p, scale),
                Space::new().width(Length::Fixed(8.0)),
                controls,
            ]
            .align_y(Alignment::Center),
            Space::new().height(Length::Fixed(6.0)),
            ui::hint(
                format!(
                    "molette = zoom · glisser = deplacer · zoom x{:.1}",
                    state.zoom
                ),
                p,
                scale * 0.9,
            ),
            Space::new().height(Length::Fixed(6.0)),
            drawing,
            Space::new().height(Length::Fixed(8.0)),
            scrollable(legend).height(Length::Fixed(78.0)),
        ]
        .spacing(0),
        p,
    )
}

fn small_button<'a>(label: &'a str, p: Palette, on_press: Message) -> Element<'a, Message> {
    button(
        text(label)
            .size(9.0)
            .font(theme::MONO_BOLD)
            .line_height(theme::LINE)
            .color(p.fg()),
    )
    .padding([4, 8])
    .style(theme::ghost(p))
    .on_press(on_press)
    .into()
}

struct MapCanvas<'a> {
    image: Option<iced::widget::image::Handle>,
    pois: &'a [api::MapPoi],
    zoom: f32,
    center: Point,
    show_names: bool,
    accent: Color,
    grid: Color,
    surface: Color,
    label: Color,
}

#[derive(Default)]
struct DragState {
    dragging: bool,
    last: Option<Point>,
}

impl canvas::Program<Message> for MapCanvas<'_> {
    type State = DragState;

    fn update(
        &self,
        state: &mut Self::State,
        event: &iced::Event,
        bounds: Rectangle,
        cursor: mouse::Cursor,
    ) -> Option<Action<Message>> {
        let iced::Event::Mouse(event) = event else {
            return None;
        };

        let side = bounds.width.min(bounds.height).max(1.0);
        let origin = Point::new(
            (bounds.width - side) / 2.0,
            (bounds.height - side) / 2.0,
        );
        let view_center = Point::new(origin.x + side / 2.0, origin.y + side / 2.0);

        match event {
            mouse::Event::ButtonPressed(mouse::Button::Left) => {
                if cursor.position_over(bounds).is_none() {
                    return None;
                }
                state.dragging = true;
                state.last = cursor.position_in(bounds);
                Some(Action::capture())
            }
            mouse::Event::ButtonReleased(mouse::Button::Left) => {
                if state.dragging {
                    state.dragging = false;
                    state.last = None;
                    Some(Action::capture())
                } else {
                    None
                }
            }
            mouse::Event::CursorMoved { position } => {
                if !state.dragging {
                    return None;
                }
                let local = Point::new(position.x - bounds.x, position.y - bounds.y);
                let previous = state.last.replace(local)?;
                let map_size = side * self.zoom;
                let next = Point::new(
                    self.center.x - (local.x - previous.x) / map_size,
                    self.center.y - (local.y - previous.y) / map_size,
                );
                Some(
                    Action::publish(Message::SetView {
                        center: clamped_center(next, self.zoom),
                        zoom: self.zoom,
                    })
                    .and_capture(),
                )
            }
            mouse::Event::WheelScrolled { delta } => {
                let amount = match delta {
                    mouse::ScrollDelta::Lines { y, .. } => *y,
                    mouse::ScrollDelta::Pixels { y, .. } => *y / 40.0,
                };
                if amount.abs() < f32::EPSILON {
                    return None;
                }
                let factor = if amount > 0.0 { 1.2 } else { 1.0 / 1.2 };
                let next_zoom = clamped_zoom(self.zoom * factor);
                let Some(local) = cursor.position_in(bounds) else {
                    return Some(
                        Action::publish(Message::Zoom(factor)).and_capture(),
                    );
                };
                // Zoom ancré sous le curseur.
                let map_size = side * self.zoom;
                let anchor = Point::new(
                    self.center.x + (local.x - view_center.x) / map_size,
                    self.center.y + (local.y - view_center.y) / map_size,
                );
                let next_map_size = side * next_zoom;
                let next_center = Point::new(
                    anchor.x - (local.x - view_center.x) / next_map_size,
                    anchor.y - (local.y - view_center.y) / next_map_size,
                );
                Some(
                    Action::publish(Message::SetView {
                        center: clamped_center(next_center, next_zoom),
                        zoom: next_zoom,
                    })
                    .and_capture(),
                )
            }
            _ => None,
        }
    }

    fn draw(
        &self,
        _state: &Self::State,
        renderer: &iced::Renderer,
        _theme: &Theme,
        bounds: Rectangle,
        _cursor: mouse::Cursor,
    ) -> Vec<canvas::Geometry> {
        let mut frame = canvas::Frame::new(renderer, bounds.size());

        // Cadre carré centré : l'image officielle est carrée (2048 × 2048).
        let side = bounds.width.min(bounds.height).max(1.0);
        let origin = Point::new(
            (bounds.width - side) / 2.0,
            (bounds.height - side) / 2.0,
        );
        let area = Rectangle::new(origin, Size::new(side, side));
        let view_center = Point::new(origin.x + side / 2.0, origin.y + side / 2.0);

        // Tout le dessin est borné au cadre : rien ne peut déborder ailleurs.
        frame.with_clip(area, |frame| {
            let map_size = side * self.zoom;
            let map_origin = Point::new(
                view_center.x - self.center.x * map_size,
                view_center.y - self.center.y * map_size,
            );

            match &self.image {
                Some(handle) => frame.draw_image(
                    Rectangle::new(map_origin, Size::new(map_size, map_size)),
                    canvas::Image::new(handle.clone()),
                ),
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

            // Repères proportionnels à la carte : jamais plus gros que le lieu.
            let radius = (map_size * 0.010).clamp(3.0, 9.0);
            let labels = self.show_names && map_size >= 360.0;

            for (index, poi) in self.pois.iter().enumerate() {
                let center = Point::new(
                    map_origin.x + poi.x * map_size,
                    map_origin.y + poi.y * map_size,
                );
                if !area.contains(center) {
                    continue;
                }
                frame.fill(&canvas::Path::circle(center, radius), self.accent);

                if radius >= 5.5 {
                    frame.fill_text(canvas::Text {
                        content: format!("{:02}", index + 1),
                        position: center,
                        color: Color::WHITE,
                        size: (radius * 1.15).into(),
                        font: theme::MONO_BOLD,
                        align_x: TextAlignment::Center,
                        align_y: alignment::Vertical::Center,
                        ..canvas::Text::default()
                    });
                }

                if labels {
                    let width = poi.name.chars().count() as f32 * 5.4 + 12.0;
                    let pill = Rectangle::new(
                        Point::new(center.x + radius + 4.0, center.y - 8.0),
                        Size::new(width, 16.0),
                    );
                    frame.fill(
                        &canvas::Path::rounded_rectangle(
                            pill.position(),
                            pill.size(),
                            8.0.into(),
                        ),
                        Color { a: 0.82, ..self.surface },
                    );
                    frame.fill_text(canvas::Text {
                        content: poi.name.clone(),
                        position: Point::new(pill.x + 6.0, center.y),
                        color: self.label,
                        size: 9.0.into(),
                        font: theme::MONO_MEDIUM,
                        align_x: TextAlignment::Left,
                        align_y: alignment::Vertical::Center,
                        ..canvas::Text::default()
                    });
                }
            }
        });

        vec![frame.into_geometry()]
    }

    fn mouse_interaction(
        &self,
        state: &Self::State,
        bounds: Rectangle,
        cursor: mouse::Cursor,
    ) -> mouse::Interaction {
        if cursor.position_over(bounds).is_none() {
            return mouse::Interaction::default();
        }
        if state.dragging {
            mouse::Interaction::Grabbing
        } else {
            mouse::Interaction::Grab
        }
    }
}

/// Position d'un repère dans le cadre, exposée pour les tests.
#[allow(dead_code)]
fn marker_point(area: Rectangle, zoom: f32, center: Point, poi: api::MapPoi) -> Point {
    let map_size = area.width * zoom;
    let origin = Point::new(
        area.x + area.width / 2.0 - center.x * map_size,
        area.y + area.height / 2.0 - center.y * map_size,
    );
    Point::new(origin.x + poi.x * map_size, origin.y + poi.y * map_size)
}

//! Carte officielle toujours affichée : navigation à la souris, zoom et noms
//! des points d'intérêt.
//!
//! Le fond de carte est découpé en mémoire à la taille exacte du cadre, puis
//! affiché par un widget `image` : sa zone de dessin coïncide toujours avec sa
//! mise en page, donc rien ne peut déborder sur les autres panneaux, quel que
//! soit le backend de rendu (aucune dépendance au rognage des couches).
//!
//! La carte remplit toute la surface disponible : au zoom 1 le plus grand côté
//! est entièrement visible, l'autre est rogné et peut être déplacé. Une toile
//! d'entrée sans aucun tracé capte le glisser et la molette.

use std::cell::RefCell;

use iced::widget::canvas::{self, Action};
use iced::widget::image::Handle;
use iced::widget::text::Wrapping;
use iced::widget::{button, column, container, image, responsive, row, scrollable, text, Space};
use iced::{
    mouse, Alignment, Color, ContentFit, Element, Length, Padding, Point, Rectangle, Size, Task,
    Theme,
};

use crate::app::Shared;
use crate::core::api;
use crate::core::log::Level;
use crate::theme::{self, Palette};
use crate::ui;

/// Zoom minimal : la carte couvre entièrement le cadre.
const MIN_ZOOM: f32 = 1.0;
/// Zoom maximal : un lieu occupe une bonne partie du cadre.
const MAX_ZOOM: f32 = 8.0;
/// Hauteur fixe de la légende numérotée.
const LEGEND_HEIGHT: f32 = 92.0;
/// Diamètre d'un repère.
const MARKER: f32 = 18.0;

/// Fond de carte décodé, gardé en mémoire pour le découpage.
#[derive(Debug, Clone)]
pub struct Source {
    width: u32,
    height: u32,
    pixels: Vec<u8>,
}

/// Zone du fond de carte réellement affichée, en pixels source.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Crop {
    x: u32,
    y: u32,
    width: u32,
    height: u32,
}

pub struct State {
    pub map: Option<api::GameMap>,
    pub busy: bool,
    pub error: Option<String>,
    pub updated: Option<String>,
    pub latency: u128,
    /// Génération de chargement : une image ou une carte périmée est ignorée.
    request: u64,
    /// Zoom courant (1 = carte entière rognée au cadre).
    pub zoom: f32,
    /// Point de la carte (0..1) affiché au centre du cadre.
    pub center: Point,
    /// Noms affichés à côté des repères.
    pub show_names: bool,
    /// Fond de carte décodé (aucune texture GPU conservée : le découpage se
    /// fait à la demande, à la taille du cadre).
    source: Option<Source>,
    /// Dernier découpage produit, réutilisé tant que la vue ne change pas.
    crop: RefCell<Option<(Crop, Handle)>>,
    /// Dernière taille connue du cadre (renseignée pendant la mise en page).
    viewport: std::cell::Cell<Size>,
}

impl Default for State {
    fn default() -> Self {
        Self {
            map: None,
            busy: false,
            error: None,
            updated: None,
            latency: 0,
            request: 0,
            zoom: MIN_ZOOM,
            center: Point::new(0.5, 0.5),
            show_names: true,
            source: None,
            crop: RefCell::new(None),
            viewport: std::cell::Cell::new(Size::new(640.0, 360.0)),
        }
    }
}

#[derive(Debug, Clone)]
pub enum Message {
    Refresh,
    Loaded(u64, api::Outcome<api::GameMap>),
    Image(u64, Result<Vec<u8>, String>),
    /// Fond de carte décodé hors du thread d'interface.
    Decoded(u64, Result<Source, String>),
    /// Nouveau cadrage émis par la carte (glisser / molette).
    SetView { center: Point, zoom: f32 },
    /// Zoom relatif demandé par les boutons.
    Zoom(f32),
    ResetView,
    ToggleNames,
}

/// Décode un PNG en pixels RGBA bruts, prêts à être découpés.
fn decode(bytes: Vec<u8>) -> Result<Source, String> {
    let decoded =
        ::image::load_from_memory(&bytes).map_err(|err| format!("décodage image: {err}"))?;
    let rgba = decoded.to_rgba8();
    let (width, height) = rgba.dimensions();
    Ok(Source {
        width: width.max(1),
        height: height.max(1),
        pixels: rgba.into_raw(),
    })
}

/// Fraction de carte visible horizontalement et verticalement.
fn visible(size: Size, zoom: f32) -> (f32, f32) {
    let width = size.width.max(1.0);
    let height = size.height.max(1.0);
    let span = width.max(height) * zoom.max(MIN_ZOOM);
    ((width / span).min(1.0), (height / span).min(1.0))
}

fn clamp_axis(value: f32, visible: f32) -> f32 {
    if visible >= 1.0 {
        0.5
    } else {
        value.clamp(visible / 2.0, 1.0 - visible / 2.0)
    }
}

/// Empêche la carte de laisser apparaître du vide sur les bords.
fn clamp_center(center: Point, size: Size, zoom: f32) -> Point {
    let (vw, vh) = visible(size, zoom);
    Point::new(clamp_axis(center.x, vw), clamp_axis(center.y, vh))
}

fn clamp_zoom(zoom: f32) -> f32 {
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
            state.request += 1;
            let run = state.request;
            shared.note(Level::Net, "chargement de la carte officielle");
            let api = shared.api.clone();
            Task::perform(api.game_map(), move |outcome| Message::Loaded(run, outcome))
        }
        Message::Loaded(run, outcome) => {
            if run != state.request {
                return Task::none();
            }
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
                            Task::perform(api.fetch_png(url, 1600), move |bytes| {
                                Message::Image(run, bytes)
                            })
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
        Message::Image(run, Ok(bytes)) => {
            if run != state.request {
                return Task::none();
            }
            // Décodage hors du runtime : aucun worker Tokio immobilisé.
            Task::perform(crate::core::blocking(move || decode(bytes)), move |result| {
                Message::Decoded(run, result.and_then(|decoded| decoded))
            })
        }
        Message::Image(run, Err(err)) => {
            if run != state.request {
                return Task::none();
            }
            shared.note(Level::Warn, format!("fond de carte: {err}"));
            state.error = Some(err);
            Task::none()
        }
        Message::Decoded(run, result) => {
            if run != state.request {
                return Task::none();
            }
            match result {
                Ok(source) => {
                    state.source = Some(source);
                    *state.crop.borrow_mut() = None;
                }
                Err(err) => {
                    shared.note(Level::Warn, format!("fond de carte: {err}"));
                    state.error = Some(err);
                }
            }
            Task::none()
        }
        Message::SetView { center, zoom } => {
            state.zoom = clamp_zoom(zoom);
            state.center = clamp_center(center, state.viewport.get(), state.zoom);
            Task::none()
        }
        Message::Zoom(factor) => {
            state.zoom = clamp_zoom(state.zoom * factor);
            state.center = clamp_center(state.center, state.viewport.get(), state.zoom);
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

#[cfg(feature = "snapshot")]
impl State {
    /// Charge le fond de carte depuis des octets PNG (rendu hors écran).
    pub fn set_background(&mut self, bytes: Vec<u8>) -> Result<(), String> {
        let source = decode(bytes)?;
        self.source = Some(source);
        *self.crop.borrow_mut() = None;
        Ok(())
    }
}

/// Découpe le fond de carte à la vue courante (copie de lignes, sans
/// redimensionnement : la mise à l'échelle est faite par le GPU).
fn cropped(state: &State, crop: Crop) -> Option<Handle> {
    let mut cache = state.crop.borrow_mut();
    if let Some((key, handle)) = cache.as_ref() {
        if *key == crop {
            return Some(handle.clone());
        }
    }
    let source = state.source.as_ref()?;
    let mut pixels = Vec::with_capacity((crop.width * crop.height * 4) as usize);
    for row in 0..crop.height {
        let start = (((crop.y + row) * source.width + crop.x) * 4) as usize;
        let end = start + (crop.width * 4) as usize;
        if end > source.pixels.len() {
            return None;
        }
        pixels.extend_from_slice(&source.pixels[start..end]);
    }
    let handle = Handle::from_rgba(crop.width, crop.height, pixels);
    *cache = Some((crop, handle.clone()));
    Some(handle)
}

/// Zone source visible pour un cadre donné, dans les limites du fond.
fn crop_for(state: &State, size: Size, zoom: f32, center: Point) -> Option<Crop> {
    let source = state.source.as_ref()?;
    let (vw, vh) = visible(size, zoom);
    let left = center.x - vw / 2.0;
    let top = center.y - vh / 2.0;
    let x = (left * source.width as f32).floor().max(0.0) as u32;
    let y = (top * source.height as f32).floor().max(0.0) as u32;
    let width = ((vw * source.width as f32).round() as u32).clamp(1, source.width.saturating_sub(x).max(1));
    let height =
        ((vh * source.height as f32).round() as u32).clamp(1, source.height.saturating_sub(y).max(1));
    Some(Crop {
        x: x.min(source.width - 1),
        y: y.min(source.height - 1),
        width,
        height,
    })
}

/// Panneau complet : carte dessinée, commandes de zoom et légende numérotée.
pub fn panel<'a>(state: &'a State, p: Palette, scale: f32, title: &'a str) -> Element<'a, Message> {
    let pois: &'a [api::MapPoi] = state
        .map
        .as_ref()
        .map(|map| map.pois.as_slice())
        .unwrap_or(&[]);

    let area = responsive(move |size| {
        state.viewport.set(size);
        map_area(state, pois, p, scale, size)
    });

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
            legend = legend.push(line.width(Length::Fill));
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

    container(
        column![
            row![
                ui::panel_header(title, meta, p, scale),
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
            area,
            Space::new().height(Length::Fixed(8.0)),
            scrollable(legend)
                .width(Length::Fill)
                .height(Length::Fixed(LEGEND_HEIGHT)),
        ]
        .height(Length::Fill),
    )
    .padding(18)
    .width(Length::Fill)
    .height(Length::Fill)
    .style(theme::card(p))
    .into()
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

/// Cadre de carte : fond découpé, repères positionnés, toile d'entrée au-dessus.
fn map_area<'a>(
    state: &'a State,
    pois: &'a [api::MapPoi],
    p: Palette,
    scale: f32,
    size: Size,
) -> Element<'a, Message> {
    let width = size.width.max(1.0);
    let height = size.height.max(1.0);
    let zoom = clamp_zoom(state.zoom);
    let center = clamp_center(state.center, size, zoom);
    let (vw, vh) = visible(size, zoom);
    let left = center.x - vw / 2.0;
    let top = center.y - vh / 2.0;

    let mut layer = iced::widget::Stack::new()
        .width(Length::Fixed(width))
        .height(Length::Fixed(height))
        .clip(true);

    let background: Element<'a, Message> = match crop_for(state, size, zoom, center)
        .and_then(|crop| cropped(state, crop))
    {
        Some(handle) => image(handle)
            .content_fit(ContentFit::Fill)
            .width(Length::Fixed(width))
            .height(Length::Fixed(height))
            .into(),
        None => container(ui::hint(
            if state.busy {
                "chargement de la carte officielle…"
            } else {
                "fond de carte indisponible · repères seuls"
            },
            p,
            scale,
        ))
        .width(Length::Fixed(width))
        .height(Length::Fixed(height))
        .center_x(Length::Fixed(width))
        .center_y(Length::Fixed(height))
        .style(move |_| container::Style {
            background: Some(p.inset().into()),
            border: iced::Border {
                radius: 14.0.into(),
                color: p.border(),
                width: 1.0,
            },
            ..container::Style::default()
        })
        .into(),
    };
    layer = layer.push(background);

    let with_labels = state.show_names && width >= 380.0;
    // Étiquettes posées sans chevauchement : les noms restent lisibles.
    let mut placed: Vec<Rectangle> = Vec::new();
    for (index, poi) in pois.iter().enumerate() {
        let x = (poi.x - left) / vw * width;
        let y = (poi.y - top) / vh * height;
        if !(0.0..=width).contains(&x) || !(0.0..=height).contains(&y) {
            continue;
        }

        let label_width = poi.name.chars().count() as f32 * 5.1 + 16.0;
        let label_box = Rectangle {
            x: x + MARKER / 2.0 + 4.0,
            y: y - 9.0,
            width: label_width,
            height: 18.0,
        };
        let show_label = with_labels
            && label_box.x + label_box.width <= width
            && !placed.iter().any(|other| intersects(other, &label_box));
        if show_label {
            placed.push(label_box);
        }

        layer = layer.push(marker(
            index + 1,
            poi.name.as_str(),
            x,
            y,
            width,
            height,
            show_label,
            p,
        ));
    }

    layer = layer.push(
        iced::widget::canvas(MapInput { zoom, center })
            .width(Length::Fill)
            .height(Length::Fill),
    );

    layer.into()
}

fn intersects(a: &Rectangle, b: &Rectangle) -> bool {
    a.x < b.x + b.width && b.x < a.x + a.width && a.y < b.y + b.height && b.y < a.y + a.height
}

#[allow(clippy::too_many_arguments)]
fn marker<'a>(
    number: usize,
    name: &'a str,
    x: f32,
    y: f32,
    width: f32,
    height: f32,
    labels: bool,
    p: Palette,
) -> Element<'a, Message> {
    let left = (x - MARKER / 2.0).clamp(0.0, (width - MARKER).max(0.0));
    let top = (y - MARKER / 2.0).clamp(0.0, (height - MARKER).max(0.0));

    let badge = container(
        text(format!("{number:02}"))
            .size(8.0)
            .font(theme::MONO_BOLD)
            .line_height(theme::LINE)
            .color(p.on_accent()),
    )
    .width(Length::Fixed(MARKER))
    .height(Length::Fixed(MARKER))
    .center_x(Length::Fixed(MARKER))
    .center_y(Length::Fixed(MARKER))
    .style(move |_| container::Style {
        background: Some(p.accent().into()),
        border: iced::Border {
            color: p.bg(),
            width: 1.5,
            radius: 999.0.into(),
        },
        ..container::Style::default()
    });

    let mut content = row![badge].align_y(Alignment::Center);
    if labels {
        content = content.push(Space::new().width(Length::Fixed(4.0)));
        content = content.push(
            container(
                text(name)
                    .size(9.0)
                    .font(theme::MONO_MEDIUM)
                    .line_height(theme::LINE)
                    .color(p.fg()),
            )
            .padding([2, 6])
            .style(move |_| container::Style {
                background: Some(Color { a: 0.88, ..p.surface_hi() }.into()),
                border: iced::Border {
                    color: p.border(),
                    width: 1.0,
                    radius: 6.0.into(),
                },
                ..container::Style::default()
            }),
        );
    }

    container(content)
        .width(Length::Fixed(width))
        .height(Length::Fixed(height))
        .padding(Padding {
            top,
            right: 0.0,
            bottom: 0.0,
            left,
        })
        .into()
}

/// Toile d'entrée : capte le glisser et la molette, ne dessine rien.
struct MapInput {
    zoom: f32,
    center: Point,
}

#[derive(Default)]
struct DragState {
    dragging: bool,
    last: Option<Point>,
}

impl canvas::Program<Message> for MapInput {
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

        let size = bounds.size();
        let span = size.width.max(size.height).max(1.0) * self.zoom;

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
                let next = Point::new(
                    self.center.x - (local.x - previous.x) / span,
                    self.center.y - (local.y - previous.y) / span,
                );
                Some(
                    Action::publish(Message::SetView {
                        center: clamp_center(next, size, self.zoom),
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
                let next_zoom = clamp_zoom(self.zoom * factor);
                let Some(local) = cursor.position_in(bounds) else {
                    return Some(Action::publish(Message::Zoom(factor)).and_capture());
                };
                // Zoom ancré sous le curseur.
                let anchor = Point::new(
                    self.center.x + (local.x - size.width / 2.0) / span,
                    self.center.y + (local.y - size.height / 2.0) / span,
                );
                let next_span = size.width.max(size.height).max(1.0) * next_zoom;
                let next_center = Point::new(
                    anchor.x - (local.x - size.width / 2.0) / next_span,
                    anchor.y - (local.y - size.height / 2.0) / next_span,
                );
                Some(
                    Action::publish(Message::SetView {
                        center: clamp_center(next_center, size, next_zoom),
                        zoom: next_zoom,
                    })
                    .and_capture(),
                )
            }
            _ => None,
        }
    }

    /// Aucune géométrie : le fond et les repères sont des widgets du `stack`.
    fn draw(
        &self,
        _state: &Self::State,
        _renderer: &iced::Renderer,
        _theme: &Theme,
        _bounds: Rectangle,
        _cursor: mouse::Cursor,
    ) -> Vec<canvas::Geometry> {
        Vec::new()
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cover_zoom_fills_the_frame() {
        let size = Size::new(800.0, 400.0);
        let (vw, vh) = visible(size, 1.0);
        assert!((vw - 1.0).abs() < f32::EPSILON);
        assert!((vh - 0.5).abs() < f32::EPSILON);
    }

    #[test]
    fn center_is_clamped_inside_the_map() {
        let size = Size::new(800.0, 400.0);
        let center = clamp_center(Point::new(0.05, 0.95), size, 1.0);
        assert!((center.x - 0.5).abs() < f32::EPSILON);
        assert!((center.y - 0.75).abs() < f32::EPSILON);
    }
}

//! Vues de FORT_CORE + boîte à outils de mise en page « Warm Obsidian Glass ».
//!
//! Tous les libellés sont centrés verticalement dans un conteneur de hauteur
//! fixe : aucune zone de clic ne peut se retrouver décalée par rapport à son
//! texte, quel que soit l'interligne réel de la police.

pub mod dashboard;
pub mod header;
pub mod map;
pub mod optimizer;
pub mod settings;
pub mod tracker;
pub mod training;
pub mod utilities;

use iced::widget::text::IntoFragment;
use iced::widget::{button, container, row, text, Space};
use iced::{Alignment, Element, Length};

use crate::theme::{self, Palette};

/// Hauteur des libellés de bouton (garantit l'alignement texte / zone clic).
pub const LABEL_H: f32 = 30.0;

/// Titre de section.
pub fn heading<'a, M: 'a>(label: impl IntoFragment<'a>, p: Palette, scale: f32) -> Element<'a, M> {
    text(label)
        .size(19.0 * scale)
        .font(theme::MONO_BOLD)
        .line_height(theme::LINE)
        .color(p.fg())
        .into()
}

/// Texte secondaire.
pub fn dim<'a, M: 'a>(label: impl IntoFragment<'a>, p: Palette, scale: f32) -> Element<'a, M> {
    text(label)
        .size(11.0 * scale)
        .font(theme::MONO)
        .line_height(theme::LINE)
        .color(p.muted())
        .into()
}

/// Texte tertiaire, plus petit (méta, unités).
pub fn hint<'a, M: 'a>(label: impl IntoFragment<'a>, p: Palette, scale: f32) -> Element<'a, M> {
    text(label)
        .size(10.0 * scale)
        .font(theme::MONO)
        .line_height(theme::LINE)
        .color(p.dim())
        .into()
}

/// Micro-libellé en pastille.
pub fn tag<'a, M: 'a>(label: impl IntoFragment<'a>, p: Palette, active: bool) -> Element<'a, M> {
    container(
        text(label)
            .size(9.5)
            .font(theme::MONO_MEDIUM)
            .line_height(theme::LINE)
            .color(if active { p.accent() } else { p.muted() }),
    )
    .padding([3, 9])
    .style(theme::chip(p, active))
    .into()
}

/// Pastille colorée libre (progression, alerte).
pub fn badge<'a, M: 'a>(
    label: impl IntoFragment<'a>,
    p: Palette,
    color: iced::Color,
) -> Element<'a, M> {
    let _ = p;
    container(
        text(label)
            .size(9.5)
            .font(theme::MONO_MEDIUM)
            .line_height(theme::LINE)
            .color(color),
    )
    .padding([3, 9])
    .style(move |_| container::Style {
        background: Some(iced::Color { a: 0.16, ..color }.into()),
        border: iced::Border {
            color: iced::Color { a: 0.55, ..color },
            width: 1.0,
            radius: theme::R_PILL.into(),
        },
        ..container::Style::default()
    })
    .into()
}

/// Décode un PNG/JPEG en texture RGBA.
///
/// Contrairement à `Handle::from_bytes`, dont la mesure est asynchrone, une
/// texture RGBA est mesurée immédiatement : la première frame est déjà juste.
pub fn decode_image(bytes: Vec<u8>) -> Result<iced::widget::image::Handle, String> {
    let decoded =
        ::image::load_from_memory(&bytes).map_err(|err| format!("décodage image: {err}"))?;
    let rgba = decoded.to_rgba8();
    let (width, height) = rgba.dimensions();
    Ok(iced::widget::image::Handle::from_rgba(
        width,
        height,
        rgba.into_raw(),
    ))
}

/// Panneau arrondi.
pub fn panel<'a, M: 'a>(content: impl Into<Element<'a, M>>, p: Palette) -> Element<'a, M> {
    container(content)
        .padding(18)
        .width(Length::Fill)
        .style(theme::card(p))
        .into()
}

/// En-tête de bloc : titre à gauche, méta à droite.
pub fn panel_header<'a, M: 'a>(
    title: impl IntoFragment<'a>,
    meta: impl IntoFragment<'a>,
    p: Palette,
    scale: f32,
) -> Element<'a, M> {
    row![
        text(title)
            .size(13.0 * scale)
            .font(theme::MONO_BOLD)
            .line_height(theme::LINE)
            .color(p.fg()),
        Space::new().width(Length::Fill),
        text(meta)
            .size(10.0 * scale)
            .font(theme::MONO)
            .line_height(theme::LINE)
            .color(p.dim()),
    ]
    .align_y(Alignment::Center)
    .into()
}

/// Contenu de bouton : texte centré dans une hauteur fixe.
fn label_box<'a, M: 'a>(
    label: impl IntoFragment<'a>,
    size: f32,
    color: iced::Color,
) -> Element<'a, M> {
    container(
        text(label)
            .size(size)
            .font(theme::MONO_MEDIUM)
            .line_height(theme::LINE)
            .color(color),
    )
    .height(Length::Fixed(LABEL_H))
    .align_y(Alignment::Center)
    .into()
}

/// Bouton secondaire (verre).
pub fn subtle<'a, M: 'a + Clone>(
    label: impl IntoFragment<'a> + Clone,
    p: Palette,
    on_press: M,
) -> Element<'a, M> {
    let content = label_box(label, 10.5, p.muted());
    button(content)
        .padding([0, 14])
        .height(Length::Fixed(LABEL_H + 4.0))
        .style(theme::ghost(p))
        .on_press(on_press)
        .into()
}

/// Bouton pleine largeur (pavé numérique, actions de grille).
pub fn wide_button<'a, M: 'a + Clone>(
    label: impl IntoFragment<'a>,
    p: Palette,
    on_press: M,
) -> Element<'a, M> {
    button(
        container(
            text(label)
                .size(12.0)
                .font(theme::MONO_BOLD)
                .line_height(theme::LINE)
                .color(p.fg()),
        )
        .height(Length::Fixed(LABEL_H))
        .align_y(Alignment::Center)
        .align_x(Alignment::Center)
        .width(Length::Fill),
    )
    .padding([4, 0])
    .width(Length::Fill)
    .style(theme::ghost(p))
    .on_press(on_press)
    .into()
}

/// Case à cocher arrondie.
pub fn checkbox<'a, M: 'a + Clone>(
    checked: bool,
    label: &'a str,
    p: Palette,
    on_press: M,
) -> Element<'a, M> {
    let mark = container(
        text(if checked { "\u{f00c}" } else { "" })
            .size(9.0)
            .font(theme::ICON)
            .line_height(theme::LINE)
            .color(p.on_accent()),
    )
    .width(Length::Fixed(18.0))
    .height(Length::Fixed(18.0))
    .center_x(Length::Fixed(18.0))
    .center_y(Length::Fixed(18.0))
    .style(move |_| container::Style {
        background: Some(
            if checked {
                p.accent()
            } else {
                p.glass()
            }
            .into(),
        ),
        border: iced::Border {
            color: if checked { p.accent() } else { p.border_strong() },
            width: 1.0,
            radius: 6.0.into(),
        },
        ..container::Style::default()
    });

    button(
        row![
            mark,
            text(label)
                .size(11.0)
                .font(theme::MONO)
                .line_height(theme::LINE)
                .color(if checked { p.muted() } else { p.fg() }),
        ]
        .spacing(10)
        .align_y(Alignment::Center),
    )
    .padding([5, 6])
    .width(Length::Fill)
    .style(theme::icon_button(p))
    .on_press(on_press)
    .into()
}

/// Ligne « libellé + jauge + valeur » (jauge en aplat, sans animation).
pub fn bar_row<'a, M: 'a>(label: &'a str, ratio: f32, value: String, p: Palette) -> Element<'a, M> {
    let ratio = ratio.clamp(0.0, 1.0);
    let filled = (ratio * 100.0).round().max(1.0) as u16;
    let empty = 100u16.saturating_sub(filled);

    let track = container(
        row![
            container(Space::new())
                .width(Length::FillPortion(filled))
                .height(Length::Fixed(8.0))
                .style(move |_| container::Style {
                    background: Some(p.accent().into()),
                    border: iced::Border {
                        radius: 999.0.into(),
                        ..iced::Border::default()
                    },
                    ..container::Style::default()
                }),
            Space::new().width(Length::FillPortion(empty.max(1))),
        ]
        .height(Length::Fixed(8.0)),
    )
    .width(Length::Fixed(150.0))
    .height(Length::Fixed(8.0))
    .style(move |_| container::Style {
        background: Some(iced::Color { a: 0.08, ..p.fg() }.into()),
        border: iced::Border {
            radius: 999.0.into(),
            ..iced::Border::default()
        },
        ..container::Style::default()
    });

    row![
        container(
            text(label)
                .size(10.5)
                .font(theme::MONO)
                .line_height(theme::LINE)
                .color(p.muted())
        )
        .width(Length::Fixed(118.0)),
        track,
        Space::new().width(Length::Fill),
        text(value)
            .size(11.5)
            .font(theme::MONO_BOLD)
            .line_height(theme::LINE)
            .color(p.fg()),
    ]
    .spacing(12)
    .align_y(Alignment::Center)
    .into()
}

//! Vues de FORT_CORE + petite boîte à outils de mise en page.
//!
//! Règle unique : aucun widget animé, aucune ombre, aucun arrondi. Les
//! transitions sont des inversions d'aplat immédiates.

pub mod console;
pub mod dashboard;
pub mod optimizer;
pub mod settings;
pub mod sidebar;
pub mod titlebar;
pub mod tracker;
pub mod training;
pub mod utilities;

use iced::widget::{container, text};
use iced::{Element, Length};

use crate::theme::{self, Palette};

/// Titre de section.
pub fn heading<'a, M: 'a>(label: &'a str, p: Palette, scale: f32) -> Element<'a, M> {
    text(label)
        .size(14.0 * scale)
        .font(theme::MONO_BOLD)
        .color(p.fg())
        .into()
}

/// Texte courant.
pub fn body<'a, M: 'a>(label: &'a str, p: Palette, scale: f32) -> Element<'a, M> {
    text(label)
        .size(12.0 * scale)
        .font(theme::MONO)
        .color(p.fg())
        .into()
}

/// Texte secondaire (gris #808080).
pub fn dim<'a, M: 'a>(label: &'a str, p: Palette, scale: f32) -> Element<'a, M> {
    text(label)
        .size(11.0 * scale)
        .font(theme::MONO)
        .color(p.muted())
        .into()
}

/// Micro-libellé (tags, unités).
pub fn tag<'a, M: 'a>(label: &'a str, p: Palette, active: bool) -> Element<'a, M> {
    container(
        text(label)
            .size(10.0)
            .font(theme::MONO_BOLD)
            .color(if active { p.bg() } else { p.muted() }),
    )
    .padding([2, 5])
    .style(move |_| container::Style {
        background: active.then(|| p.fg().into()),
        border: iced::Border {
            color: if active { p.fg() } else { p.border() },
            width: 1.0,
            radius: 0.0.into(),
        },
        ..container::Style::default()
    })
    .into()
}

/// Icône FontAwesome.
pub fn icon<'a, M: 'a>(glyph: &'a str, p: Palette, size: f32) -> Element<'a, M> {
    text(glyph)
        .size(size)
        .font(theme::ICON)
        .color(p.fg())
        .into()
}

/// Séparateur horizontal 1px.
pub fn rule<'a, M: 'a>(p: Palette) -> Element<'a, M> {
    container(text(""))
        .width(Length::Fill)
        .height(Length::Fixed(1.0))
        .style(move |_| container::Style {
            background: Some(p.border().into()),
            ..container::Style::default()
        })
        .into()
}

/// Bloc Bento encadré.
pub fn panel<'a, M: 'a>(content: impl Into<Element<'a, M>>, p: Palette) -> Element<'a, M> {
    container(content)
        .padding(12)
        .width(Length::Fill)
        .style(theme::card(p))
        .into()
}

/// Bloc sans fond ni bordure.
pub fn flush<'a, M: 'a>(content: impl Into<Element<'a, M>>, p: Palette) -> Element<'a, M> {
    container(content)
        .padding(0)
        .width(Length::Fill)
        .style(theme::bare(p))
        .into()
}

/// En-tête de bloc : titre à gauche, méta à droite.
pub fn panel_header<'a, M: 'a>(
    title: &'a str,
    meta: &'a str,
    p: Palette,
    scale: f32,
) -> Element<'a, M> {
    iced::widget::row![
        heading(title, p, scale * 0.85),
        iced::widget::horizontal_space(),
        dim(meta, p, scale * 0.85),
    ]
    .align_y(iced::Alignment::Center)
    .into()
}

/// Case à cocher carrée (aucun widget natif, donc aucun style implicite).
pub fn checkbox<'a, M: 'a + Clone>(
    checked: bool,
    label: &'a str,
    p: Palette,
    on_press: M,
) -> Element<'a, M> {
    iced::widget::button(
        iced::widget::row![
            text(if checked { "[x]" } else { "[ ]" })
                .size(12.0)
                .font(theme::MONO_BOLD)
                .color(p.fg()),
            text(label).size(12.0).font(theme::MONO).color(p.fg()),
        ]
        .spacing(7),
    )
    .padding([4, 2])
    .width(Length::Fill)
    .style(theme::ghost(p))
    .on_press(on_press)
    .into()
}

/// Barre de progression ASCII, utilisée partout où un graphe serait trop cher.
pub fn bar_row<'a, M: 'a>(label: &'a str, ratio: f32, value: String, p: Palette) -> Element<'a, M> {
    iced::widget::row![
        iced::widget::container(text(label).size(11.0).font(theme::MONO).color(p.muted()))
            .width(Length::Fixed(150.0)),
        text(theme::ascii_bar(ratio, 18))
            .size(11.0)
            .font(theme::MONO)
            .color(p.fg()),
        iced::widget::horizontal_space(),
        text(value).size(11.0).font(theme::MONO_BOLD).color(p.fg()),
    ]
    .spacing(8)
    .align_y(iced::Alignment::Center)
    .into()
}

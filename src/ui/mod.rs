//! Vues de FORT_CORE + boîte à outils de mise en page (style arrondi).
//!
//! Aucun widget animé, aucune ombre portée : aplats, bordures 1px, rayons.

pub mod console;
pub mod dashboard;
pub mod optimizer;
pub mod settings;
pub mod sidebar;
pub mod titlebar;
pub mod tracker;
pub mod training;
pub mod utilities;

use iced::widget::text::IntoFragment;
use iced::widget::{button, container, row, text, Space};
use iced::{Element, Length};

use crate::theme::{self, Palette};

/// Titre de section.
pub fn heading<'a, M: 'a>(label: impl IntoFragment<'a>, p: Palette, scale: f32) -> Element<'a, M> {
    text(label)
        .size(16.0 * scale)
        .font(theme::MONO_BOLD)
        .line_height(theme::LINE)
        .color(p.fg())
        .into()
}

/// Texte secondaire.
pub fn dim<'a, M: 'a>(label: impl IntoFragment<'a>, p: Palette, scale: f32) -> Element<'a, M> {
    text(label)
        .size(11.5 * scale)
        .font(theme::MONO)
        .line_height(theme::LINE)
        .color(p.muted())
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

/// Panneau arrondi.
pub fn panel<'a, M: 'a>(content: impl Into<Element<'a, M>>, p: Palette) -> Element<'a, M> {
    container(content)
        .padding(16)
        .width(Length::Fill)
        .style(theme::card(p))
        .into()
}

/// En-tête de bloc : titre à gauche, méta à droite.
pub fn panel_header<'a, M: 'a>(
    title: &'a str,
    meta: &'a str,
    p: Palette,
    scale: f32,
) -> Element<'a, M> {
    row![
        text(title)
            .size(12.0 * scale)
            .font(theme::MONO_BOLD)
            .line_height(theme::LINE)
            .color(p.fg()),
        Space::new().width(Length::Fill),
        dim(meta, p, scale * 0.85),
    ]
    .align_y(iced::Alignment::Center)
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
            .color(if checked { p.on_accent() } else { p.muted() }),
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
                p.surface_hi()
            }
            .into(),
        ),
        border: iced::Border {
            color: if checked { p.accent() } else { p.border() },
            width: 1.0,
            radius: 6.0.into(),
        },
        ..container::Style::default()
    });

    button(
        row![
            mark,
            text(label)
                .size(11.5)
                .font(theme::MONO)
                .line_height(theme::LINE)
                .color(p.fg()),
        ]
        .spacing(9)
        .align_y(iced::Alignment::Center),
    )
    .padding([6, 8])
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
                .height(Length::Fixed(6.0))
                .style(move |_| container::Style {
                    background: Some(p.accent().into()),
                    border: iced::Border {
                        radius: 3.0.into(),
                        ..iced::Border::default()
                    },
                    ..container::Style::default()
                }),
            Space::new().width(Length::FillPortion(empty.max(1))),
        ]
        .height(Length::Fixed(6.0)),
    )
    .width(Length::Fixed(150.0))
    .height(Length::Fixed(6.0))
    .style(move |_| container::Style {
        background: Some(p.surface_hi().into()),
        border: iced::Border {
            radius: 3.0.into(),
            ..iced::Border::default()
        },
        ..container::Style::default()
    });

    row![
        container(
            text(label)
                .size(11.0)
                .font(theme::MONO)
                .line_height(theme::LINE)
                .color(p.muted())
        )
        .width(Length::Fixed(130.0)),
        track,
        Space::new().width(Length::Fill),
        text(value)
            .size(11.5)
            .font(theme::MONO_BOLD)
            .line_height(theme::LINE)
            .color(p.fg()),
    ]
    .spacing(10)
    .align_y(iced::Alignment::Center)
    .into()
}

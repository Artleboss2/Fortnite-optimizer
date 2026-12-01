//! En-tête : logo, navigation en pilules et contrôles de fenêtre.
//!
//! Remplace l'ancienne barre latérale : la navigation passe en haut, ce qui
//! libère toute la largeur pour les cartes et la carte tactique.

use std::sync::OnceLock;

use iced::widget::{button, container, image, mouse_area, row, text, Space};
use iced::{Alignment, Element, Length};

use crate::app::Page;
use crate::theme::{self, Palette};

static LOGO: OnceLock<image::Handle> = OnceLock::new();

fn logo() -> image::Handle {
    LOGO.get_or_init(|| {
        let bytes = include_bytes!("../../assets/brand/logo-64.png").to_vec();
        crate::ui::decode_image(bytes.clone())
            .unwrap_or_else(|_| image::Handle::from_bytes(bytes))
    })
    .clone()
}

#[derive(Debug, Clone, Copy)]
pub enum Message {
    Nav(Page),
    Minimize,
    Maximize,
    Close,
    Drag,
}

pub fn view(p: Palette, current: Page, scale: f32) -> Element<'static, Message> {
    let wordmark = row![
        image(logo())
            .width(Length::Fixed(34.0))
            .height(Length::Fixed(34.0)),
        Space::new().width(Length::Fixed(10.0)),
        iced::widget::column![
            text("FORT_CORE")
                .size(13.0 * scale)
                .font(theme::MONO_BOLD)
                .line_height(theme::LINE)
                .color(p.fg()),
            text(format!("v{} · poste de commandement", env!("CARGO_PKG_VERSION")))
                .size(9.0 * scale)
                .font(theme::MONO)
                .line_height(theme::LINE)
                .color(p.dim()),
        ]
        .spacing(0),
    ]
    .align_y(Alignment::Center);

    let mut nav = row![].spacing(4);
    for page in Page::ALL {
        nav = nav.push(
            button(
                row![
                    text(page.icon())
                        .size(11.0)
                        .font(theme::ICON)
                        .line_height(theme::LINE)
                        .color(if page == current { p.accent() } else { p.muted() }),
                    text(page.short())
                        .size(10.0)
                        .font(theme::MONO_MEDIUM)
                        .line_height(theme::LINE)
                        .color(if page == current { p.accent() } else { p.muted() }),
                ]
                .spacing(6)
                .align_y(Alignment::Center),
            )
            .padding([6, 11])
            .style(theme::nav(p, page == current))
            .on_press(Message::Nav(page)),
        );
    }

    let control = |glyph: &'static str, msg: Message, close: bool| {
        button(
            container(
                text(glyph)
                    .size(11.0)
                    .font(theme::MONO_BOLD)
                    .line_height(theme::LINE)
                    .color(if close { p.muted() } else { p.muted() }),
            )
            .width(Length::Fixed(24.0))
            .height(Length::Fixed(24.0))
            .center_x(Length::Fixed(24.0))
            .center_y(Length::Fixed(24.0)),
        )
        .padding(0)
        .style(theme::icon_button(p))
        .on_press(msg)
    };

    // Seul l'espace vide déplace la fenêtre : les boutons de navigation et les
    // contrôles de fenêtre gardent tous leurs clics.
    let drag_zone = mouse_area(
        container(Space::new())
            .width(Length::Fill)
            .height(Length::Fixed(40.0)),
    )
    .on_press(Message::Drag);

    let bar = row![
        wordmark,
        Space::new().width(Length::Fixed(22.0)),
        nav,
        drag_zone,
        control("\u{f068}", Message::Minimize, false),
        control("\u{f2d0}", Message::Maximize, false),
        control("\u{f00d}", Message::Close, true),
    ]
    .spacing(2)
    .align_y(Alignment::Center);

    container(bar)
        .padding([0, 14])
        .height(Length::Fixed(56.0))
        .width(Length::Fill)
        .align_y(Alignment::Center)
        .style(move |_| container::Style {
            background: Some(p.surface().into()),
            border: iced::Border {
                color: p.border(),
                width: 1.0,
                radius: 18.0.into(),
            },
            ..container::Style::default()
        })
        .into()
}

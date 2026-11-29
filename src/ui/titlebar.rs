//! Barre de titre personnalisée (fenêtre sans décoration native).

use iced::widget::{button, container, mouse_area, row, text, Space};
use iced::{Border, Element, Length};

use crate::theme::{self, Palette};

#[derive(Debug, Clone, Copy)]
pub enum Message {
    Minimize,
    Maximize,
    Close,
    Drag,
}

pub fn view<'a>(page: &'a str, p: Palette) -> Element<'a, Message> {
    let control = |glyph: &'static str, msg: Message| {
        button(
            text(glyph)
                .size(13.0)
                .font(theme::MONO_BOLD)
                .color(p.fg()),
        )
        .padding([2, 10])
        .style(theme::ghost(p))
        .on_press(msg)
    };

    let inner = row![
        text("FORT_CORE")
            .size(11.0)
            .font(theme::MONO_BOLD)
            .color(p.fg()),
        text(concat!(" v", env!("CARGO_PKG_VERSION")))
            .size(10.0)
            .font(theme::MONO)
            .color(p.muted()),
        Space::new().width(Length::Fixed(12.0)),
        text("//")
            .size(10.0)
            .font(theme::MONO)
            .color(p.muted()),
        text(page)
            .size(10.0)
            .font(theme::MONO)
            .color(p.muted()),
        Space::new().width(Length::Fill),
        control("_", Message::Minimize),
        control("[]", Message::Maximize),
        control("X", Message::Close),
    ]
    .align_y(iced::Alignment::Center);

    mouse_area(
        container(inner)
            .height(Length::Fixed(32.0))
            .padding([0, 10])
            .width(Length::Fill)
            .align_y(iced::Alignment::Center)
            .style(move |_| container::Style {
                background: Some(p.surface().into()),
                border: Border {
                    color: p.border(),
                    width: 0.0,
                    radius: 0.0.into(),
                },
                ..container::Style::default()
            }),
    )
    .on_press(Message::Drag)
    .into()
}

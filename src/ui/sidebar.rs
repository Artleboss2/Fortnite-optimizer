//! Barre latérale fixe de 80px : icônes FontAwesome, inversion au survol.

use iced::widget::{button, column, container, text, Space};
use iced::{Element, Length};

use crate::app::Page;
use crate::theme::{self, Palette};

pub fn view(p: Palette, current: Page) -> Element<'static, Page> {
    let mut items = column![].spacing(2).width(Length::Fill);

    for page in Page::ALL {
        let active = page == current;
        items = items.push(
            button(
                column![
                    text(page.icon())
                        .size(16.0)
                        .font(theme::ICON)
                        .color(if active { p.bg() } else { p.fg() }),
                    text(page.short())
                        .size(8.5)
                        .font(theme::MONO)
                        .color(if active { p.bg() } else { p.muted() }),
                ]
                .spacing(3)
                .align_x(iced::Alignment::Center),
            )
            .padding([10, 0])
            .width(Length::Fill)
            .height(Length::Fixed(52.0))
            .style(theme::nav(p, active))
            .on_press(page),
        );
    }

    container(column![items, Space::new().width(Length::Fill)].height(Length::Fill))
        .width(Length::Fixed(80.0))
        .height(Length::Fill)
        .padding([8, 6])
        .style(move |_| container::Style {
            background: Some(p.bg().into()),
            border: iced::Border {
                color: p.border(),
                width: 0.0,
                radius: 0.0.into(),
            },
            ..container::Style::default()
        })
        .into()
}

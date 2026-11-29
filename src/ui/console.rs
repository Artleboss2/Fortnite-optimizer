//! Logs & console système : lecture seule, 100 % textuel.

use iced::widget::{button, column, container, row, scrollable, text, Space};
use iced::{Element, Length, Task};

use crate::app::Shared;
use crate::core::log::Level;
use crate::theme::{self, Palette};
use crate::ui;

#[derive(Default)]
pub struct State {
    pub ram_mb: u64,
    pub peak_mb: u64,
    pub samples: u32,
}

#[derive(Debug, Clone)]
pub enum Message {
    Clear,
    Sample,
}

impl State {
    /// Échantillon mémoire ; appelé uniquement quand la page Console est visible.
    pub fn sample(&mut self) {
        let ram = crate::core::resident_mb();
        self.ram_mb = ram;
        self.peak_mb = self.peak_mb.max(ram);
        self.samples = self.samples.saturating_add(1);
    }
}

pub fn update(state: &mut State, message: Message, shared: &Shared) -> Task<Message> {
    match message {
        Message::Clear => {
            shared.log.clear();
            shared
                .log
                .push(Level::System, "console vidée par l'opérateur");
            state.samples = 0;
        }
        Message::Sample => state.sample(),
    }
    Task::none()
}

pub fn view<'a>(state: &'a State, shared: &'a Shared, p: Palette) -> Element<'a, Message> {
    let scale = shared.scale();
    let lines = shared.log.snapshot();

    let header = row![
        ui::heading("LOGS & CONSOLE", p, scale),
        iced::widget::horizontal_space(),
        button(text("VIDER").size(10.0).font(theme::MONO_BOLD).color(p.fg()))
            .padding([5, 10])
            .style(theme::ghost(p))
            .on_press(Message::Clear),
    ]
    .align_y(iced::Alignment::Center);

    let mut log_column = column![].spacing(1);
    if lines.is_empty() {
        log_column = log_column.push(ui::dim("aucune entrée", p, scale));
    }
    for line in &lines {
        log_column = log_column.push(
            row![
                text(line.at.as_str())
                    .size(10.0)
                    .font(theme::MONO)
                    .color(p.muted()),
                text(line.level.tag())
                    .size(10.0)
                    .font(theme::MONO_BOLD)
                    .color(if matches!(line.level, Level::Error) {
                        p.fg()
                    } else {
                        p.muted()
                    }),
                text(line.text.as_str())
                    .size(10.0)
                    .font(theme::MONO)
                    .color(p.fg()),
            ]
            .spacing(8),
        );
    }

    let metrics = row![
        metric("RAM PROCESSUS", format!("{} Mo", state.ram_mb), p, scale),
        metric("PIC RAM", format!("{} Mo", state.peak_mb), p, scale),
        metric("ENTREES", format!("{}", lines.len()), p, scale),
        metric("ECHANTILLONS", format!("{}", state.samples), p, scale),
        metric("VERSION", env!("CARGO_PKG_VERSION").to_string(), p, scale),
    ]
    .spacing(24);

    let body = column![
        header,
        Space::with_height(Length::Fixed(10.0)),
        container(metrics)
            .padding(10)
            .width(Length::Fill)
            .style(theme::card(p)),
        Space::with_height(Length::Fixed(10.0)),
        container(scrollable(log_column).height(Length::Fill).width(Length::Fill))
            .padding(10)
            .width(Length::Fill)
            .height(Length::Fill)
            .style(theme::card(p)),
    ];

    body.into()
}

fn metric<'a>(label: &'a str, value: String, p: Palette, scale: f32) -> Element<'a, Message> {
    column![
        ui::dim(label, p, scale * 0.9),
        text(value)
            .size(15.0 * scale)
            .font(theme::MONO_BOLD)
            .color(p.fg()),
    ]
    .into()
}

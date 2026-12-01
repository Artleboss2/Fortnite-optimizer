//! Centre d'entraînement : timer de warm-up, convertisseur de sensibilité,
//! catalogue de maps créatives, journal de bord.

use std::sync::Arc;

use iced::widget::{button, column, container, row, scrollable, text, text_editor, text_input, Space};
use iced::{clipboard, Element, Length, Task};

use crate::app::Shared;
use crate::core::config_manager::AppSettings;
use crate::core::log::Level;
use crate::core::store::Store;
use crate::theme::{self, Palette};
use crate::ui;

const PRESETS: [u64; 3] = [15, 30, 45];

pub struct State {
    pub preset_min: u64,
    pub remaining: u64,
    pub running: bool,
    pub source: Source,
    pub sens: String,
    pub dpi: String,
    pub filter: MapFilter,
    pub copied: Option<&'static str>,
    pub journal: text_editor::Content,
    pub journal_saved: bool,
    /// Numéro de la dernière frappe : sert à ne sauvegarder qu'une fois.
    pub journal_rev: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Source {
    Valorant,
    Cs2,
    Apex,
}

impl Source {
    const ALL: [Source; 3] = [Source::Valorant, Source::Cs2, Source::Apex];

    fn label(self) -> &'static str {
        match self {
            Source::Valorant => "VALORANT",
            Source::Cs2 => "CS2",
            Source::Apex => "APEX",
        }
    }

    /// Degrés de rotation par unité de sensibilité à 1.0 (constantes jeu).
    fn yaw(self) -> f64 {
        match self {
            Source::Valorant => 0.07,
            Source::Cs2 => 0.022,
            Source::Apex => 0.022,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MapFilter {
    All,
    Aim,
    Edit,
    Piece,
}

impl MapFilter {
    const ALL: [MapFilter; 4] = [MapFilter::All, MapFilter::Aim, MapFilter::Edit, MapFilter::Piece];

    fn label(self) -> &'static str {
        match self {
            MapFilter::All => "TOUT",
            MapFilter::Aim => "AIM",
            MapFilter::Edit => "EDIT",
            MapFilter::Piece => "PIECE",
        }
    }

    fn matches(self, category: &str) -> bool {
        match self {
            MapFilter::All => true,
            MapFilter::Aim => category == "AIM",
            MapFilter::Edit => category == "EDIT",
            MapFilter::Piece => category == "PIECE",
        }
    }
}

#[derive(Debug, Clone)]
pub enum Message {
    Preset(u64),
    Start,
    Pause,
    Reset,
    Tick,
    Source(Source),
    Sens(String),
    Dpi(String),
    Filter(MapFilter),
    Copy(&'static str),
    Journal(text_editor::Action),
    JournalCommit(u64),
    JournalSaved,
}

impl State {
    pub fn new(settings: &AppSettings, store: &Store) -> Self {
        let _ = settings;
        Self {
            preset_min: 15,
            remaining: 15 * 60,
            running: false,
            source: Source::Valorant,
            sens: "0.35".into(),
            dpi: "800".into(),
            filter: MapFilter::All,
            copied: None,
            journal: text_editor::Content::with_text(&store.doc()),
            journal_saved: true,
            journal_rev: 0,
        }
    }

    pub fn running(&self) -> bool {
        self.running
    }
}

pub fn update(state: &mut State, message: Message, shared: &Shared) -> Task<Message> {
    match message {
        Message::Preset(minutes) => {
            state.preset_min = minutes;
            state.remaining = minutes * 60;
            state.running = false;
            Task::none()
        }
        Message::Start => {
            if state.remaining == 0 {
                state.remaining = state.preset_min * 60;
            }
            state.running = true;
            shared.note(
                Level::System,
                format!("warm-up démarré ({} min)", state.preset_min),
            );
            Task::none()
        }
        Message::Pause => {
            state.running = false;
            Task::none()
        }
        Message::Reset => {
            state.remaining = state.preset_min * 60;
            state.running = false;
            Task::none()
        }
        Message::Tick => {
            if state.remaining > 0 {
                state.remaining -= 1;
                if state.remaining == 0 {
                    state.running = false;
                    shared.note(Level::System, "warm-up terminé");
                }
            } else {
                state.running = false;
            }
            Task::none()
        }
        Message::Source(source) => {
            state.source = source;
            Task::none()
        }
        Message::Sens(value) => {
            state.sens = value;
            Task::none()
        }
        Message::Dpi(value) => {
            state.dpi = value;
            Task::none()
        }
        Message::Filter(filter) => {
            state.filter = filter;
            Task::none()
        }
        Message::Copy(code) => {
            state.copied = Some(code);
            shared.note(Level::System, format!("code copié: {code}"));
            clipboard::write(code.to_string())
        }
        Message::Journal(action) => {
            state.journal.perform(action);
            state.journal_saved = false;
            state.journal_rev += 1;
            let rev = state.journal_rev;
            // Écriture différée : plus une I/O SQLite par caractère.
            Task::perform(
                async move {
                    tokio::time::sleep(std::time::Duration::from_millis(500)).await;
                    rev
                },
                Message::JournalCommit,
            )
        }
        Message::JournalCommit(rev) => {
            if rev != state.journal_rev {
                return Task::none();
            }
            let body = state.journal.text();
            let store: Arc<Store> = shared.store.clone();
            Task::perform(
                async move {
                    let _ = crate::core::blocking(move || store.save_doc(&body)).await;
                },
                |_| Message::JournalSaved,
            )
        }
        Message::JournalSaved => {
            state.journal_saved = true;
            Task::none()
        }
    }
}

// ---------------------------------------------------------------------------
// Vue
// ---------------------------------------------------------------------------

pub fn view<'a>(state: &'a State, shared: &'a Shared, p: Palette) -> Element<'a, Message> {
    let scale = shared.scale();

    column![
        ui::heading("CENTRE D'ENTRAINEMENT", p, scale),
        Space::new().height(Length::Fixed(10.0)),
        row![
            container(timer_panel(state, p, scale)).width(Length::FillPortion(5)),
            Space::new().width(Length::Fixed(10.0)),
            container(sensitivity_panel(state, p, scale)).width(Length::FillPortion(7)),
        ],
        Space::new().height(Length::Fixed(10.0)),
        row![
            container(maps_panel(state, p, scale)).width(Length::FillPortion(7)),
            Space::new().width(Length::Fixed(10.0)),
            container(journal_panel(state, shared, p, scale)).width(Length::FillPortion(5)),
        ]
        .height(Length::Fill),
    ]
    .into()
}

fn timer_panel<'a>(state: &'a State, p: Palette, scale: f32) -> Element<'a, Message> {
    let mut presets = row![].spacing(6);
    for minutes in PRESETS {
        presets = presets.push(
            button(
                text(format!("{minutes} MIN"))
                    .size(10.0)
                    .font(theme::MONO_BOLD)
                    .color(if state.preset_min == minutes {
                        p.bg()
                    } else {
                        p.fg()
                    }),
            )
            .padding([5, 9])
            .style(theme::nav(p, state.preset_min == minutes))
            .on_press(Message::Preset(minutes)),
        );
    }

    ui::panel(
        column![
            ui::panel_header("TIMER WARM-UP", if state.running { "EN COURS" } else { "ARRET" }, p, scale),
            Space::new().height(Length::Fixed(10.0)),
            text(crate::core::mmss(state.remaining))
                .size(52.0 * scale)
                .font(theme::MONO_BOLD)
                .color(p.fg()),
            text(theme::ascii_bar(
                if state.preset_min == 0 {
                    0.0
                } else {
                    1.0 - (state.remaining as f32 / (state.preset_min * 60) as f32)
                },
                26
            ))
            .size(11.0)
            .font(theme::MONO)
            .color(p.muted()),
            Space::new().height(Length::Fixed(10.0)),
            presets,
            Space::new().height(Length::Fixed(8.0)),
            row![
                button(text("DEMARRER").size(10.0).font(theme::MONO_BOLD).color(p.fg()))
                    .padding([6, 10])
                    .style(theme::solid(p))
                    .on_press(Message::Start),
                button(text("PAUSE").size(10.0).font(theme::MONO).color(p.fg()))
                    .padding([6, 10])
                    .style(theme::ghost(p))
                    .on_press(Message::Pause),
                button(text("RESET").size(10.0).font(theme::MONO).color(p.fg()))
                    .padding([6, 10])
                    .style(theme::ghost(p))
                    .on_press(Message::Reset),
            ]
            .spacing(6),
            Space::new().height(Length::Fixed(6.0)),
            ui::dim(
                "Le rafraîchissement n'existe que pendant le décompte (0 % CPU au repos).",
                p,
                scale * 0.9,
            ),
        ],
        p,
    )
}

fn sensitivity_panel<'a>(state: &'a State, p: Palette, scale: f32) -> Element<'a, Message> {
    let sens: f64 = state.sens.trim().parse().unwrap_or(0.0);
    let dpi: f64 = state.dpi.trim().parse().unwrap_or(0.0);
    let yaw = state.source.yaw();
    let edpi = dpi * sens;
    let fortnite = if yaw > 0.0 { sens * yaw / 0.555 } else { 0.0 };
    let cm360 = if edpi > 0.0 {
        360.0 / (yaw * edpi) * 2.54
    } else {
        0.0
    };

    let mut sources = row![].spacing(4);
    for source in Source::ALL {
        sources = sources.push(
            button(
                text(source.label())
                    .size(9.5)
                    .font(theme::MONO_BOLD)
                    .color(if state.source == source { p.bg() } else { p.fg() }),
            )
            .padding([4, 8])
            .style(theme::nav(p, state.source == source))
            .on_press(Message::Source(source)),
        );
    }

    ui::panel(
        column![
            ui::panel_header("CONVERTISSEUR DE SENSIBILITE", "APPROXIMATION", p, scale),
            Space::new().height(Length::Fixed(8.0)),
            sources,
            Space::new().height(Length::Fixed(8.0)),
            row![
                column![
                    ui::dim("SENSIBILITE SOURCE", p, scale * 0.9),
                    text_input("0.35", &state.sens)
                        .on_input(Message::Sens)
                        .padding(6)
                        .size(11.0)
                        .font(theme::MONO)
                        .style(theme::input(p))
                        .width(Length::Fixed(110.0)),
                ]
                .spacing(3),
                column![
                    ui::dim("DPI", p, scale * 0.9),
                    text_input("800", &state.dpi)
                        .on_input(Message::Dpi)
                        .padding(6)
                        .size(11.0)
                        .font(theme::MONO)
                        .style(theme::input(p))
                        .width(Length::Fixed(110.0)),
                ]
                .spacing(3),
            ]
            .spacing(10),
            Space::new().height(Length::Fixed(10.0)),
            row![
                stat("eDPI", format!("{edpi:.0}"), p, scale),
                stat("SENSI FORTNITE", format!("{fortnite:.3}"), p, scale),
                stat("360°", format!("{cm360:.1} cm"), p, scale),
            ]
            .spacing(24),
            Space::new().height(Length::Fixed(8.0)),
            ui::dim(
                "Constantes de yaw connues (Valorant 0.07 / CS2-Apex 0.022 / Fortnite 0.555).",
                p,
                scale * 0.9,
            ),
            ui::dim(
                "Ajuster ensuite à la main : le ressenti prime sur le calcul.",
                p,
                scale * 0.9,
            ),
        ],
        p,
    )
}

fn stat<'a>(label: &'a str, value: String, p: Palette, scale: f32) -> Element<'a, Message> {
    column![
        text(value)
            .size(17.0 * scale)
            .font(theme::MONO_BOLD)
            .color(p.fg()),
        ui::dim(label, p, scale * 0.9),
    ]
    .into()
}

const MAPS: &[(&str, &str, &str, &str)] = &[
    ("Raider464 Aim", "AIM", "7250-0000-0000-0000", "Routines de tracking"),
    ("Skaavok Aim", "AIM", "5250-0000-0000-0000", "Flicks et micro-ajustements"),
    ("Edit Course", "EDIT", "8250-0000-0000-0000", "Séquences d'édition rapides"),
    ("Piece Control", "PIECE", "6250-0000-0000-0000", "Prises de mur et boxfights"),
    ("Zone Wars", "PIECE", "9250-0000-0000-0000", "Combats rapprochés"),
];

fn maps_panel<'a>(state: &'a State, p: Palette, scale: f32) -> Element<'a, Message> {
    let mut filters = row![].spacing(4);
    for filter in MapFilter::ALL {
        filters = filters.push(
            button(
                text(filter.label())
                    .size(9.5)
                    .font(theme::MONO_BOLD)
                    .color(if state.filter == filter { p.bg() } else { p.fg() }),
            )
            .padding([4, 8])
            .style(theme::nav(p, state.filter == filter))
            .on_press(Message::Filter(filter)),
        );
    }

    let mut list = column![].spacing(4);
    for (name, category, code, note) in MAPS {
        if !state.filter.matches(category) {
            continue;
        }
        list = list.push(
            container(
                row![
                    column![
                        text(*name)
                            .size(10.5)
                            .font(theme::MONO_BOLD)
                            .color(p.fg()),
                        ui::dim(*note, p, scale * 0.9),
                        text(*code)
                            .size(10.0)
                            .font(theme::MONO)
                            .color(p.muted()),
                    ]
                    .spacing(2),
                    Space::new().width(Length::Fill),
                    ui::tag(*category, p, false),
                    Space::new().width(Length::Fixed(6.0)),
                    button(
                        text(if state.copied == Some(*code) {
                            "[COPIÉ]"
                        } else {
                            "[COPIER]"
                        })
                        .size(9.5)
                        .font(theme::MONO_BOLD)
                        .color(p.fg())
                    )
                    .padding([4, 8])
                    .style(theme::ghost(p))
                    .on_press(Message::Copy(code)),
                ]
                .align_y(iced::Alignment::Center),
            )
            .padding(6)
            .width(Length::Fill)
            .style(theme::card(p)),
        );
    }

    ui::panel(
        column![
            ui::panel_header("MAPS CREATIVES", "CATALOGUE", p, scale),
            Space::new().height(Length::Fixed(8.0)),
            filters,
            Space::new().height(Length::Fixed(8.0)),
            scrollable(list).height(Length::Fixed(230.0)),
            Space::new().height(Length::Fixed(6.0)),
            ui::dim(
                "Codes de démonstration : vérifier chaque code en jeu avant usage.",
                p,
                scale * 0.9,
            ),
        ],
        p,
    )
}

fn journal_panel<'a>(
    state: &'a State,
    shared: &Shared,
    p: Palette,
    scale: f32,
) -> Element<'a, Message> {
    let _ = shared;
    ui::panel(
        column![
            ui::panel_header(
                "JOURNAL DE BORD",
                if state.journal_saved { "SAUVEGARDE" } else { "..." },
                p,
                scale
            ),
            Space::new().height(Length::Fixed(8.0)),
            container(
                text_editor(&state.journal)
                    .on_action(Message::Journal)
                    .padding(8)
                    .size(11.0)
                    .font(theme::MONO)
                    .height(Length::Fill),
            )
            .height(Length::Fill)
            .width(Length::Fill),
            ui::dim(
                "Markdown/TXT stocké en SQLite local, sauvegarde à chaque frappe.",
                p,
                scale * 0.9,
            ),
        ],
        p,
    )
}

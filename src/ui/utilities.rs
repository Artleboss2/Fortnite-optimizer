//! Boîte à outils : carte officielle, quêtes, calculateur XP, notes.

use std::sync::Arc;

use iced::widget::{column, container, row, scrollable, text, text_editor, text_input, Space};
use iced::{Alignment, Element, Length, Task};

use crate::app::Shared;
use crate::core::log::Level;
use crate::core::store::Store;
use crate::theme::{self, Palette};
use crate::ui::{self, map};

const LEVEL_XP: f64 = 80_000.0;

pub struct State {
    pub quests: Vec<Quest>,
    pub notes: text_editor::Content,
    pub notes_saved: bool,
    /// Numéro de la dernière frappe : sert à ne sauvegarder qu'une fois.
    pub notes_rev: u64,
    pub keypad: String,
    pub keypad_result: String,
    pub level: String,
    pub xp: String,
    pub target: String,
}

#[derive(Debug, Clone)]
pub struct Quest {
    pub label: String,
    pub done: bool,
}

impl State {
    pub fn new(store: &Store) -> Self {
        let quests = store
            .kv_get("quests")
            .and_then(|raw| serde_json::from_str::<Vec<(String, bool)>>(&raw).ok())
            .map(|rows| {
                rows.into_iter()
                    .map(|(label, done)| Quest { label, done })
                    .collect::<Vec<_>>()
            })
            .unwrap_or_else(default_quests);

        Self {
            quests,
            notes: text_editor::Content::with_text(&store.kv_get("notes").unwrap_or_default()),
            notes_saved: true,
            notes_rev: 0,
            keypad: String::new(),
            keypad_result: String::from("0"),
            level: "100".into(),
            xp: "0".into(),
            target: "110".into(),
        }
    }
}

fn default_quests() -> Vec<Quest> {
    [
        "Terminer 5 quêtes de la semaine",
        "Ramasser 3 coffres rares en solo",
        "Atterrir à Tilted et survivre 10 min",
        "Éliminer 10 joueurs au fusil à pompe",
        "Faire 2 top 5 en squad",
        "Tester une nouvelle sensibilité en créatif",
    ]
    .into_iter()
    .map(|label| Quest {
        label: label.to_string(),
        done: false,
    })
    .collect()
}

#[derive(Debug, Clone)]
pub enum Message {
    ToggleQuest(usize),
    ResetQuests,
    Notes(text_editor::Action),
    NotesCommit(u64),
    NotesSaved,
    QuestsSaved,
    Key(char),
    KeyClear,
    KeyBackspace,
    KeyEval,
    Level(String),
    Xp(String),
    Target(String),
    Map(map::Message),
}

pub fn update(state: &mut State, message: Message, shared: &Shared) -> Task<Message> {
    match message {
        Message::ToggleQuest(index) => {
            if let Some(quest) = state.quests.get_mut(index) {
                quest.done = !quest.done;
            }
            save_quests(state, shared)
        }
        Message::ResetQuests => {
            for quest in &mut state.quests {
                quest.done = false;
            }
            save_quests(state, shared)
        }
        Message::Notes(action) => {
            state.notes.perform(action);
            state.notes_saved = false;
            state.notes_rev += 1;
            let rev = state.notes_rev;
            // Écriture différée : une seule sauvegarde une fois la frappe
            // terminée, au lieu d'une I/O SQLite par caractère (saccades).
            Task::perform(
                async move {
                    tokio::time::sleep(std::time::Duration::from_millis(500)).await;
                    rev
                },
                Message::NotesCommit,
            )
        }
        Message::NotesCommit(rev) => {
            if rev != state.notes_rev {
                return Task::none();
            }
            let body = state.notes.text();
            let store: Arc<Store> = shared.store.clone();
            Task::perform(
                async move {
                    let _ = crate::core::blocking(move || store.kv_set("notes", &body)).await;
                },
                |_| Message::NotesSaved,
            )
        }
        Message::NotesSaved => {
            state.notes_saved = true;
            Task::none()
        }
        Message::QuestsSaved => Task::none(),
        Message::Key(ch) => {
            if state.keypad.len() < 24 {
                state.keypad.push(ch);
            }
            Task::none()
        }
        Message::KeyClear => {
            state.keypad.clear();
            state.keypad_result = "0".into();
            Task::none()
        }
        Message::KeyBackspace => {
            state.keypad.pop();
            Task::none()
        }
        Message::KeyEval => {
            match evaluate(&state.keypad) {
                Ok(value) => {
                    state.keypad_result = format!("{value:.0}");
                    state.keypad = format!("{value:.0}");
                }
                Err(err) => {
                    state.keypad_result = err;
                    shared.note(Level::Warn, "expression invalide");
                }
            }
            Task::none()
        }
        Message::Level(value) => {
            state.level = value;
            Task::none()
        }
        Message::Xp(value) => {
            state.xp = value;
            Task::none()
        }
        Message::Target(value) => {
            state.target = value;
            Task::none()
        }
        Message::Map(_) => Task::none(),
    }
}

fn save_quests(state: &State, shared: &Shared) -> Task<Message> {
    let payload: Vec<(String, bool)> = state
        .quests
        .iter()
        .map(|q| (q.label.clone(), q.done))
        .collect();
    let Ok(raw) = serde_json::to_string(&payload) else {
        return Task::none();
    };
    let store: Arc<Store> = shared.store.clone();
    Task::perform(
        async move {
            let _ = tokio::task::spawn_blocking(move || store.kv_set("quests", &raw)).await;
        },
        |_| Message::QuestsSaved,
    )
}

// ---------------------------------------------------------------------------
// Vue
// ---------------------------------------------------------------------------

pub fn view<'a>(
    state: &'a State,
    shared: &'a Shared,
    p: Palette,
    game_map: &'a map::State,
) -> Element<'a, Message> {
    let scale = shared.scale();

    let header = row![
        ui::heading("BOITE A OUTILS & CARTE", p, scale),
        Space::new().width(Length::Fill),
        ui::hint(
            "carte officielle fortnite-api · boutique, actus et carte sans clé",
            p,
            scale,
        ),
    ]
    .align_y(Alignment::Center);

    // La carte occupe toute la hauteur restante ; les outils défilent à droite.
    let tools = scrollable(
        column![
            quest_panel(state, p, scale),
            Space::new().height(Length::Fixed(14.0)),
            xp_panel(state, p, scale),
            Space::new().height(Length::Fixed(14.0)),
            notes_panel(state, p, scale),
        ]
        .spacing(0),
    )
    .height(Length::Fill);

    column![
        header,
        Space::new().height(Length::Fixed(14.0)),
        row![
            container(map::panel(game_map, p, scale, "CARTE TACTIQUE").map(Message::Map))
                .width(Length::FillPortion(7))
                .height(Length::Fill),
            Space::new().width(Length::Fixed(14.0)),
            container(tools)
                .width(Length::FillPortion(5))
                .height(Length::Fill),
        ]
        .height(Length::Fill),
    ]
    .height(Length::Fill)
    .into()
}

fn quest_panel<'a>(state: &'a State, p: Palette, scale: f32) -> Element<'a, Message> {
    let done = state.quests.iter().filter(|q| q.done).count();
    let total = state.quests.len().max(1);
    let percent = done * 100 / total;

    let mut list = column![].spacing(2);
    for (index, quest) in state.quests.iter().enumerate() {
        list = list.push(ui::checkbox(
            quest.done,
            quest.label.as_str(),
            p,
            Message::ToggleQuest(index),
        ));
    }

    ui::panel(
        column![
            ui::panel_header("QUETES & DEFIS", "SUIVI", p, scale),
            Space::new().height(Length::Fixed(10.0)),
            ui::bar_row(
                "PROGRESSION",
                done as f32 / total as f32,
                format!("{percent} %"),
                p
            ),
            ui::hint(format!("{done} / {total} terminées"), p, scale * 0.95),
            Space::new().height(Length::Fixed(10.0)),
            scrollable(list).height(Length::Fixed(190.0)),
            Space::new().height(Length::Fixed(10.0)),
            ui::subtle("REINITIALISER", p, Message::ResetQuests),
        ],
        p,
    )
}

fn xp_panel<'a>(state: &'a State, p: Palette, scale: f32) -> Element<'a, Message> {
    let level: f64 = state.level.trim().parse().unwrap_or(0.0);
    let xp: f64 = state.xp.trim().parse().unwrap_or(0.0);
    let target: f64 = state.target.trim().parse().unwrap_or(level);
    let needed = ((target - level) * LEVEL_XP - xp).max(0.0);

    // Pavé numérique pleine largeur : chaque touche occupe sa part du panneau.
    let mut pad = column![].spacing(8);
    for keys in [
        ['7', '8', '9', '/'],
        ['4', '5', '6', '*'],
        ['1', '2', '3', '-'],
        ['0', '.', '=', '+'],
    ] {
        let mut line = row![].spacing(8);
        for key in keys {
            let message = match key {
                '=' => Message::KeyEval,
                other => Message::Key(other),
            };
            let glyph = if key == '=' { "=".to_string() } else { key.to_string() };
            line = line.push(ui::wide_button(glyph, p, message));
        }
        pad = pad.push(line);
    }
    pad = pad.push(
        row![
            ui::wide_button("C", p, Message::KeyClear),
            ui::wide_button("←", p, Message::KeyBackspace),
        ]
        .spacing(8),
    );

    ui::panel(
        column![
            ui::panel_header("CALCULATEUR XP", "ESTIMATION", p, scale),
            Space::new().height(Length::Fixed(10.0)),
            container(
                text(if state.keypad.is_empty() {
                    state.keypad_result.clone()
                } else {
                    state.keypad.clone()
                })
                .size(22.0 * scale)
                .font(theme::MONO_BOLD)
                .line_height(theme::LINE)
                .color(p.fg()),
            )
            .padding([10, 14])
            .width(Length::Fill)
            .style(theme::elevated(p)),
            Space::new().height(Length::Fixed(10.0)),
            pad,
            Space::new().height(Length::Fixed(10.0)),
            row![
                small_field("NIVEAU", &state.level, Message::Level, p, scale),
                small_field("XP ACTUEL", &state.xp, Message::Xp, p, scale),
                small_field("OBJECTIF", &state.target, Message::Target, p, scale),
            ]
            .spacing(8),
            Space::new().height(Length::Fixed(10.0)),
            row![
                text(format!("~{needed:.0} XP restants"))
                    .size(14.0 * scale)
                    .font(theme::MONO_BOLD)
                    .line_height(theme::LINE)
                    .color(p.accent()),
                Space::new().width(Length::Fill),
                ui::hint(format!("base {LEVEL_XP:.0} XP / niveau"), p, scale * 0.9),
            ]
            .align_y(Alignment::Center),
        ],
        p,
    )
}

fn small_field<'a>(
    label: &'a str,
    value: &'a str,
    on_input: fn(String) -> Message,
    p: Palette,
    scale: f32,
) -> Element<'a, Message> {
    column![
        ui::hint(label, p, scale * 0.9),
        text_input("0", value)
            .on_input(on_input)
            .padding(6)
            .size(10.5)
            .font(theme::MONO)
            .style(theme::input(p)),
    ]
    .spacing(4)
    .width(Length::Fill)
    .into()
}

fn notes_panel<'a>(state: &'a State, p: Palette, scale: f32) -> Element<'a, Message> {
    ui::panel(
        column![
            ui::panel_header(
                "NOTES & STRATEGIES DE SPAWN",
                if state.notes_saved { "SAUVEGARDE" } else { "..." },
                p,
                scale
            ),
            Space::new().height(Length::Fixed(10.0)),
            container(
                text_editor(&state.notes)
                    .on_action(Message::Notes)
                    .padding(10)
                    .size(11.5)
                    .font(theme::MONO)
                    .height(Length::Fill),
            )
            .height(Length::Fixed(220.0))
            .width(Length::Fill)
            .style(theme::frame(p)),
            Space::new().height(Length::Fixed(4.0)),
            ui::hint(
                "Notes locales (Markdown libre), conservées entre les sessions.",
                p,
                scale * 0.9,
            ),
        ],
        p,
    )
}

// ---------------------------------------------------------------------------
// Évaluateur d'expressions minimaliste (+, -, *, /, parenthèses)
// ---------------------------------------------------------------------------

pub fn evaluate(input: &str) -> Result<f64, String> {
    let tokens: Vec<char> = input.chars().filter(|c| !c.is_whitespace()).collect();
    if tokens.is_empty() {
        return Ok(0.0);
    }
    let mut pos = 0usize;
    let value = parse_expr(&tokens, &mut pos)?;
    if pos != tokens.len() {
        return Err("syntaxe".into());
    }
    Ok(value)
}

fn parse_expr(tokens: &[char], pos: &mut usize) -> Result<f64, String> {
    let mut value = parse_term(tokens, pos)?;
    while *pos < tokens.len() && matches!(tokens[*pos], '+' | '-') {
        let op = tokens[*pos];
        *pos += 1;
        let rhs = parse_term(tokens, pos)?;
        value = if op == '+' { value + rhs } else { value - rhs };
    }
    Ok(value)
}

fn parse_term(tokens: &[char], pos: &mut usize) -> Result<f64, String> {
    let mut value = parse_factor(tokens, pos)?;
    while *pos < tokens.len() && matches!(tokens[*pos], '*' | '/') {
        let op = tokens[*pos];
        *pos += 1;
        let rhs = parse_factor(tokens, pos)?;
        if op == '/' {
            if rhs.abs() < f64::EPSILON {
                return Err("div/0".into());
            }
            value /= rhs;
        } else {
            value *= rhs;
        }
    }
    Ok(value)
}

fn parse_factor(tokens: &[char], pos: &mut usize) -> Result<f64, String> {
    if *pos >= tokens.len() {
        return Err("incomplet".into());
    }
    match tokens[*pos] {
        '(' => {
            *pos += 1;
            let value = parse_expr(tokens, pos)?;
            if *pos < tokens.len() && tokens[*pos] == ')' {
                *pos += 1;
                Ok(value)
            } else {
                Err("parenthèse".into())
            }
        }
        c if c.is_ascii_digit() || c == '.' => {
            let start = *pos;
            while *pos < tokens.len() && (tokens[*pos].is_ascii_digit() || tokens[*pos] == '.') {
                *pos += 1;
            }
            let raw: String = tokens[start..*pos].iter().collect();
            raw.parse::<f64>().map_err(|_| "nombre".to_string())
        }
        _ => Err("caractère".into()),
    }
}

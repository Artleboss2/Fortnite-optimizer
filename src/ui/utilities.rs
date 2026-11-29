//! Boîte à outils : carte blueprint des spawns, quêtes, calculateur XP, notes.

use std::sync::Arc;

use iced::widget::{button, canvas, column, container, row, scrollable, text, text_editor, text_input, Space};
use iced::{mouse, Element, Length, Rectangle, Task, Theme};

use crate::app::Shared;
use crate::core::log::Level;
use crate::core::store::Store;
use crate::theme::{self, Palette};
use crate::ui;

const LEVEL_XP: f64 = 80_000.0;

pub struct State {
    pub markers: Vec<Marker>,
    pub quests: Vec<Quest>,
    pub notes: text_editor::Content,
    pub notes_saved: bool,
    pub keypad: String,
    pub keypad_result: String,
    pub level: String,
    pub xp: String,
    pub target: String,
}

#[derive(Debug, Clone)]
pub struct Marker {
    pub name: &'static str,
    pub kind: &'static str,
    pub x: f32,
    pub y: f32,
    pub enabled: bool,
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
            markers: default_markers(),
            quests,
            notes: text_editor::Content::with_text(
                &store.kv_get("notes").unwrap_or_default(),
            ),
            notes_saved: true,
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

fn default_markers() -> Vec<Marker> {
    vec![
        Marker { name: "TILTED TOWERS", kind: "HOT", x: 0.46, y: 0.44, enabled: true },
        Marker { name: "SHADY SANDS", kind: "HOT", x: 0.74, y: 0.72, enabled: true },
        Marker { name: "LAZY LAKE", kind: "SAFE", x: 0.34, y: 0.78, enabled: true },
        Marker { name: "SALTY SPRINGS", kind: "HOT", x: 0.64, y: 0.36, enabled: false },
        Marker { name: "RETAIL ROW", kind: "SAFE", x: 0.52, y: 0.22, enabled: false },
        Marker { name: "PLEASANT PARK", kind: "SAFE", x: 0.27, y: 0.28, enabled: false },
        Marker { name: "MISTY MEADOWS", kind: "FARM", x: 0.18, y: 0.52, enabled: false },
        Marker { name: "SUNNY STEPS", kind: "FARM", x: 0.82, y: 0.18, enabled: false },
    ]
}

#[derive(Debug, Clone)]
pub enum Message {
    ToggleMarker(usize),
    ToggleQuest(usize),
    ResetQuests,
    Notes(text_editor::Action),
    NotesSaved,
    QuestsSaved,
    Key(char),
    KeyClear,
    KeyBackspace,
    KeyEval,
    Level(String),
    Xp(String),
    Target(String),
}

pub fn update(state: &mut State, message: Message, shared: &Shared) -> Task<Message> {
    match message {
        Message::ToggleMarker(index) => {
            if let Some(marker) = state.markers.get_mut(index) {
                marker.enabled = !marker.enabled;
            }
            Task::none()
        }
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
            let body = state.notes.text();
            let store: Arc<Store> = shared.store.clone();
            Task::perform(
                async move {
                    let _ = tokio::task::spawn_blocking(move || store.kv_set("notes", &body)).await;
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

pub fn view<'a>(state: &'a State, shared: &'a Shared, p: Palette) -> Element<'a, Message> {
    let scale = shared.scale();

    column![
        ui::heading("BOITE A OUTILS & CARTE", p, scale),
        Space::new().height(Length::Fixed(10.0)),
        row![
            container(map_panel(state, p, scale)).width(Length::FillPortion(7)),
            Space::new().width(Length::Fixed(10.0)),
            container(quest_panel(state, p, scale)).width(Length::FillPortion(5)),
        ]
        .height(Length::Fixed(330.0)),
        Space::new().height(Length::Fixed(10.0)),
        row![
            container(xp_panel(state, p, scale)).width(Length::FillPortion(5)),
            Space::new().width(Length::Fixed(10.0)),
            container(notes_panel(state, p, scale)).width(Length::FillPortion(7)),
        ]
        .height(Length::Fill),
    ]
    .into()
}

fn map_panel<'a>(state: &'a State, p: Palette, scale: f32) -> Element<'a, Message> {
    let blueprint = canvas(Blueprint {
        markers: &state.markers,
        fg: p.fg(),
        muted: p.border(),
        surface: p.surface(),
    })
    .width(Length::Fill)
    .height(Length::Fixed(220.0));

    let mut legend = column![].spacing(3);
    for chunk in state.markers.iter().enumerate().take(8).collect::<Vec<_>>().chunks(4) {
        let mut line = row![].spacing(4);
        for (index, marker) in chunk {
            line = line.push(
                button(
                    text(format!(
                        "{} {} · {}",
                        if marker.enabled { "■" } else { "□" },
                        marker.name,
                        marker.kind
                    ))
                    .size(8.5)
                    .font(theme::MONO)
                    .color(if marker.enabled { p.bg() } else { p.muted() }),
                )
                .padding([3, 6])
                .style(theme::nav(p, marker.enabled))
                .on_press(Message::ToggleMarker(*index)),
            );
        }
        legend = legend.push(line);
    }

    ui::panel(
        column![
            ui::panel_header("CARTE TACTIQUE", "BLUEPRINT", p, scale),
            Space::new().height(Length::Fixed(6.0)),
            blueprint,
            Space::new().height(Length::Fixed(6.0)),
            legend,
        ],
        p,
    )
}

struct Blueprint<'a> {
    markers: &'a [Marker],
    fg: iced::Color,
    muted: iced::Color,
    surface: iced::Color,
}

impl canvas::Program<Message> for Blueprint<'_> {
    type State = ();

    fn draw(
        &self,
        _state: &Self::State,
        renderer: &iced::Renderer,
        _theme: &Theme,
        bounds: Rectangle,
        _cursor: mouse::Cursor,
    ) -> Vec<canvas::Geometry> {
        let mut frame = canvas::Frame::new(renderer, bounds.size());
        let stroke = canvas::Stroke {
            style: canvas::Style::Solid(self.muted),
            width: 1.0,
            ..canvas::Stroke::default()
        };

        // Grille de repérage.
        for step in 1..10 {
            let x = bounds.width * step as f32 / 10.0;
            let y = bounds.height * step as f32 / 10.0;
            frame.stroke(
                &canvas::Path::line(
                    iced::Point::new(x, 0.0),
                    iced::Point::new(x, bounds.height),
                ),
                stroke,
            );
            frame.stroke(
                &canvas::Path::line(
                    iced::Point::new(0.0, y),
                    iced::Point::new(bounds.width, y),
                ),
                stroke,
            );
        }

        // Contour stylisé de l'île (lignes blanches, fond noir).
        let coastline = [
            (0.30, 0.06),
            (0.62, 0.10),
            (0.80, 0.26),
            (0.92, 0.48),
            (0.84, 0.70),
            (0.62, 0.86),
            (0.34, 0.90),
            (0.16, 0.72),
            (0.10, 0.46),
            (0.18, 0.22),
        ];
        let path = canvas::Path::new(|builder| {
            let start = coastline[0];
            builder.move_to(iced::Point::new(
                start.0 * bounds.width,
                start.1 * bounds.height,
            ));
            for point in coastline.iter().skip(1) {
                builder.line_to(iced::Point::new(
                    point.0 * bounds.width,
                    point.1 * bounds.height,
                ));
            }
            builder.close();
        });
        frame.stroke(
            &path,
            canvas::Stroke {
                style: canvas::Style::Solid(self.fg),
                width: 1.0,
                ..canvas::Stroke::default()
            },
        );

        frame.fill(&path, self.surface);

        // Marqueurs : carrés pleins (actifs) ou contours (inactifs).
        for marker in self.markers {
            let center = iced::Point::new(marker.x * bounds.width, marker.y * bounds.height);
            let square = canvas::Path::rectangle(
                iced::Point::new(center.x - 3.0, center.y - 3.0),
                iced::Size::new(6.0, 6.0),
            );
            if marker.enabled {
                frame.fill(&square, self.fg);
            } else {
                frame.stroke(&square, stroke);
            }
        }

        vec![frame.into_geometry()]
    }
}

fn quest_panel<'a>(state: &'a State, p: Palette, scale: f32) -> Element<'a, Message> {
    let done = state.quests.iter().filter(|q| q.done).count();
    let total = state.quests.len().max(1);
    let percent = done * 100 / total;

    let mut list = column![].spacing(1);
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
            Space::new().height(Length::Fixed(6.0)),
            row![
                text(theme::ascii_bar(done as f32 / total as f32, 20))
                    .size(11.0)
                    .font(theme::MONO)
                    .color(p.fg()),
                Space::new().width(Length::Fill),
                text(format!("{percent} %"))
                    .size(14.0 * scale)
                    .font(theme::MONO_BOLD)
                    .color(p.fg()),
            ]
            .align_y(iced::Alignment::Center),
            Space::new().height(Length::Fixed(4.0)),
            ui::dim(format!("{done} / {total} terminées"), p, scale * 0.9),
            Space::new().height(Length::Fixed(6.0)),
            scrollable(list).height(Length::Fixed(210.0)),
            Space::new().height(Length::Fixed(4.0)),
            button(text("REINITIALISER").size(9.5).font(theme::MONO).color(p.fg()))
                .padding([3, 8])
                .style(theme::ghost(p))
                .on_press(Message::ResetQuests),
        ],
        p,
    )
}

fn xp_panel<'a>(state: &'a State, p: Palette, scale: f32) -> Element<'a, Message> {
    let level: f64 = state.level.trim().parse().unwrap_or(0.0);
    let xp: f64 = state.xp.trim().parse().unwrap_or(0.0);
    let target: f64 = state.target.trim().parse().unwrap_or(level);
    let needed = ((target - level) * LEVEL_XP - xp).max(0.0);

    let mut pad = column![].spacing(4);
    for keys in [['7', '8', '9', '/'], ['4', '5', '6', '*'], ['1', '2', '3', '-'], ['0', '.', '=', '+']] {
        let mut line = row![].spacing(4);
        for key in keys {
            let message = match key {
                '=' => Message::KeyEval,
                other => Message::Key(other),
            };
            line = line.push(
                button(
                    text(key.to_string())
                        .size(12.0)
                        .font(theme::MONO_BOLD)
                        .color(p.fg()),
                )
                .padding([5, 0])
                .width(Length::FillPortion(1))
                .style(theme::ghost(p))
                .on_press(message),
            );
        }
        pad = pad.push(line);
    }
    pad = pad.push(
        row![
            button(text("C").size(10.0).font(theme::MONO_BOLD).color(p.fg()))
                .padding([4, 0])
                .width(Length::FillPortion(1))
                .style(theme::ghost(p))
                .on_press(Message::KeyClear),
            button(text("<-").size(10.0).font(theme::MONO_BOLD).color(p.fg()))
                .padding([4, 0])
                .width(Length::FillPortion(1))
                .style(theme::ghost(p))
                .on_press(Message::KeyBackspace),
        ]
        .spacing(4),
    );

    ui::panel(
        column![
            ui::panel_header("CALCULATEUR XP", "ESTIMATION", p, scale),
            Space::new().height(Length::Fixed(6.0)),
            container(
                text(format!(
                    "{:>12}",
                    if state.keypad.is_empty() {
                        state.keypad_result.as_str()
                    } else {
                        state.keypad.as_str()
                    }
                ))
                .size(20.0 * scale)
                .font(theme::MONO_BOLD)
                .color(p.fg()),
            )
            .padding(6)
            .width(Length::Fill)
            .style(theme::frame(p)),
            Space::new().height(Length::Fixed(6.0)),
            pad,
            Space::new().height(Length::Fixed(8.0)),
            row![
                small_field("NIVEAU", &state.level, Message::Level, p, scale),
                small_field("XP ACTUEL", &state.xp, Message::Xp, p, scale),
                small_field("OBJECTIF", &state.target, Message::Target, p, scale),
            ]
            .spacing(6),
            Space::new().height(Length::Fixed(6.0)),
            text(format!("~{needed:.0} XP restants"))
                .size(13.0 * scale)
                .font(theme::MONO_BOLD)
                .color(p.fg()),
            ui::dim(
                format!("base {LEVEL_XP:.0} XP / niveau (estimation)"),
                p,
                scale * 0.85,
            ),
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
        ui::dim(label, p, scale * 0.85),
        text_input("0", value)
            .on_input(on_input)
            .padding(4)
            .size(10.0)
            .font(theme::MONO)
            .style(theme::input(p)),
    ]
    .spacing(2)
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
            Space::new().height(Length::Fixed(6.0)),
            container(
                text_editor(&state.notes)
                    .on_action(Message::Notes)
                    .padding(8)
                    .size(11.0)
                    .font(theme::MONO)
                    .height(Length::Fill),
            )
            .height(Length::Fill)
            .width(Length::Fill),
            ui::dim(
                "Notes locales (Markdown libre), conservées entre les sessions.",
                p,
                scale * 0.85,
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

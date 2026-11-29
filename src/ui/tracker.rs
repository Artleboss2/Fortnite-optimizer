//! Fortnite Tracker Hub : recherche, agrégats, armes, comparateur, temps de jeu.

use iced::widget::{button, canvas, column, container, row, scrollable, text, text_input, Space};
use iced::{mouse, Element, Length, Rectangle, Task, Theme};

use crate::app::{Page, Shared};
use crate::core::api::{self, Outcome, Overall, PlayerProfile};
use crate::theme::{self, Palette};
use crate::ui;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tab {
    Stats,
    History,
    Weapons,
    Compare,
}

impl Tab {
    const ALL: [Tab; 4] = [Tab::Stats, Tab::History, Tab::Weapons, Tab::Compare];

    fn label(self) -> &'static str {
        match self {
            Tab::Stats => "STATS",
            Tab::History => "HISTORIQUE",
            Tab::Weapons => "ARMES",
            Tab::Compare => "COMPARATEUR",
        }
    }
}

pub struct State {
    pub query: String,
    pub tab: Tab,
    pub profile: Option<PlayerProfile>,
    pub error: Option<String>,
    pub busy: bool,
    pub latency: u128,
    pub compare_query: String,
    pub compare: Option<PlayerProfile>,
    pub compare_error: Option<String>,
    pub manual_hours: String,
}

impl Default for State {
    fn default() -> Self {
        Self {
            query: String::new(),
            tab: Tab::Stats,
            profile: None,
            error: None,
            busy: false,
            latency: 0,
            compare_query: String::new(),
            compare: None,
            compare_error: None,
            manual_hours: String::new(),
        }
    }
}

pub enum Action {
    Navigate(Page),
}

#[derive(Debug, Clone)]
pub enum Message {
    Query(String),
    Search,
    Profile(Outcome<PlayerProfile>),
    Tab(Tab),
    CompareQuery(String),
    Compare,
    Compared(Outcome<PlayerProfile>),
    Hours(String),
    Nav(Page),
}

pub fn action(message: &Message) -> Option<Action> {
    match message {
        Message::Nav(page) => Some(Action::Navigate(*page)),
        _ => None,
    }
}

pub fn update(state: &mut State, message: Message, shared: &Shared) -> Task<Message> {
    match message {
        Message::Query(value) => {
            state.query = value;
            Task::none()
        }
        Message::Search => {
            let name = if state.query.trim().is_empty() {
                shared.settings.epic_name.trim().to_string()
            } else {
                state.query.trim().to_string()
            };
            if name.is_empty() {
                state.error = Some("pseudo Epic requis".into());
                return Task::none();
            }
            state.busy = true;
            state.error = None;
            state.query = name.clone();
            shared
                .note(crate::core::log::Level::Net, format!("recherche joueur {name}"));
            let api = shared.api.clone();
            Task::perform(api.profile(name), Message::Profile)
        }
        Message::Profile(outcome) => {
            state.busy = false;
            state.latency = outcome.ms;
            match outcome.result {
                Ok(profile) => {
                    shared.note(
                        crate::core::log::Level::Net,
                        format!("profil {} · {} ms", profile.name, outcome.ms),
                    );
                    if profile.demo {
                        shared.note(
                            crate::core::log::Level::Warn,
                            "profil de démonstration (clé API absente)",
                        );
                    }
                    state.error = None;
                    state.profile = Some(profile);
                }
                Err(err) => {
                    // Sans clé API, on affiche explicitement un jeu de démo exportable.
                    shared.note(
                        crate::core::log::Level::Warn,
                        format!("profil indisponible: {err}"),
                    );
                    state.error = Some(err);
                    if shared.settings.api_key().is_none() {
                        state.profile = Some(PlayerProfile::demo(&state.query));
                    }
                }
            }
            Task::none()
        }
        Message::Tab(tab) => {
            state.tab = tab;
            Task::none()
        }
        Message::CompareQuery(value) => {
            state.compare_query = value;
            Task::none()
        }
        Message::Compare => {
            let name = if state.compare_query.trim().is_empty() {
                shared.settings.epic_name.trim().to_string()
            } else {
                state.compare_query.trim().to_string()
            };
            if name.is_empty() {
                state.compare_error = Some("pseudo requis".into());
                return Task::none();
            }
            state.compare_error = None;
            let api = shared.api.clone();
            Task::perform(api.profile(name), Message::Compared)
        }
        Message::Compared(outcome) => {
            match outcome.result {
                Ok(profile) => {
                    state.compare_error = None;
                    state.compare = Some(profile);
                }
                Err(err) => {
                    shared.note(
                        crate::core::log::Level::Warn,
                        format!("comparaison impossible: {err}"),
                    );
                    state.compare_error = Some(err);
                }
            }
            Task::none()
        }
        Message::Hours(value) => {
            state.manual_hours = value;
            Task::none()
        }
        Message::Nav(_) => Task::none(),
    }
}

// ---------------------------------------------------------------------------
// Vue
// ---------------------------------------------------------------------------

pub fn view<'a>(state: &'a State, shared: &'a Shared, p: Palette) -> Element<'a, Message> {
    let scale = shared.scale();

    let search = row![
        text_input("pseudo Epic Games", &state.query)
            .on_input(Message::Query)
            .on_submit(Message::Search)
            .padding(6)
            .size(11.0)
            .font(theme::MONO)
            .style(theme::input(p))
            .width(Length::Fixed(260.0)),
        button(text("RECHERCHER").size(10.0).font(theme::MONO_BOLD).color(p.fg()))
            .padding([6, 10])
            .style(theme::solid(p))
            .on_press(Message::Search),
        Space::new().width(Length::Fixed(8.0)),
        ui::dim(
            if state.busy {
                "[CHARGEMENT]".to_string()
            } else if !state.latency_ms_placeholder() {
                format!("{} ms", state.latency)
            } else {
                "en attente".to_string()
            },
            p,
            scale,
        ),
        Space::new().width(Length::Fill),
        button(text("CONFIGURER").size(10.0).font(theme::MONO).color(p.fg()))
            .padding([6, 10])
            .style(theme::ghost(p))
            .on_press(Message::Nav(Page::Settings)),
    ]
    .spacing(8)
    .align_y(iced::Alignment::Center);

    let tabs = row![
        for_each_tab(state.tab, p)
    ];

    let content: Element<'a, Message> = match state.tab {
        Tab::Stats => stats_tab(state, p, scale),
        Tab::History => history_tab(state, p, scale),
        Tab::Weapons => weapons_tab(p, scale),
        Tab::Compare => compare_tab(state, p, scale, shared),
    };

    column![
        ui::heading("FORTNITE TRACKER HUB", p, scale),
        Space::new().height(Length::Fixed(8.0)),
        search,
        Space::new().height(Length::Fixed(10.0)),
        tabs,
        Space::new().height(Length::Fixed(10.0)),
        scrollable(content).height(Length::Fill),
    ]
    .into()
}

fn for_each_tab<'a>(current: Tab, p: Palette) -> Element<'a, Message> {
    let mut line = row![].spacing(4);
    for tab in Tab::ALL {
        line = line.push(
            button(
                text(tab.label())
                    .size(10.0)
                    .font(theme::MONO_BOLD)
                    .color(if tab == current { p.bg() } else { p.fg() }),
            )
            .padding([5, 12])
            .style(theme::nav(p, tab == current))
            .on_press(Message::Tab(tab)),
        );
    }
    line.into()
}

impl State {
    fn latency_ms_placeholder(&self) -> bool {
        self.latency == 0
    }
}

fn stats_tab<'a>(state: &'a State, p: Palette, scale: f32) -> Element<'a, Message> {
    let Some(profile) = &state.profile else {
        return empty_panel(state, p, scale);
    };

    let overall = &profile.lifetime;

    let left = ui::panel(
        column![
            ui::panel_header(
                "CARRIERE",
                if profile.demo { "DEMO" } else { "API" },
                p,
                scale
            ),
            Space::new().height(Length::Fixed(6.0)),
            text(profile.name.as_str())
                .size(18.0 * scale)
                .font(theme::MONO_BOLD)
                .color(p.fg()),
            ui::dim(
                format!(
                    "niveau {} · {} parties",
                    profile.level.unwrap_or(0),
                    overall.matches
                ),
                p,
                scale,
            ),
            Space::new().height(Length::Fixed(10.0)),
            ui::bar_row(
                "K/D GLOBAL",
                (overall.kd as f32 / 3.0).min(1.0),
                format!("{:.2}", overall.kd),
                p
            ),
            ui::bar_row(
                "WIN RATE",
                (overall.win_rate as f32 / 25.0).min(1.0),
                format!("{:.1} %", overall.win_rate),
                p
            ),
            ui::bar_row(
                "KILLS / MATCH",
                (overall.kills_per_match as f32 / 8.0).min(1.0),
                format!("{:.2}", overall.kills_per_match),
                p
            ),
            Space::new().height(Length::Fixed(10.0)),
            row![
                pair("KILLS", format!("{}", overall.kills), p, scale),
                pair("VICTOIRES", format!("{}", overall.wins), p, scale),
                pair("MORTS", format!("{}", overall.deaths), p, scale),
                pair("SURVECUS", format!("{}", overall.players_outlived), p, scale),
            ]
            .spacing(20),
        ],
        p,
    );

    let right = ui::panel(
        column![
            ui::panel_header("PAR MODE", "AGREGATS", p, scale),
            Space::new().height(Length::Fixed(8.0)),
            table_header(p),
            mode_row("SOLO", &profile.solo, p),
            mode_row("DUO", &profile.duo, p),
            mode_row("SQUAD", &profile.squad, p),
            Space::new().height(Length::Fixed(10.0)),
            ui::dim(
                "Les totaux proviennent de l'API publique (agrégats, pas de liste de matchs).",
                p,
                scale * 0.9,
            ),
            Space::new().height(Length::Fixed(12.0)),
            ui::panel_header("PROGRESSION SAISON", "PROJECTION", p, scale),
            Space::new().height(Length::Fixed(6.0)),
            chart(state, p, scale),
        ],
        p,
    );

    column![
        row![
            container(left).width(Length::FillPortion(5)),
            Space::new().width(Length::Fixed(10.0)),
            container(right).width(Length::FillPortion(7)),
        ],
        Space::new().height(Length::Fixed(10.0)),
        playtime_panel(state, profile, p, scale),
    ]
    .into()
}

fn empty_panel<'a>(state: &'a State, p: Palette, scale: f32) -> Element<'a, Message> {
    ui::panel(
        column![
            ui::panel_header("AUCUN PROFIL", "—", p, scale),
            Space::new().height(Length::Fixed(8.0)),
            ui::dim(
                "Saisir un pseudo Epic puis lancer la recherche.",
                p,
                scale,
            ),
            ui::dim(
                "Un pseudo valide évite une requête API inutile.",
                p,
                scale,
            ),
            match &state.error {
                Some(err) => ui::dim(err, p, scale),
                None => ui::dim("", p, scale),
            },
        ],
        p,
    )
}

fn table_header<'a>(p: Palette) -> Element<'a, Message> {
    row![
        text("MODE").size(9.5).font(theme::MONO_BOLD).color(p.muted()),
        cell("PARTIES", p, 9.5),
        cell("VICTOIRES", p, 9.5),
        cell("KILLS", p, 9.5),
        cell("K/D", p, 9.5),
    ]
    .spacing(6)
    .into()
}

fn cell<'a>(value: &'a str, p: Palette, size: f32) -> Element<'a, Message> {
    container(text(value).size(size).font(theme::MONO).color(p.muted()))
        .width(Length::FillPortion(1))
        .into()
}

fn mode_row<'a>(label: &'a str, stats: &Overall, p: Palette) -> Element<'a, Message> {
    row![
        container(text(label).size(10.0).font(theme::MONO_BOLD).color(p.fg()))
            .width(Length::FillPortion(1)),
        container(
            text(format!("{}", stats.matches))
                .size(10.0)
                .font(theme::MONO)
                .color(p.fg())
        )
        .width(Length::FillPortion(1)),
        container(
            text(format!("{}", stats.wins))
                .size(10.0)
                .font(theme::MONO)
                .color(p.fg())
        )
        .width(Length::FillPortion(1)),
        container(
            text(format!("{}", stats.kills))
                .size(10.0)
                .font(theme::MONO)
                .color(p.fg())
        )
        .width(Length::FillPortion(1)),
        container(
            text(format!("{:.2}", stats.kd))
                .size(10.0)
                .font(theme::MONO_BOLD)
                .color(p.fg())
        )
        .width(Length::FillPortion(1)),
    ]
    .spacing(6)
    .into()
}

fn pair<'a>(label: &'a str, value: String, p: Palette, scale: f32) -> Element<'a, Message> {
    column![
        text(value)
            .size(15.0 * scale)
            .font(theme::MONO_BOLD)
            .color(p.fg()),
        ui::dim(label, p, scale * 0.9),
    ]
    .into()
}

fn chart<'a>(state: &'a State, p: Palette, scale: f32) -> Element<'a, Message> {
    let series = state
        .profile
        .as_ref()
        .map(api::season_series)
        .unwrap_or_default();

    let labels: Vec<String> = series.iter().map(|(label, _)| label.clone()).collect();

    let canvas = canvas(SeasonChart {
        series,
        fg: p.fg(),
        muted: p.border(),
    })
    .width(Length::Fill)
    .height(Length::Fixed(140.0));

    let mut legend = row![].spacing(0);
    for label in labels {
        legend = legend.push(
            container(
                text(label)
                    .size(8.5)
                    .font(theme::MONO)
                    .color(p.muted()),
            )
            .width(Length::FillPortion(1))
            .align_x(iced::Alignment::Center),
        );
    }

    column![canvas, legend, ui::dim("Projection linéaire — pas d'historique officiel par saison.", p, scale * 0.85)].spacing(4).into()
}

struct SeasonChart {
    series: Vec<(String, f32)>,
    fg: iced::Color,
    muted: iced::Color,
}

impl canvas::Program<Message> for SeasonChart {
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
        if self.series.len() < 2 {
            return vec![frame.into_geometry()];
        }

        let pad_left = 6.0;
        let pad_right = 6.0;
        let pad_top = 8.0;
        let pad_bottom = 6.0;
        let width = (bounds.width - pad_left - pad_right).max(1.0);
        let height = (bounds.height - pad_top - pad_bottom).max(1.0);

        let max = self
            .series
            .iter()
            .map(|(_, value)| *value)
            .fold(0.0_f32, f32::max)
            .max(1.0);

        // Grille : 4 lignes horizontales discrètes.
        for step in 0..=4 {
            let y = pad_top + height - (height * step as f32 / 4.0);
            let path = canvas::Path::line(
                iced::Point::new(pad_left, y),
                iced::Point::new(pad_left + width, y),
            );
            frame.stroke(
                &path,
                canvas::Stroke {
                    style: canvas::Style::Solid(self.muted),
                    width: 1.0,
                    ..canvas::Stroke::default()
                },
            );
        }

        let count = self.series.len();
        let point = |index: usize, value: f32| {
            let x = pad_left + width * index as f32 / (count - 1) as f32;
            let y = pad_top + height - (value / max) * height;
            iced::Point::new(x, y)
        };

        let line = canvas::Path::new(|builder| {
            let (_, first) = &self.series[0];
            builder.move_to(point(0, *first));
            for (index, (_, value)) in self.series.iter().enumerate().skip(1) {
                builder.line_to(point(index, *value));
            }
        });
        frame.stroke(
            &line,
            canvas::Stroke {
                style: canvas::Style::Solid(self.fg),
                width: 1.0,
                ..canvas::Stroke::default()
            },
        );

        // Points carrés, conformes au thème.
        for (index, (_, value)) in self.series.iter().enumerate() {
            let center = point(index, *value);
            let square = canvas::Path::rectangle(
                iced::Point::new(center.x - 2.0, center.y - 2.0),
                iced::Size::new(4.0, 4.0),
            );
            frame.fill(&square, self.fg);
        }

        vec![frame.into_geometry()]
    }
}

fn playtime_panel<'a>(
    state: &'a State,
    profile: &'a PlayerProfile,
    p: Palette,
    scale: f32,
) -> Element<'a, Message> {
    let manual: f64 = state.manual_hours.trim().parse().unwrap_or(0.0);
    let total = profile.hours() + manual;
    let hours = total.floor() as u64;
    let minutes = ((total - hours as f64) * 60.0) as u64;

    ui::panel(
        row![
            column![
                ui::panel_header("TEMPS DE JEU", "COMPTEUR", p, scale),
                Space::new().height(Length::Fixed(6.0)),
                text(format!("{hours:04}:{minutes:02}"))
                    .size(24.0 * scale)
                    .font(theme::MONO_BOLD)
                    .color(p.fg()),
                ui::dim(
                    format!(
                        "{:.0} h API + {:.1} h manuelles",
                        profile.hours(),
                        manual
                    ),
                    p,
                    scale * 0.9
                ),
            ],
            Space::new().width(Length::Fill),
            column![
                ui::dim("AJOUT MANUEL (H)", p, scale * 0.9),
                text_input("0", &state.manual_hours)
                    .on_input(Message::Hours)
                    .padding(6)
                    .size(11.0)
                    .font(theme::MONO)
                    .style(theme::input(p))
                    .width(Length::Fixed(110.0)),
            ]
            .spacing(4),
        ]
        .align_y(iced::Alignment::Center),
        p,
    )
}

fn history_tab<'a>(state: &'a State, p: Palette, scale: f32) -> Element<'a, Message> {
    let Some(profile) = &state.profile else {
        return empty_panel(state, p, scale);
    };

    let rows = [
        ("SOLO", &profile.solo),
        ("DUO", &profile.duo),
        ("SQUAD", &profile.squad),
        ("TOUS MODES", &profile.lifetime),
    ];

    let mut list = column![].spacing(2);
    for (label, stats) in rows {
        list = list.push(
            container(
                row![
                    text(label)
                        .size(10.5)
                        .font(theme::MONO_BOLD)
                        .color(p.fg())
                        .width(Length::Fixed(100.0)),
                    text(format!("{:>5} parties", stats.matches))
                        .size(10.5)
                        .font(theme::MONO)
                        .color(p.fg())
                        .width(Length::Fixed(120.0)),
                    text(format!("{:>4} tops", stats.top10 + stats.top25))
                        .size(10.5)
                        .font(theme::MONO)
                        .color(p.fg())
                        .width(Length::Fixed(100.0)),
                    text(format!("{:>5} kills", stats.kills))
                        .size(10.5)
                        .font(theme::MONO)
                        .color(p.fg())
                        .width(Length::Fixed(110.0)),
                    text(theme::ascii_bar(
                        (stats.win_rate as f32 / 20.0).min(1.0),
                        12
                    ))
                    .size(10.5)
                    .font(theme::MONO)
                    .color(p.fg()),
                ]
                .spacing(6)
                .align_y(iced::Alignment::Center),
            )
            .padding([5, 6])
            .width(Length::Fill)
            .style(theme::frame(p)),
        );
    }

    ui::panel(
        column![
            ui::panel_header("HISTORIQUE", "AGREGATS PAR MODE", p, scale),
            Space::new().height(Length::Fixed(8.0)),
            list,
            Space::new().height(Length::Fixed(10.0)),
            ui::dim(
                "L'API publique expose des agrégats par mode, pas les matchs un par un.",
                p,
                scale * 0.9,
            ),
            ui::dim(
                "Aucune ligne n'est inventée : chaque compteur vient de l'API.",
                p,
                scale * 0.9,
            ),
        ],
        p,
    )
}

const WEAPONS: &[(&str, &str, f32, &str)] = &[
    ("Assault Rifle", "AR", 0.72, "Polyvalente, 30 balles"),
    ("SCAR / Ranger", "AR", 0.80, "Précision meilleure, cadence stable"),
    ("Pump Shotgun", "SG", 0.95, "Dégâts par balle maximaux"),
    ("Tactical Shotgun", "SG", 0.78, "Cadence, dégâts réduits"),
    ("SMG", "SMG", 0.83, "Corps à corps, contrôle de recul"),
    ("Sniper", "SNIPE", 0.66, "Une balle, zéro erreur permise"),
    ("Rocket Launcher", "EXPLO", 0.58, "Pression sur les structures"),
    ("Marksman Rifle", "DMR", 0.70, "Mi-distance, têtes"),
];

fn weapons_tab<'a>(p: Palette, scale: f32) -> Element<'a, Message> {
    let mut list = column![].spacing(4);
    for (name, category, score, note) in WEAPONS {
        list = list.push(
            container(
                column![
                    row![
                        text(*name)
                            .size(10.5)
                            .font(theme::MONO_BOLD)
                            .color(p.fg())
                            .width(Length::Fixed(160.0)),
                        ui::tag(*category, p, false),
                        Space::new().width(Length::Fill),
                        text(format!("{:.0} %", score * 100.0))
                            .size(10.5)
                            .font(theme::MONO_BOLD)
                            .color(p.fg()),
                    ]
                    .spacing(8)
                    .align_y(iced::Alignment::Center),
                    text(theme::ascii_bar(*score, 24))
                        .size(10.5)
                        .font(theme::MONO)
                        .color(p.fg()),
                    ui::dim(*note, p, scale * 0.9),
                ]
                .spacing(2),
            )
            .padding(6)
            .width(Length::Fill)
            .style(theme::frame(p)),
        );
    }

    ui::panel(
        column![
            ui::panel_header("STATISTIQUES PAR ARME", "REFERENTIEL LOCAL", p, scale),
            Space::new().height(Length::Fixed(8.0)),
            list,
            Space::new().height(Length::Fixed(8.0)),
            ui::dim(
                "Scores d'efficacité issus du référentiel local, pas de l'API.",
                p,
                scale * 0.9,
            ),
        ],
        p,
    )
}

fn compare_tab<'a>(
    state: &'a State,
    p: Palette,
    scale: f32,
    shared: &Shared,
) -> Element<'a, Message> {
    let left = state.profile.as_ref();
    let right = state.compare.as_ref();

    let header = row![
        text_input("second pseudo Epic", &state.compare_query)
            .on_input(Message::CompareQuery)
            .on_submit(Message::Compare)
            .padding(6)
            .size(11.0)
            .font(theme::MONO)
            .style(theme::input(p))
            .width(Length::Fixed(220.0)),
        button(text("COMPARER").size(10.0).font(theme::MONO_BOLD).color(p.fg()))
            .padding([6, 10])
            .style(theme::ghost(p))
            .on_press(Message::Compare),
        ui::dim(
            state.compare_error.as_deref().unwrap_or(""),
            p,
            scale * 0.9,
        ),
    ]
    .spacing(8)
    .align_y(iced::Alignment::Center);

    let body = match (left, right) {
        (Some(a), Some(b)) => row![
            container(compare_column(a, b, true, p, scale)).width(Length::FillPortion(1)),
            container(text(""))
                .width(Length::Fixed(1.0))
                .height(Length::Fixed(220.0))
                .style(move |_| container::Style {
                    background: Some(p.fg().into()),
                    ..container::Style::default()
                }),
            container(compare_column(b, a, false, p, scale)).width(Length::FillPortion(1)),
        ]
        .spacing(12),
        _ => row![
            ui::dim(
                format!(
                    "Charger un profil principal{} puis un second pour comparer.",
                    if shared.settings.epic_name.is_empty() {
                        ""
                    } else {
                        " (recherche)"
                    }
                ),
                p,
                scale,
            ),
        ],
    };

    ui::panel(
        column![
            ui::panel_header("COMPARATEUR", "1 VS 1", p, scale),
            Space::new().height(Length::Fixed(8.0)),
            header,
            Space::new().height(Length::Fixed(10.0)),
            body,
        ],
        p,
    )
}

fn compare_column<'a>(
    me: &'a PlayerProfile,
    other: &'a PlayerProfile,
    inverted_highlight: bool,
    p: Palette,
    scale: f32,
) -> Element<'a, Message> {
    let mut list = column![
        text(me.name.as_str())
            .size(14.0 * scale)
            .font(theme::MONO_BOLD)
            .color(p.fg()),
        Space::new().height(Length::Fixed(6.0)),
    ]
    .spacing(3);

    let rows: [(&str, f64, f64); 5] = [
        ("K/D", me.lifetime.kd, other.lifetime.kd),
        ("VICTOIRES", me.lifetime.wins as f64, other.lifetime.wins as f64),
        ("KILLS", me.lifetime.kills as f64, other.lifetime.kills as f64),
        ("PARTIES", me.lifetime.matches as f64, other.lifetime.matches as f64),
        ("WIN RATE", me.lifetime.win_rate, other.lifetime.win_rate),
    ];

    for (label, mine, theirs) in rows {
        let better = mine > theirs;
        let style_color = if better {
            p.fg()
        } else if inverted_highlight {
            p.muted()
        } else {
            p.muted()
        };
        list = list.push(
            container(
                row![
                    text(label)
                        .size(10.0)
                        .font(theme::MONO)
                        .color(p.muted())
                        .width(Length::Fixed(90.0)),
                    text(format_value(mine))
                        .size(11.0)
                        .font(if better {
                            theme::MONO_BOLD
                        } else {
                            theme::MONO
                        })
                        .color(style_color),
                    Space::new().width(Length::Fill),
                    ui::tag(
                        if better {
                            "MEILLEUR"
                        } else if (mine - theirs).abs() < f64::EPSILON {
                            "EGAL"
                        } else {
                            "—"
                        },
                        p,
                        better,
                    ),
                ]
                .spacing(6)
                .align_y(iced::Alignment::Center),
            )
            .padding([3, 4])
            .width(Length::Fill)
            .style(theme::frame(p)),
        );
    }

    list.into()
}

fn format_value(value: f64) -> String {
    if value.fract().abs() < f64::EPSILON {
        format!("{}", value as i64)
    } else {
        format!("{value:.2}")
    }
}

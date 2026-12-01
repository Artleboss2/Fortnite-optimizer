//! Accueil / Hub central : statut serveurs, profil, carte, boutique, actus.
//!
//! Les appels réseau sont enchaînés un par un (statut → composants → boutique
//! → actus → icônes) pour ne jamais saturer la bande passante ni les 2 cœurs.
//! Les endpoints utilisés sont publics : aucune clé n'est requise ici.

use iced::widget::{column, container, image, row, scrollable, text, Space};
use iced::{Alignment, ContentFit, Element, Length, Task};

use crate::app::{Page, Shared};
use crate::core::api::{self, Outcome};
use crate::core::log::Level;
use crate::theme::{self, Palette};
use crate::ui::{self, map};

#[derive(Default)]
pub struct State {
    pub status: Option<api::ServerStatus>,
    pub components: Vec<api::Component>,
    pub shop: Option<api::Shop>,
    pub profile: Option<api::PlayerProfile>,
    pub news: Vec<api::NewsItem>,
    pub icons: Vec<Option<image::Handle>>,
    pub busy: bool,
    pub latency: u128,
    pub error: Option<String>,
    pub updated_at: Option<String>,
    /// Génération de synchronisation : les réponses d'un cycle précédent sont
    /// ignorées, elles ne peuvent donc pas écraser l'état courant.
    pub run: u64,
}

#[derive(Debug, Clone)]
pub enum Message {
    Refresh,
    Status(u64, Outcome<api::ServerStatus>),
    Components(u64, Outcome<Vec<api::Component>>),
    Shop(u64, Outcome<api::Shop>),
    Profile(u64, Outcome<api::PlayerProfile>),
    News(u64, Outcome<Vec<api::NewsItem>>),
    Icon {
        run: u64,
        index: usize,
        image: Result<image::Handle, String>,
    },
    Nav(Page),
    Map(map::Message),
}

pub fn update(state: &mut State, message: Message, shared: &Shared) -> Task<Message> {
    // Course : une réponse d'un cycle précédent ne doit jamais écraser l'état
    // du cycle en cours (statut, boutique, icônes, actus).
    match &message {
        Message::Status(run, _)
        | Message::Components(run, _)
        | Message::Shop(run, _)
        | Message::Profile(run, _)
        | Message::News(run, _) => {
            if *run != state.run {
                return Task::none();
            }
        }
        Message::Icon { run, .. } if *run != state.run => return Task::none(),
        _ => {}
    }

    match message {
        Message::Refresh => {
            state.run += 1;
            let run = state.run;
            state.busy = true;
            state.error = None;
            shared.note(Level::Net, "synchronisation du hub");
            let api = shared.api.clone();
            Task::perform(api.status(), move |outcome| Message::Status(run, outcome))
        }
        Message::Status(run, outcome) => {
            state.latency = outcome.ms;
            match outcome.result {
                Ok(status) => {
                    shared.note(
                        Level::Net,
                        format!("statut Epic: {} ({} ms)", status.summary, outcome.ms),
                    );
                    state.status = Some(status);
                    let api = shared.api.clone();
                    Task::perform(api.components(), move |outcome| {
                        Message::Components(run, outcome)
                    })
                }
                Err(err) => {
                    shared.note(Level::Error, format!("statut Epic indisponible: {err}"));
                    state.error = Some(err);
                    state.busy = false;
                    Task::none()
                }
            }
        }
        Message::Components(run, outcome) => {
            if let Ok(components) = outcome.result {
                state.components = components;
            }
            let api = shared.api.clone();
            Task::perform(api.shop(), move |outcome| Message::Shop(run, outcome))
        }
        Message::Shop(run, outcome) => {
            match outcome.result {
                Ok(shop) => {
                    shared.note(
                        Level::Net,
                        format!("boutique: {} articles ({} ms)", shop.items.len(), outcome.ms),
                    );
                    state.icons = vec![None; shop.items.len()];
                    state.shop = Some(shop);
                    let api = shared.api.clone();
                    // Profil, actus et vignettes partent ensemble : plus aucune
                    // étape ne peut rester bloquée si un pseudo est absent.
                    return Task::batch([
                        fetch_profile(shared, run),
                        load_icon(state, shared, run, 0),
                        Task::perform(api.news(), move |outcome| Message::News(run, outcome)),
                    ]);
                }
                Err(err) => {
                    shared.note(Level::Warn, format!("boutique indisponible: {err}"));
                    state.error = Some(err);
                    state.shop = None;
                    state.icons.clear();
                }
            }
            let api = shared.api.clone();
            Task::batch([
                fetch_profile(shared, run),
                Task::perform(api.news(), move |outcome| Message::News(run, outcome)),
            ])
        }
        Message::Profile(_, outcome) => {
            match outcome {
                Outcome {
                    result: Ok(profile),
                    ms,
                } => {
                    shared.note(
                        Level::Net,
                        format!("profil {} chargé ({} ms)", profile.name, ms),
                    );
                    state.profile = Some(profile);
                }
                Outcome {
                    result: Err(err),
                    ms,
                } => {
                    shared.note(
                        Level::Warn,
                        format!("profil indisponible après {} ms: {err}", ms),
                    );
                    state.profile = None;
                }
            }
            Task::none()
        }
        Message::News(_, outcome) => {
            match outcome.result {
                Ok(news) => state.news = news,
                Err(err) => {
                    shared.note(Level::Warn, format!("actus indisponibles: {err}"));
                    state.news.clear();
                }
            }
            state.busy = false;
            state.updated_at = Some(crate::core::hms(crate::core::unix_now()));
            Task::none()
        }
        Message::Icon { run, index, image } => {
            match image {
                Ok(handle) => {
                    if let Some(slot) = state.icons.get_mut(index) {
                        *slot = Some(handle);
                    }
                }
                Err(err) => {
                    shared.note(Level::Warn, format!("icône {index}: {err}"));
                }
            }
            load_icon(state, shared, run, index + 1)
        }
        Message::Nav(_) | Message::Map(_) => Task::none(),
    }
}

fn fetch_profile(shared: &Shared, run: u64) -> Task<Message> {
    let name = shared.settings.epic_name.trim().to_string();
    let api = shared.api.clone();
    if name.is_empty() {
        return Task::none();
    }
    Task::perform(api.profile(name), move |outcome| {
        Message::Profile(run, outcome)
    })
}

/// Charge les visuels de boutique un par un (boutique complète).
fn load_icon(state: &State, shared: &Shared, run: u64, index: usize) -> Task<Message> {
    const MAX_ICONS: usize = 80;
    let Some(shop) = &state.shop else {
        return Task::none();
    };
    if index >= shop.items.len().min(MAX_ICONS) {
        return Task::none();
    }
    match shop.items[index].icon_url.clone() {
        Some(url) => {
            let api = shared.api.clone();
            Task::perform(
                async move {
                    let bytes = api.fetch_png(url, 256).await?;
                    // Décodage hors du runtime : aucun worker Tokio immobilisé.
                    crate::core::blocking(move || ui::decode_image(bytes))
                        .await
                        .and_then(|decoded| decoded)
                },
                move |image| Message::Icon { run, index, image },
            )
        }
        None => load_icon(state, shared, run, index + 1),
    }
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
    let online = state
        .status
        .as_ref()
        .map(|s| s.operational())
        .unwrap_or(false);

    let header = row![
        ui::heading("HUB CENTRAL", p, scale),
        Space::new().width(Length::Fixed(12.0)),
        ui::tag(
            if online {
                "SERVEURS OK"
            } else if state.status.is_some() {
                "INCIDENT"
            } else {
                "HORS-LIGNE"
            },
            p,
            online,
        ),
        Space::new().width(Length::Fill),
        ui::hint(
            match (&state.updated_at, state.latency) {
                (Some(at), ms) => format!("sync {at} · {ms} ms"),
                (None, _) if state.busy => "SYNCHRONISATION...".to_string(),
                _ => "aucune synchronisation".to_string(),
            },
            p,
            scale,
        ),
        Space::new().width(Length::Fixed(10.0)),
        ui::subtle("RAFRAICHIR", p, Message::Refresh),
    ]
    .align_y(Alignment::Center);

    let mut body = column![header, Space::new().height(Length::Fixed(14.0))].spacing(0);

    if let Some(err) = &state.error {
        body = body.push(
            container(
                row![
                    ui::badge("ERREUR API", p, p.danger()),
                    text(err).size(10.5).font(theme::MONO).color(p.muted()),
                ]
                .spacing(10)
                .align_y(Alignment::Center),
            )
            .padding([8, 12])
            .width(Length::Fill)
            .style(theme::frame(p)),
        );
        body = body.push(Space::new().height(Length::Fixed(12.0)));
    }

    body = body.push(
        row![
            container(status_panel(state, p, scale))
                .width(Length::FillPortion(5))
                .height(Length::Fill),
            Space::new().width(Length::Fixed(14.0)),
            container(profile_panel(state, shared, p, scale))
                .width(Length::FillPortion(4))
                .height(Length::Fill),
            Space::new().width(Length::Fixed(14.0)),
            container(session_panel(p, scale))
                .width(Length::FillPortion(3))
                .height(Length::Fill),
        ]
        .height(Length::Fixed(244.0)),
    );

    body = body.push(Space::new().height(Length::Fixed(14.0)));
    body = body.push(
        row![
            container(map::panel(game_map, p, scale, "CARTE DU JOUR").map(Message::Map))
                .width(Length::FillPortion(7))
                .height(Length::Fill),
            Space::new().width(Length::Fixed(14.0)),
            container(news_panel(state, p, scale))
                .width(Length::FillPortion(5))
                .height(Length::Fill),
        ]
        .height(Length::Fixed(400.0)),
    );

    body = body.push(Space::new().height(Length::Fixed(14.0)));
    body = body.push(shop_panel(state, p, scale));

    scrollable(body.width(Length::Fill)).height(Length::Fill).into()
}

fn status_panel<'a>(state: &'a State, p: Palette, scale: f32) -> Element<'a, Message> {
    let mut list = column![].spacing(6);
    if state.components.is_empty() {
        list = list.push(ui::hint("aucun composant Epic publié", p, scale));
    }
    for component in state.components.iter().take(6) {
        let ok = component.status == "operational";
        list = list.push(
            row![
                container(Space::new())
                    .width(Length::Fixed(8.0))
                    .height(Length::Fixed(8.0))
                    .style(move |_| container::Style {
                        background: Some(if ok { p.positive() } else { p.warning() }.into()),
                        border: iced::Border {
                            radius: 999.0.into(),
                            ..iced::Border::default()
                        },
                        ..container::Style::default()
                    }),
                text(component.name.as_str())
                    .size(10.5)
                    .font(theme::MONO)
                    .line_height(theme::LINE)
                    .color(p.fg()),
                Space::new().width(Length::Fill),
                ui::badge(
                    component.status.as_str(),
                    p,
                    if ok { p.positive() } else { p.warning() },
                ),
            ]
            .spacing(9)
            .align_y(Alignment::Center),
        );
    }

    ui::panel(
        column![
            ui::panel_header(
                "STATUT DES SERVEURS",
                state
                    .status
                    .as_ref()
                    .map(|s| s.summary.as_str())
                    .unwrap_or("inconnu"),
                p,
                scale,
            ),
            Space::new().height(Length::Fixed(10.0)),
            scrollable(container(list).padding(iced::Padding {
                top: 0.0,
                right: 10.0,
                bottom: 0.0,
                left: 0.0,
            }))
            .height(Length::Fixed(150.0)),
            Space::new().height(Length::Fixed(10.0)),
            row![
                ui::hint("LATENCE", p, scale),
                Space::new().width(Length::Fill),
                text(format!("{} ms", state.latency))
                    .size(11.5)
                    .font(theme::MONO_BOLD)
                    .line_height(theme::LINE)
                    .color(p.fg()),
            ],
        ],
        p,
    )
}

fn profile_panel<'a>(
    state: &'a State,
    shared: &'a Shared,
    p: Palette,
    scale: f32,
) -> Element<'a, Message> {
    let name = if !shared.settings.epic_name.trim().is_empty() {
        shared.settings.epic_name.clone()
    } else {
        "NON CONFIGURE".to_string()
    };

    let (kd, wins, hours, meta) = match &state.profile {
        Some(profile) => (
            format!("{:.2}", profile.lifetime.kd),
            format!("{}", profile.lifetime.wins),
            format!("{:.0} h", profile.hours()),
            "API",
        ),
        None => ("—".into(), "—".into(), "—".into(), "HORS-LIGNE"),
    };

    ui::panel(
        column![
            ui::panel_header("JOUEUR", meta, p, scale),
            Space::new().height(Length::Fixed(8.0)),
            text(name)
                .size(16.0 * scale)
                .font(theme::MONO_BOLD)
                .line_height(theme::LINE)
                .color(p.fg()),
            ui::hint(
                if shared.settings.epic_name.trim().is_empty() {
                    format!(
                        "region {} · pseudo a renseigner dans PARAMETRES",
                        shared.settings.region
                    )
                } else {
                    format!("region {} · pseudo Epic", shared.settings.region)
                },
                p,
                scale,
            ),
            Space::new().height(Length::Fixed(14.0)),
            row![
                metric("K/D", kd, p, scale),
                metric("VICTOIRES", wins, p, scale),
                metric("TEMPS", hours, p, scale),
            ]
            .spacing(18),
        ],
        p,
    )
}

fn metric<'a>(label: &'a str, value: String, p: Palette, scale: f32) -> Element<'a, Message> {
    column![
        text(value)
            .size(19.0 * scale)
            .font(theme::MONO_BOLD)
            .line_height(theme::LINE)
            .color(p.fg()),
        ui::hint(label, p, scale),
    ]
    .spacing(0)
    .into()
}

fn session_panel<'a>(p: Palette, scale: f32) -> Element<'a, Message> {
    ui::panel(
        column![
            ui::panel_header("SESSION", "WARM-UP", p, scale),
            Space::new().height(Length::Fixed(8.0)),
            ui::hint("Chronomètre, sensibilité, journal.", p, scale),
            Space::new().height(Length::Fixed(12.0)),
            ui::subtle("OUVRIR L'ENTRAINEMENT", p, Message::Nav(Page::Training)),
            Space::new().height(Length::Fixed(8.0)),
            ui::subtle("CONFIG FPS", p, Message::Nav(Page::Optimizer)),
        ],
        p,
    )
}

fn shop_panel<'a>(state: &'a State, p: Palette, scale: f32) -> Element<'a, Message> {
    let mut grid = column![].spacing(10);

    match &state.shop {
        None => {
            grid = grid.push(ui::hint(
                if state.busy {
                    "chargement de la boutique…"
                } else {
                    "boutique indisponible pour le moment"
                },
                p,
                scale,
            ));
        }
        Some(shop) if shop.items.is_empty() => {
            grid = grid.push(ui::hint("aucun article renvoyé par l'API", p, scale));
        }
        Some(shop) => {
            // Toute la boutique du jour : le panneau grandit, la page defile.
            let items: Vec<(usize, &api::ShopItem)> = shop.items.iter().enumerate().collect();
            for chunk in items.chunks(4) {
                let mut line = row![].spacing(10);
                for (index, item) in chunk {
                    line = line.push(tile(item, state.icons.get(*index), p, scale));
                }
                grid = grid.push(line);
            }
        }
    }

    ui::panel(
        column![
            ui::panel_header(
                "BOUTIQUE DU JOUR",
                state
                    .shop
                    .as_ref()
                    .map(|shop| format!("{} · {} articles", shop.date, shop.items.len()))
                    .unwrap_or_else(|| "fortnite-api".to_string()),
                p,
                scale,
            ),
            Space::new().height(Length::Fixed(10.0)),
            grid,
        ],
        p,
    )
}

fn tile<'a>(
    item: &'a api::ShopItem,
    handle: Option<&Option<image::Handle>>,
    p: Palette,
    scale: f32,
) -> Element<'a, Message> {
    let preview: Element<'a, Message> = match handle.and_then(|h| h.as_ref()) {
        Some(handle) => container(
            image(handle.clone())
                .width(Length::Fill)
                .height(Length::Fixed(96.0))
                .content_fit(ContentFit::Contain),
        )
        .width(Length::Fill)
        .height(Length::Fixed(96.0))
        .center_x(Length::Fill)
        .center_y(Length::Fixed(96.0))
        .into(),
        None => container(ui::hint("…", p, scale))
            .width(Length::Fill)
            .height(Length::Fixed(96.0))
            .center_x(Length::Fill)
            .center_y(Length::Fixed(96.0))
            .style(theme::elevated(p))
            .into(),
    };

    container(
        column![
            preview,
            Space::new().height(Length::Fixed(6.0)),
            text(item.name.as_str())
                .size(10.0)
                .font(theme::MONO_MEDIUM)
                .line_height(theme::LINE)
                .color(p.fg())
                .width(Length::Fill),
            row![
                text(if item.regular > item.price {
                    format!("{} V · -{}", item.price, item.regular - item.price)
                } else {
                    format!("{} V", item.price)
                })
                .size(10.5)
                .font(theme::MONO_BOLD)
                .line_height(theme::LINE)
                .color(p.accent()),
                Space::new().width(Length::Fill),
                ui::tag(
                    format!("{} · {}", item.kind, item.rarity),
                    p,
                    false,
                ),
            ]
            .align_y(Alignment::Center),
        ]
        .spacing(4),
    )
    .padding(10)
    .width(Length::FillPortion(1))
    .style(theme::frame(p))
    .into()
}

fn news_panel<'a>(state: &'a State, p: Palette, scale: f32) -> Element<'a, Message> {
    let mut list = column![].spacing(10);
    if state.news.is_empty() {
        list = list.push(ui::hint(
            if state.busy {
                "chargement des notes de patch…"
            } else {
                "aucune note de patch renvoyée par l'API"
            },
            p,
            scale,
        ));
    }
    for item in state.news.iter().take(5) {
        list = list.push(
            column![
                row![
                    ui::tag(item.tag.as_str(), p, false),
                    text(item.title.as_str())
                        .size(10.5)
                        .font(theme::MONO_BOLD)
                        .line_height(theme::LINE)
                        .color(p.fg()),
                ]
                .spacing(8)
                .align_y(Alignment::Center),
                ui::hint(item.body.replace(['\n', '\r'], " "), p, scale * 0.95),
            ]
            .spacing(3),
        );
    }

    ui::panel(
        column![
            ui::panel_header("CHANGELOG", "OFFICIEL", p, scale),
            Space::new().height(Length::Fixed(10.0)),
            scrollable(list).height(Length::Fill),
        ],
        p,
    )
}

//! Accueil / Hub central : statut serveurs, profil, boutique, notes de patch.
//!
//! Les appels réseau sont enchaînés un par un (statut → composants → boutique
//! → actus → icônes) pour ne jamais saturer la bande passante ni les 2 cœurs.

use iced::widget::{button, column, container, image, row, scrollable, text, Space};
use iced::{ContentFit, Element, Length, Task};

use crate::app::{Page, Shared};
use crate::core::api::{self, Outcome};
use crate::theme::{self, Palette};
use crate::ui;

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
}

#[derive(Debug, Clone)]
pub enum Message {
    Refresh,
    Status(Outcome<api::ServerStatus>),
    Components(Outcome<Vec<api::Component>>),
    Shop(Outcome<api::Shop>),
    Profile(Outcome<api::PlayerProfile>),
    News(Outcome<Vec<api::NewsItem>>),
    Icon {
        index: usize,
        bytes: Result<Vec<u8>, String>,
    },
    Nav(Page),
}

pub fn update(state: &mut State, message: Message, shared: &Shared) -> Task<Message> {
    match message {
        Message::Refresh => {
            state.busy = true;
            state.error = None;
            shared.note(crate::core::log::Level::Net, "synchronisation du hub");
            let api = shared.api.clone();
            Task::perform(api.status(), Message::Status)
        }
        Message::Status(outcome) => {
            state.latency = outcome.ms;
            match outcome.result {
                Ok(status) => {
                    state.status = Some(status);
                    shared.note(
                        crate::core::log::Level::Net,
                        format!("statut Epic: {} ({} ms)", state.status.as_ref().map(|s| s.summary.as_str()).unwrap_or("?"), outcome.ms),
                    );
                    let api = shared.api.clone();
                    Task::perform(api.components(), Message::Components)
                }
                Err(err) => {
                    state.error = Some(err.clone());
                    shared.note(
                        crate::core::log::Level::Error,
                        format!("statut Epic indisponible: {err}"),
                    );
                    state.busy = false;
                    Task::none()
                }
            }
        }
        Message::Components(outcome) => {
            if let Ok(components) = outcome.result {
                state.components = components;
            }
            let api = shared.api.clone();
            Task::perform(api.shop(), Message::Shop)
        }
        Message::Shop(outcome) => {
            match outcome.result {
                Ok(shop) => {
                    shared.note(
                        crate::core::log::Level::Net,
                        format!("boutique: {} articles ({} ms)", shop.items.len(), outcome.ms),
                    );
                    state.icons = vec![None; shop.items.len()];
                    state.shop = Some(shop);
                    let profile_task = fetch_profile(shared);
                    let icon_task = load_icon(state, shared, 0);
                    return Task::batch([
                        profile_task.map(Message::Profile),
                        icon_task,
                    ]);
                }
                Err(err) => {
                    shared.note(
                        crate::core::log::Level::Warn,
                        format!("boutique indisponible: {err}"),
                    );
                    state.error = Some(err);
                    state.shop = Some(api::Shop::demo());
                    state.icons = vec![None; state.shop.as_ref().map(|s| s.items.len()).unwrap_or(0)];
                    let profile_task = fetch_profile(shared);
                    return profile_task.map(Message::Profile);
                }
            }
        }
        Message::Profile(outcome) => {
            match outcome {
                Outcome { result: Ok(profile), ms } => {
                    shared.note(
                        crate::core::log::Level::Net,
                        format!("profil {} chargé ({} ms)", profile.name, ms),
                    );
                    state.profile = Some(profile);
                }
                Outcome { result: Err(err), ms } => {
                    shared.note(
                        crate::core::log::Level::Warn,
                        format!("profil indisponible après {} ms: {err}", ms),
                    );
                }
            }
            let api = shared.api.clone();
            Task::perform(api.news(), Message::News)
        }
        Message::News(outcome) => {
            match outcome.result {
                Ok(news) => state.news = news,
                Err(err) => {
                    shared.note(
                        crate::core::log::Level::Warn,
                        format!("actus indisponibles: {err}"),
                    );
                }
            }
            state.busy = false;
            state.updated_at = Some(crate::core::hms(crate::core::unix_now()));
            Task::none()
        }
        Message::Icon { index, bytes } => {
            match bytes {
                Ok(png) => {
                    if let Some(slot) = state.icons.get_mut(index) {
                        *slot = Some(image::Handle::from_bytes(png));
                    }
                }
                Err(err) => {
                    shared.note(
                        crate::core::log::Level::Warn,
                        format!("icône {index}: {err}"),
                    );
                }
            }
            load_icon(state, shared, index + 1)
        }
        Message::Nav(page) => {
            // La navigation est interceptée par `App::update`.
            let _ = page;
            Task::none()
        }
    }
}

fn fetch_profile(shared: &Shared) -> Task<Outcome<api::PlayerProfile>> {
    let name = shared.settings.epic_name.trim().to_string();
    let api = shared.api.clone();
    if name.is_empty() {
        return Task::none();
    }
    Task::perform(api.profile(name), |outcome| outcome)
}

/// Charge les icônes une par une, plafonné à 12 visuels.
fn load_icon(state: &State, shared: &Shared, index: usize) -> Task<Message> {
    const MAX_ICONS: usize = 12;
    let Some(shop) = &state.shop else {
        return Task::none();
    };
    if shop.demo || index >= shop.items.len().min(MAX_ICONS) {
        return Task::none();
    }
    let Some(url) = shop.items[index].icon_url.clone() else {
        return load_icon_next(state, shared, index);
    };
    let api = shared.api.clone();
    Task::perform(api.grayscale_icon(url), move |bytes| Message::Icon {
        index,
        bytes,
    })
}

fn load_icon_next(state: &State, shared: &Shared, index: usize) -> Task<Message> {
    // Pas d'icône pour cet article : on passe au suivant sans requête.
    let Some(shop) = &state.shop else {
        return Task::none();
    };
    if index + 1 >= shop.items.len().min(12) {
        return Task::none();
    }
    load_icon(state, shared, index + 1)
}

// ---------------------------------------------------------------------------
// Vue
// ---------------------------------------------------------------------------

pub fn view<'a>(state: &'a State, shared: &'a Shared, p: Palette) -> Element<'a, Message> {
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
        ui::dim(
            match (&state.updated_at, state.latency) {
                (Some(at), ms) => format!("sync {at} · {ms} ms"),
                (None, _) if state.busy => "SYNCHRONISATION...".to_string(),
                _ => "aucune synchronisation".to_string(),
            },
            p,
            scale,
        ),
        Space::new().width(Length::Fixed(8.0)),
        button(text("RAFRAICHIR").size(10.0).font(theme::MONO_BOLD).color(p.fg()))
            .padding([5, 10])
            .style(theme::ghost(p))
            .on_press(Message::Refresh),
    ]
    .align_y(iced::Alignment::Center);

    let mut body = column![header, Space::new().height(Length::Fixed(12.0))].spacing(0);

    if let Some(err) = &state.error {
        body = body.push(
            container(
                row![
                    ui::tag("ERREUR", p, false),
                    text(err).size(10.0).font(theme::MONO).color(p.muted()),
                ]
                .spacing(8)
                .align_y(iced::Alignment::Center),
            )
            .padding(8)
            .width(Length::Fill)
            .style(theme::frame(p)),
        );
        body = body.push(Space::new().height(Length::Fixed(10.0)));
    }

    body = body.push(row![
        container(status_panel(state, p, scale))
            .width(Length::FillPortion(5))
            .height(Length::Fill),
        Space::new().width(Length::Fixed(10.0)),
        container(profile_panel(state, shared, p, scale))
            .width(Length::FillPortion(4))
            .height(Length::Fill),
        Space::new().width(Length::Fixed(10.0)),
        container(warmup_panel(p, scale))
            .width(Length::FillPortion(3))
            .height(Length::Fill),
    ]
    .height(Length::Fixed(190.0)));

    body = body.push(Space::new().height(Length::Fixed(10.0)));
    body = body.push(row![
        container(shop_panel(state, p, scale))
            .width(Length::FillPortion(7))
            .height(Length::Fill),
        Space::new().width(Length::Fixed(10.0)),
        container(news_panel(state, p, scale))
            .width(Length::FillPortion(5))
            .height(Length::Fill),
    ]
    .height(Length::Fixed(280.0)));

    scrollable(body.width(Length::Fill)).height(Length::Fill).into()
}

fn status_panel<'a>(state: &'a State, p: Palette, scale: f32) -> Element<'a, Message> {
    let mut list = column![].spacing(5);
    if state.components.is_empty() {
        list = list.push(ui::dim("aucun composant Epic publié", p, scale));
    }
    for component in state.components.iter().take(6) {
        let ok = component.status == "operational";
        list = list.push(
            row![
                text(if ok { "■" } else { "□" })
                    .size(10.0)
                    .font(theme::MONO_BOLD)
                    .color(if ok { p.fg() } else { p.muted() }),
                text(component.name.as_str())
                    .size(10.0)
                    .font(theme::MONO)
                    .color(p.fg()),
                Space::new().width(Length::Fill),
                ui::tag(component.status.as_str(), p, ok),
            ]
            .spacing(7)
            .align_y(iced::Alignment::Center),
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
            Space::new().height(Length::Fixed(8.0)),
            list,
            Space::new().height(Length::Fixed(10.0)),
            row![
                ui::dim("ENDPOINT", p, scale),
                Space::new().width(Length::Fill),
                text(format!("{} ms", state.latency))
                    .size(11.0)
                    .font(theme::MONO_BOLD)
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

    let (kd, wins, hours, demo) = match &state.profile {
        Some(profile) => (
            format!("{:.2}", profile.lifetime.kd),
            format!("{}", profile.lifetime.wins),
            format!("{:.0} h", profile.hours()),
            profile.demo,
        ),
        None => ("--".into(), "--".into(), "--".into(), false),
    };

    ui::panel(
        column![
            ui::panel_header("JOUEUR", if demo { "DEMO" } else { "API" }, p, scale),
            Space::new().height(Length::Fixed(6.0)),
            text(name)
                .size(16.0 * scale)
                .font(theme::MONO_BOLD)
                .color(p.fg()),
            ui::dim(
                format!("region {} · pseudo Epic", shared.settings.region),
                p,
                scale,
            ),
            Space::new().height(Length::Fixed(12.0)),
            row![
                metric("K/D", kd, p, scale),
                metric("VICTOIRES", wins, p, scale),
                metric("TEMPS", hours, p, scale),
            ]
            .spacing(14),
        ],
        p,
    )
}

fn metric<'a>(label: &'a str, value: String, p: Palette, scale: f32) -> Element<'a, Message> {
    column![
        text(value)
            .size(17.0 * scale)
            .font(theme::MONO_BOLD)
            .color(p.fg()),
        ui::dim(label, p, scale),
    ]
    .into()
}

fn warmup_panel<'a>(p: Palette, scale: f32) -> Element<'a, Message> {
    ui::panel(
        column![
            ui::panel_header("SESSION", "WARM-UP", p, scale),
            Space::new().height(Length::Fixed(6.0)),
            ui::dim("Chronomètre, sensibilité, journal.", p, scale),
            Space::new().height(Length::Fixed(10.0)),
            button(
                text("> OUVRIR L'ENTRAINEMENT")
                    .size(10.0)
                    .font(theme::MONO_BOLD)
                    .color(p.fg()),
            )
            .padding([6, 8])
            .width(Length::Fill)
            .style(theme::ghost(p))
            .on_press(Message::Nav(Page::Training)),
            Space::new().height(Length::Fixed(6.0)),
            button(
                text("> CONFIG FPS")
                    .size(10.0)
                    .font(theme::MONO)
                    .color(p.fg()),
            )
            .padding([6, 8])
            .width(Length::Fill)
            .style(theme::ghost(p))
            .on_press(Message::Nav(Page::Optimizer)),
        ],
        p,
    )
}

fn shop_panel<'a>(state: &'a State, p: Palette, scale: f32) -> Element<'a, Message> {
    let demo = state.shop.as_ref().map(|s| s.demo).unwrap_or(false);
    let mut grid = column![].spacing(8);

    match &state.shop {
        None => {
            grid = grid.push(ui::dim("boutique non synchronisée", p, scale));
        }
        Some(shop) if shop.items.is_empty() => {
            grid = grid.push(ui::dim("aucun article renvoyé par l'API", p, scale));
        }
        Some(shop) => {
            let items: Vec<&api::ShopItem> = shop.items.iter().take(9).collect();
            for chunk in items.chunks(3) {
                let mut line = row![].spacing(8);
                for item in chunk {
                    let index = shop
                        .items
                        .iter()
                        .position(|candidate| std::ptr::eq(candidate, *item))
                        .unwrap_or(0);
                    line = line.push(tile(item, state.icons.get(index), p, scale));
                }
                grid = grid.push(line);
            }
        }
    }

    ui::panel(
        column![
            ui::panel_header(
                "BOUTIQUE DU JOUR",
                if demo {
                    "DEMO / HORS-LIGNE"
                } else {
                    state
                        .shop
                        .as_ref()
                        .map(|shop| shop.date.as_str())
                        .unwrap_or("FORTNITE-API")
                },
                p,
                scale,
            ),
            Space::new().height(Length::Fixed(8.0)),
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
        Some(handle) => image(handle.clone())
            .width(Length::Fill)
            .height(Length::Fixed(74.0))
            .content_fit(ContentFit::Contain)
            .into(),
        None => container(ui::dim("[  ]", p, scale))
            .width(Length::Fill)
            .height(Length::Fixed(74.0))
            .center_x(Length::Fill)
            .center_y(Length::Fixed(74.0))
            .style(theme::bare(p))
            .into(),
    };

    container(
        column![
            preview,
            text(item.name.as_str())
                .size(9.5)
                .font(theme::MONO)
                .color(p.fg())
                .width(Length::Fill),
            ui::dim(item.rarity.as_str(), p, 9.0),
            row![
                text(if item.regular > item.price {
                    format!("{} V (-{})", item.price, item.regular - item.price)
                } else {
                    format!("{} V", item.price)
                })
                .size(9.5)
                .font(theme::MONO_BOLD)
                .color(p.fg()),
                Space::new().width(Length::Fill),
                ui::tag(item.kind.as_str(), p, false),
            ]
            .align_y(iced::Alignment::Center),
        ]
        .spacing(5),
    )
    .padding(6)
    .width(Length::FillPortion(1))
    .style(theme::frame(p))
    .into()
}

fn news_panel<'a>(state: &'a State, p: Palette, scale: f32) -> Element<'a, Message> {
    let mut list = column![].spacing(6);
    if state.news.is_empty() {
        list = list.push(ui::dim(
            "Notes de patch non disponibles (clé API requise).",
            p,
            scale,
        ));
        list = list.push(ui::dim(
            "Renseigner la clé dans PARAMETRES > COMPTE.",
            p,
            scale,
        ));
    }
    for item in state.news.iter().take(5) {
        list = list.push(
            column![
                row![
                    text("■").size(7.0).font(theme::MONO).color(p.fg()),
                    text(item.title.as_str())
                        .size(10.0)
                        .font(theme::MONO_BOLD)
                        .color(p.fg()),
                    ui::tag(item.tag.as_str(), p, false),
                ]
                .spacing(6)
                .align_y(iced::Alignment::Center),
                ui::dim(item.body.replace(['\n', '\r'], " "), p, scale * 0.95),
            ]
            .spacing(2),
        );
    }

    ui::panel(
        column![
            ui::panel_header("CHANGELOG", "OFFICIEL", p, scale),
            Space::new().height(Length::Fixed(8.0)),
            scrollable(list).height(Length::Fill),
        ],
        p,
    )
}

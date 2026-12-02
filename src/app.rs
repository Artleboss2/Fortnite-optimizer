//! Machine à états principale : State, Message, update, view, subscription.
//!
//! Le rendu n'est déclenché que par un message (souris, clavier, réseau).
//! Seules deux souscriptions temporaires existent : le chronomètre de warm-up
//! quand il tourne, et l'échantillonnage mémoire quand la page Console est
//! affichée. Au repos : 0 % CPU.

use std::sync::Arc;

use iced::widget::{button, column, container, row, text, Space};
use iced::{window, Element, Length, Subscription, Task};

use crate::core::{
    api::ApiClient,
    config_manager::AppSettings,
    log::{Level, Log},
    store::Store,
    updater,
};
use crate::theme::{self, Palette};
use crate::ui::{dashboard, header, map, optimizer, settings, tracker, training, utilities};

// ---------------------------------------------------------------------------
// Navigation
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Page {
    Dashboard,
    Tracker,
    Training,
    Optimizer,
    Utilities,
    Settings,
}

impl Page {
    pub const ALL: [Page; 6] = [
        Page::Dashboard,
        Page::Tracker,
        Page::Training,
        Page::Optimizer,
        Page::Utilities,
        Page::Settings,
    ];

    pub fn short(self) -> &'static str {
        match self {
            Page::Dashboard => "HUB",
            Page::Tracker => "TRACKER",
            Page::Training => "TRAIN",
            Page::Optimizer => "CONFIG",
            Page::Utilities => "CARTE",
            Page::Settings => "PARAM",
        }
    }

    /// Glyphes FontAwesome 6 Free Solid.
    pub fn icon(self) -> &'static str {
        match self {
            Page::Dashboard => "\u{f015}",   // fa-house
            Page::Tracker => "\u{f201}",     // fa-chart-line
            Page::Training => "\u{f44b}",    // fa-dumbbell
            Page::Optimizer => "\u{f2db}",   // fa-microchip
            Page::Utilities => "\u{f279}",   // fa-map
            Page::Settings => "\u{f1de}",    // fa-sliders
        }
    }
}

// ---------------------------------------------------------------------------
// Contexte partagé
// ---------------------------------------------------------------------------

#[derive(Clone)]
pub struct Shared {
    pub api: ApiClient,
    pub log: Log,
    pub store: Arc<Store>,
    pub settings: AppSettings,
}

impl Shared {
    pub fn scale(&self) -> f32 {
        self.settings.scale()
    }

    pub fn note(&self, level: Level, text: impl Into<String>) {
        self.log.push(level, text);
    }
}

pub struct Banner {
    pub text: String,
    pub tone: Level,
}

// ---------------------------------------------------------------------------
// State
// ---------------------------------------------------------------------------

pub struct App {
    pub page: Page,
    pub palette: Palette,
    pub shared: Shared,
    pub window: Option<window::Id>,
    pub banner: Option<Banner>,
    pub map: map::State,
    pub dashboard: dashboard::State,
    pub tracker: tracker::State,
    pub training: training::State,
    pub optimizer: optimizer::State,
    pub utilities: utilities::State,
    pub settings: settings::State,
}

#[derive(Debug, Clone)]
pub enum Message {
    Header(header::Message),
    WindowReady(Option<window::Id>),
    WindowEvent(window::Id, window::Event),
    Map(map::Message),
    Dashboard(dashboard::Message),
    Tracker(tracker::Message),
    Training(training::Message),
    Optimizer(optimizer::Message),
    Utilities(utilities::Message),
    Settings(settings::Message),
    UpdateChecked(Result<Option<updater::Release>, String>),
    UpdateInstall,
    UpdateInstalled(Result<String, String>),
    DismissBanner,
}

impl App {
    fn new() -> Self {
        let settings = AppSettings::load();
        let log = Log::new();

        let store_path = crate::core::config_manager::data_dir().join("fort_core.db");
        let store = match Store::open(&store_path) {
            Ok(store) => store,
            Err(err) => {
                log.push(
                    Level::Warn,
                    format!("cache SQLite indisponible ({err}), bascule en mémoire"),
                );
                Store::memory().expect("cache mémoire")
            }
        };

        log.push(Level::System, "FORT_CORE initialisé");
        log.push(Level::System, format!("cache: {}", store_path.display()));

        let store = Arc::new(store);
        let api = ApiClient::new();
        log.push(
            Level::System,
            if api.has_key() {
                "clé API chargée depuis le dépôt".to_string()
            } else {
                "aucune clé API : statistiques de joueur indisponibles".to_string()
            },
        );

        let shared = Shared {
            api,
            log,
            store: store.clone(),
            settings: settings.clone(),
        };

        Self {
            page: Page::Dashboard,
            palette: Palette::new(settings.inverted),
            shared,
            window: None,
            banner: None,
            map: map::State::default(),
            dashboard: dashboard::State::default(),
            tracker: tracker::State::default(),
            training: training::State::new(&settings, &store),
            optimizer: optimizer::State::default(),
            utilities: utilities::State::new(&store),
            settings: settings::State::new(settings),
        }
    }

    pub fn boot() -> (Self, Task<Message>) {
        let app = Self::new();
        let mut tasks = vec![
            window::latest().map(Message::WindowReady),
            Task::done(Message::Dashboard(dashboard::Message::Refresh)),
            // La carte est chargée au démarrage : elle reste affichée ensuite.
            Task::done(Message::Map(map::Message::Refresh)),
        ];

        if app.shared.settings.auto_check_updates {
            tasks.push(Task::perform(
                updater::check(env!("CARGO_PKG_VERSION")),
                Message::UpdateChecked,
            ));
        }

        (app, Task::batch(tasks))
    }

    pub fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::Header(action) => match action {
                header::Message::Nav(page) => {
                    self.page = page;
                    Task::none()
                }
                header::Message::Minimize => self.window_action(header::Message::Minimize),
                header::Message::Maximize => self.window_action(header::Message::Maximize),
                header::Message::Close => self.window_action(header::Message::Close),
                header::Message::Drag => self.window_action(header::Message::Drag),
            },
            Message::WindowReady(id) => {
                if self.window.is_none() {
                    self.window = id;
                }
                Task::none()
            }
            Message::WindowEvent(id, event) => {
                if let window::Event::CloseRequested = event {
                    return window::close(id);
                }
                Task::none()
            }
            Message::Map(msg) => map::update(&mut self.map, msg, &self.shared).map(Message::Map),
            Message::Dashboard(msg) => match msg {
                dashboard::Message::Nav(page) => {
                    self.page = page;
                    Task::none()
                }
                dashboard::Message::Map(inner) => {
                    map::update(&mut self.map, inner, &self.shared).map(Message::Map)
                }
                other => {
                    dashboard::update(&mut self.dashboard, other, &self.shared)
                        .map(Message::Dashboard)
                }
            },
            Message::Tracker(msg) => match tracker::action(&msg) {
                Some(tracker::Action::Navigate(page)) => {
                    self.page = page;
                    Task::none()
                }
                None => {
                    tracker::update(&mut self.tracker, msg, &self.shared).map(Message::Tracker)
                }
            },
            Message::Training(msg) => {
                training::update(&mut self.training, msg, &self.shared).map(Message::Training)
            }
            Message::Optimizer(msg) => {
                optimizer::update(&mut self.optimizer, msg, &self.shared).map(Message::Optimizer)
            }
            Message::Utilities(msg) => match msg {
                utilities::Message::Map(inner) => {
                    map::update(&mut self.map, inner, &self.shared).map(Message::Map)
                }
                other => {
                    utilities::update(&mut self.utilities, other, &self.shared)
                        .map(Message::Utilities)
                }
            },
            Message::Settings(msg) => match settings::action(&msg) {
                Some(settings::Action::Save) => self.persist_settings(),
                Some(settings::Action::ToggleTheme) => {
                    self.settings.draft.inverted = !self.settings.draft.inverted;
                    self.persist_settings()
                }
                Some(settings::Action::DetectIni) => {
                    self.settings.detect();
                    Task::none()
                }
                Some(settings::Action::OpenTools(link)) => {
                    open_external(link);
                    Task::none()
                }
                Some(settings::Action::CheckUpdate) => {
                    self.settings.update_message = Some("vérification des releases GitHub…".into());
                    Task::perform(
                        updater::check(env!("CARGO_PKG_VERSION")),
                        Message::UpdateChecked,
                    )
                }
                Some(settings::Action::InstallUpdate) => {
                    let Some(release) = self.settings.release.clone() else {
                        self.settings.update_message = Some("aucune mise à jour à installer".into());
                        return Task::none();
                    };
                    self.settings.installing = true;
                    self.settings.update_message =
                        Some(format!("téléchargement de {}…", release.asset_name()));
                    Task::perform(
                        async move { updater::install(&release).await },
                        Message::UpdateInstalled,
                    )
                }
                None => {
                    self.settings.update(msg);
                    Task::none()
                }
            },
            Message::UpdateChecked(result) => {
                self.apply_update_check(result);
                Task::none()
            }
            Message::UpdateInstall => {
                self.settings.update_message = Some(
                    "ouvre PARAMETRES > MISES A JOUR pour lancer l'installation".into(),
                );
                self.page = Page::Settings;
                Task::none()
            }
            Message::UpdateInstalled(result) => {
                self.settings.installing = false;
                match result {
                    Ok(message) => {
                        self.shared.note(Level::System, message.clone());
                        self.settings.update_message = Some(message);
                        // Le nouveau binaire (ou l'installeur) prend le relais.
                        std::process::exit(0);
                    }
                    Err(err) => {
                        self.shared
                            .note(Level::Error, format!("mise à jour échouée: {err}"));
                        self.banner = Some(Banner {
                            text: format!("MISE A JOUR ECHOUEE: {err}"),
                            tone: Level::Error,
                        });
                        self.settings.update_message = Some(format!("échec: {err}"));
                        Task::none()
                    }
                }
            }
            Message::DismissBanner => {
                self.banner = None;
                Task::none()
            }
        }
    }

    fn window_action(&self, action: header::Message) -> Task<Message> {
        let Some(id) = self.window else {
            return Task::none();
        };
        match action {
            header::Message::Minimize => window::minimize(id, true),
            header::Message::Maximize => window::toggle_maximize(id),
            header::Message::Close => window::close(id),
            header::Message::Drag => window::drag(id),
            header::Message::Nav(_) => Task::none(),
        }
    }

    fn persist_settings(&mut self) -> Task<Message> {
        let mut draft = self.settings.draft.clone();
        draft.font_scale = draft.font_scale.clamp(80, 160);
        draft.epic_name = draft.epic_name.trim().to_string();
        draft.ini_path = draft.ini_path.trim().to_string();

        match draft.save() {
            Ok(()) => {
                self.settings.draft = draft.clone();
                self.shared.settings = draft.clone();
                self.palette = Palette::new(draft.inverted);
                self.settings.status =
                    Some((true, "configuration enregistrée sur disque".to_string()));
                self.shared
                    .note(Level::System, "configuration enregistrée (config.toml)");
                // La connexion réseau et le pseudo ont peut-être changé :
                // on relance une synchronisation avec les nouveaux réglages.
                Task::batch([
                    Task::done(Message::Dashboard(dashboard::Message::Refresh)),
                    Task::done(Message::Map(map::Message::Refresh)),
                ])
            }
            Err(err) => {
                let message = format!("échec d'écriture: {err}");
                self.settings.status = Some((false, message.clone()));
                self.shared.note(Level::Error, message);
                Task::none()
            }
        }
    }

    fn apply_update_check(&mut self, result: Result<Option<updater::Release>, String>) {
        match result {
            Ok(Some(release)) => {
                self.shared.note(
                    Level::Net,
                    format!("mise à jour disponible: {}", release.summary()),
                );
                self.banner = Some(Banner {
                    text: format!("MISE A JOUR {} DISPONIBLE", release.tag),
                    tone: Level::Net,
                });
                self.settings.update_message = Some(format!(
                    "disponible : {} ({})",
                    release.tag,
                    release.asset_mb()
                ));
                self.settings.set_release(Some(release));
            }
            Ok(None) => {
                self.shared.note(Level::Net, "aucune mise à jour disponible");
                self.settings.set_release(None);
                self.settings.update_message = Some(format!(
                    "à jour — version {} est la dernière publiée",
                    env!("CARGO_PKG_VERSION")
                ));
            }
            Err(err) => {
                self.shared
                    .note(Level::Warn, format!("vérification MAJ impossible: {err}"));
                self.settings.set_release(None);
                self.settings.update_message = Some(format!("vérification impossible : {err}"));
            }
        }
    }

    pub fn theme(&self) -> iced::Theme {
        self.palette.iced_theme()
    }

    pub fn subscription(&self) -> Subscription<Message> {
        let mut subscriptions =
            vec![window::events().map(|(id, event)| Message::WindowEvent(id, event))];

        if self.training.running() {
            subscriptions.push(
                iced::time::every(std::time::Duration::from_secs(1))
                    .map(|_| Message::Training(training::Message::Tick)),
            );
        }

        Subscription::batch(subscriptions)
    }

    pub fn view(&self) -> Element<'_, Message> {
        let p = self.palette;
        let scale = self.shared.scale();

        let content: Element<'_, Message> = match self.page {
            Page::Dashboard => dashboard::view(&self.dashboard, &self.shared, p, &self.map)
                .map(Message::Dashboard),
            Page::Tracker => {
                tracker::view(&self.tracker, &self.shared, p).map(Message::Tracker)
            }
            Page::Training => {
                training::view(&self.training, &self.shared, p).map(Message::Training)
            }
            Page::Optimizer => {
                optimizer::view(&self.optimizer, &self.shared, p).map(Message::Optimizer)
            }
            Page::Utilities => utilities::view(&self.utilities, &self.shared, p, &self.map)
                .map(Message::Utilities),
            Page::Settings => settings::view(&self.settings, &self.shared, p).map(Message::Settings),
        };

        let banner: Element<'_, Message> = match &self.banner {
            Some(banner) => container(
                row![
                    text(&banner.text)
                        .size(10.5)
                        .font(theme::MONO_BOLD)
                        .line_height(theme::LINE)
                        .color(p.fg()),
                    ui_tag(banner.tone, p),
                    Space::new().width(Length::Fill),
                    button(
                        text("INSTALLER")
                            .size(9.5)
                            .font(theme::MONO_BOLD)
                            .line_height(theme::LINE)
                            .color(p.on_accent()),
                    )
                    .padding([4, 12])
                    .style(theme::solid(p))
                    .on_press(Message::UpdateInstall),
                    button(
                        text("\u{f00d}")
                            .size(9.0)
                            .font(theme::ICON)
                            .line_height(theme::LINE)
                            .color(p.muted()),
                    )
                    .padding([4, 9])
                    .style(theme::icon_button(p))
                    .on_press(Message::DismissBanner),
                ]
                .spacing(10)
                .align_y(iced::Alignment::Center),
            )
            .padding([6, 14])
            .width(Length::Fill)
            .style(theme::frame_active(p))
            .into(),
            None => container(text("")).height(Length::Fixed(0.0)).into(),
        };

        let layout = column![
            container(header::view(p, self.page, scale).map(Message::Header))
                .padding([12, 14])
                .width(Length::Fill),
            container(banner)
                .padding([0, 14])
                .height(Length::Shrink),
            container(content)
                .width(Length::Fill)
                .height(Length::Fill)
                .padding([6, 14])
                .style(theme::bare(p)),
        ];

        container(layout)
            .width(Length::Fill)
            .height(Length::Fill)
            .style(theme::window(p))
            .into()
    }
}

fn ui_tag<'a>(tone: Level, p: Palette) -> Element<'a, Message> {
    let (label, color) = match tone {
        Level::Error => ("ERREUR", p.danger()),
        Level::Warn => ("ATTENTION", p.warning()),
        Level::Net => ("RESEAU", p.positive()),
        Level::System => ("SYSTEME", p.muted()),
    };
    crate::ui::badge(label, p, color)
}

/// Ouvre un lien dans le navigateur système (aucun crate supplémentaire).
fn open_external(url: &str) {
    #[cfg(target_os = "windows")]
    {
        let _ = std::process::Command::new("cmd")
            .args(["/C", "start", "", url])
            .spawn();
    }
    #[cfg(target_os = "linux")]
    {
        let _ = std::process::Command::new("xdg-open").arg(url).spawn();
    }
    #[cfg(target_os = "macos")]
    {
        let _ = std::process::Command::new("open").arg(url).spawn();
    }
}

/// Réglages de fenêtre propres à la plateforme.
///
/// Windows : une fenêtre sans décorations garde sinon sa zone non cliente. La
/// surface de dessin est alors décalée de quelques pixels vers le bas et la
/// droite, et il faut viser au-dessus d'un bouton pour le cliquer. Activer
/// `undecorated_shadow` étend la zone cliente à toute la fenêtre (`WM_NCCALCSIZE`)
/// et réaligne enfin le dessin sur les zones de clic ; le seul effet de bord est
/// un liseré de 1 px en haut de la fenêtre.
fn platform_specific() -> window::settings::PlatformSpecific {
    #[cfg(target_os = "windows")]
    {
        window::settings::PlatformSpecific {
            undecorated_shadow: true,
            ..window::settings::PlatformSpecific::default()
        }
    }

    #[cfg(not(target_os = "windows"))]
    {
        window::settings::PlatformSpecific::default()
    }
}

/// Garde-fou du correctif de décalage : le réglage n'existe que sous Windows,
/// ce test n'est donc compilé et exécuté que par la CI Windows (`ci.yml`).
#[cfg(all(test, target_os = "windows"))]
mod windows_tests {
    #[test]
    fn undecorated_shadow_est_actif() {
        assert!(
            super::platform_specific().undecorated_shadow,
            "undecorated_shadow doit rester actif, sinon le dessin est de nouveau \
             decale par rapport aux zones de clic"
        );
    }
}

pub fn run() -> iced::Result {
    let icon = window::icon::from_file_data(include_bytes!("../assets/icons/app_icon.png"), None).ok();

    iced::application(App::boot, App::update, App::view)
        .theme(App::theme)
        .font(include_bytes!("../assets/fonts/poppins-regular.ttf").as_slice())
        .font(include_bytes!("../assets/fonts/poppins-medium.ttf").as_slice())
        .font(include_bytes!("../assets/fonts/poppins-semibold.ttf").as_slice())
        .font(include_bytes!("../assets/fonts/fa-solid-900.ttf").as_slice())
        .default_font(theme::MONO)
        .antialiasing(true)
        .window(window::Settings {
            size: iced::Size::new(1280.0, 800.0),
            min_size: Some(iced::Size::new(1024.0, 680.0)),
            position: window::Position::Centered,
            decorations: false,
            transparent: false,
            resizable: true,
            icon,
            platform_specific: platform_specific(),
            ..window::Settings::default()
        })
        .subscription(App::subscription)
        .run()
}

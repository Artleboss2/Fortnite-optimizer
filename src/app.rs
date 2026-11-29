//! Machine à états principale : State, Message, update, view, subscription.
//!
//! Le rendu n'est déclenché que par un message (souris, clavier, réseau).
//! Seules deux souscriptions temporaires existent : le chronomètre de warm-up
//! quand il tourne, et l'échantillonnage mémoire quand la page Console est
//! affichée. Au repos : 0 % CPU.

use std::sync::Arc;
use std::time::Duration;

use iced::widget::{button, column, container, row, text};
use iced::{window, Element, Length, Subscription, Task};

use crate::core::{
    api::{ApiClient, Outcome},
    config_manager::AppSettings,
    log::{Level, Log},
    store::Store,
    updater,
};
use crate::theme::{self, Palette};
use crate::ui::{console, dashboard, optimizer, settings, sidebar, titlebar, tracker, training, utilities};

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
    Console,
}

impl Page {
    pub const ALL: [Page; 7] = [
        Page::Dashboard,
        Page::Tracker,
        Page::Training,
        Page::Optimizer,
        Page::Utilities,
        Page::Settings,
        Page::Console,
    ];

    pub fn title(self) -> &'static str {
        match self {
            Page::Dashboard => "ACCUEIL / HUB CENTRAL",
            Page::Tracker => "FORTNITE TRACKER HUB",
            Page::Training => "CENTRE D'ENTRAINEMENT",
            Page::Optimizer => "SYSTEME & CONFIG",
            Page::Utilities => "BOITE A OUTILS & CARTE",
            Page::Settings => "PARAMETRES",
            Page::Console => "LOGS & CONSOLE SYSTEME",
        }
    }

    pub fn short(self) -> &'static str {
        match self {
            Page::Dashboard => "HUB",
            Page::Tracker => "TRACK",
            Page::Training => "TRAIN",
            Page::Optimizer => "CONFIG",
            Page::Utilities => "TOOLS",
            Page::Settings => "SET",
            Page::Console => "LOG",
        }
    }

    /// Glyphes FontAwesome 6 Free Solid.
    pub fn icon(self) -> &'static str {
        match self {
            Page::Dashboard => "\u{f120}",   // fa-terminal
            Page::Tracker => "\u{f201}",     // fa-chart-line
            Page::Training => "\u{f44b}",    // fa-dumbbell
            Page::Optimizer => "\u{f2db}",   // fa-microchip
            Page::Utilities => "\u{f14e}",   // fa-compass
            Page::Settings => "\u{f1de}",    // fa-sliders
            Page::Console => "\u{f121}",     // fa-code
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
    pub dashboard: dashboard::State,
    pub tracker: tracker::State,
    pub training: training::State,
    pub optimizer: optimizer::State,
    pub utilities: utilities::State,
    pub settings: settings::State,
    pub console: console::State,
}

#[derive(Debug, Clone)]
pub enum Message {
    Navigate(Page),
    Titlebar(titlebar::Message),
    WindowReady(Option<window::Id>),
    WindowEvent(window::Id, window::Event),
    Dashboard(dashboard::Message),
    Tracker(tracker::Message),
    Training(training::Message),
    Optimizer(optimizer::Message),
    Utilities(utilities::Message),
    Settings(settings::Message),
    Console(console::Message),
    UpdateChecked(Result<Option<updater::Release>, String>),
    OpenUrl(String),
    DismissBanner,
    SampleSystem,
    Tick,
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
        log.push(
            Level::System,
            format!("cache: {}", store_path.display()),
        );

        let shared = Shared {
            api: ApiClient::new(&settings),
            log,
            store: Arc::new(store),
            settings: settings.clone(),
        };

        Self {
            page: Page::Dashboard,
            palette: Palette::new(settings.inverted),
            shared,
            window: None,
            banner: None,
            dashboard: dashboard::State::default(),
            tracker: tracker::State::default(),
            training: training::State::new(&settings),
            optimizer: optimizer::State::default(),
            utilities: utilities::State::default(),
            settings: settings::State::new(settings),
            console: console::State::default(),
        }
    }

    pub fn boot() -> (Self, Task<Message>) {
        let app = Self::new();
        let mut tasks = vec![
            window::latest().map(Message::WindowReady),
            Task::done(Message::Dashboard(dashboard::Message::Refresh)),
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
            Message::Navigate(page) => {
                self.page = page;
                Task::none()
            }
            Message::Titlebar(action) => self.window_action(action),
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
            Message::Dashboard(msg) => {
                let task = self.dashboard.update(msg, &self.shared);
                task.map(Message::Dashboard)
            }
            Message::Tracker(msg) => {
                match tracker::action(&msg) {
                    Some(tracker::Action::Navigate(page)) => {
                        self.page = page;
                        Task::none()
                    }
                    None => self.tracker.update(msg, &self.shared).map(Message::Tracker),
                }
            }
            Message::Training(msg) => self.training.update(msg, &self.shared).map(Message::Training),
            Message::Optimizer(msg) => {
                self.optimizer.update(msg, &self.shared).map(Message::Optimizer)
            }
            Message::Utilities(msg) => self
                .utilities
                .update(msg, &self.shared)
                .map(Message::Utilities),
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
                None => self.settings.update(msg).map(Message::Settings),
            },
            Message::Console(msg) => self.console.update(msg).map(Message::Console),
            Message::UpdateChecked(result) => {
                self.apply_update_check(result);
                Task::none()
            }
            Message::OpenUrl(url) => {
                open_external(&url);
                Task::none()
            }
            Message::DismissBanner => {
                self.banner = None;
                Task::none()
            }
            Message::SampleSystem => {
                self.console.sample();
                Task::none()
            }
            Message::Tick => Task::none(),
        }
    }

    fn window_action(&self, action: titlebar::Message) -> Task<Message> {
        let Some(id) = self.window else {
            return Task::none();
        };
        match action {
            titlebar::Message::Minimize => window::minimize(id),
            titlebar::Message::Maximize => window::toggle_maximize(id),
            titlebar::Message::Close => window::close(id),
            titlebar::Message::Drag => window::drag(id),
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
                self.shared.api = self.shared.api.with_key(draft.api_key());
                self.palette = Palette::new(draft.inverted);
                self.settings.status = Some((true, "configuration enregistrée sur disque"));
                self.shared
                    .note(Level::System, "configuration enregistrée (config.toml)");
            }
            Err(err) => {
                let message = format!("échec d'écriture: {err}");
                self.settings.status = Some((false, message.clone()));
                self.shared.note(Level::Error, message);
            }
        }

        Task::none()
    }

    fn apply_update_check(&mut self, result: Result<Option<updater::Release>, String>) {
        match result {
            Ok(Some(release)) => {
                self.shared.note(
                    Level::Net,
                    format!("mise à jour disponible: {}", release.tag),
                );
                self.banner = Some(Banner {
                    text: format!("MISE A JOUR {} DISPONIBLE", release.tag),
                    tone: Level::Net,
                });
                self.settings.set_release(Some(release));
            }
            Ok(None) => {
                self.shared.note(Level::Net, "aucune mise à jour disponible");
            }
            Err(err) => {
                self.shared
                    .note(Level::Warn, format!("vérification MAJ impossible: {err}"));
            }
        }
    }

    pub fn theme(&self) -> iced::Theme {
        self.palette.iced_theme()
    }

    pub fn subscription(&self) -> Subscription<Message> {
        let mut subscriptions = vec![
            window::events().map(|(id, event)| Message::WindowEvent(id, event)),
        ];

        if self.page == Page::Console {
            subscriptions.push(
                iced::time::every(Duration::from_secs(2)).map(|_| Message::SampleSystem),
            );
        }

        if self.training.running() {
            subscriptions.push(
                iced::time::every(Duration::from_secs(1))
                    .map(|_| Message::Training(training::Message::Tick)),
            );
        }

        Subscription::batch(subscriptions)
    }

    pub fn view(&self) -> Element<'_, Message> {
        let p = self.palette;

        let content: Element<'_, Message> = match self.page {
            Page::Dashboard => dashboard::view(&self.dashboard, &self.shared, p).map(Message::Dashboard),
            Page::Tracker => tracker::view(&self.tracker, &self.shared, p).map(Message::Tracker),
            Page::Training => training::view(&self.training, &self.shared, p).map(Message::Training),
            Page::Optimizer => {
                optimizer::view(&self.optimizer, &self.shared, p).map(Message::Optimizer)
            }
            Page::Utilities => {
                utilities::view(&self.utilities, &self.shared, p).map(Message::Utilities)
            }
            Page::Settings => settings::view(&self.settings, &self.shared, p).map(Message::Settings),
            Page::Console => console::view(&self.console, &self.shared, p).map(Message::Console),
        };

        let banner: Element<'_, Message> = match &self.banner {
            Some(banner) => container(
                row![
                    text(&banner.text)
                        .size(10.0)
                        .font(theme::MONO_BOLD)
                        .color(p.fg()),
                    text(match banner.tone {
                        Level::Error => " ERR",
                        Level::Warn => " WRN",
                        Level::Net => " NET",
                        Level::System => " SYS",
                    })
                    .size(9.0)
                    .font(theme::MONO)
                    .color(p.muted()),
                    iced::widget::horizontal_space(),
                    button(text("X").size(9.0).font(theme::MONO).color(p.fg()))
                        .padding([1, 6])
                        .style(theme::ghost(p))
                        .on_press(Message::DismissBanner),
                ]
                .spacing(8)
                .align_y(iced::Alignment::Center),
            )
            .padding([4, 8])
            .width(Length::Fill)
            .style(theme::frame_active(p))
            .into(),
            None => container(text("")).height(Length::Fixed(0.0)).into(),
        };

        let layout = column![
            titlebar::view(self.page.title(), p).map(Message::Titlebar),
            container(banner).padding([0, 12]).height(Length::Shrink),
            row![
                sidebar::view(p, self.page).map(Message::Navigate),
                container(content)
                    .width(Length::Fill)
                    .height(Length::Fill)
                    .padding(14)
                    .style(theme::bare(p)),
            ]
            .height(Length::Fill),
        ];

        container(layout)
            .width(Length::Fill)
            .height(Length::Fill)
            .style(theme::window(p))
            .into()
    }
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

pub fn run() -> iced::Result {
    let icon = window::icon::from_file_data(
        include_bytes!("../assets/icons/app_icon.png"),
        None,
    )
    .ok();

    iced::application(App::boot, App::update, App::view)
        .theme(App::theme)
        .font(theme::MONO)
        .fonts([
            include_bytes!("../assets/fonts/allo.ttf").as_slice(),
            include_bytes!("../assets/fonts/fa-solid-900.ttf").as_slice(),
        ])
        .antialiasing(true)
        .window(window::Settings {
            size: iced::Size::new(1280.0, 800.0),
            min_size: Some(iced::Size::new(1024.0, 680.0)),
            position: window::Position::Centered,
            decorations: false,
            transparent: false,
            resizable: true,
            icon,
            ..window::Settings::default()
        })
        .subscription(App::subscription)
        .run()
}

/// Conversions de résultats réseau vers les messages d'erreur affichables.
pub fn outcome_error<T>(outcome: &Outcome<T>) -> Option<String> {
    match &outcome.result {
        Ok(_) => None,
        Err(err) => Some(err.clone()),
    }
}

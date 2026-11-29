//! Paramètres : compte, apparence, chemins, raccourcis, mises à jour.

use iced::widget::{button, column, container, row, scrollable, text, text_input, Space};
use iced::{Element, Length};

use crate::app::Shared;
use crate::core::config_manager::{self, AppSettings};
use crate::core::updater::Release;
use crate::theme::{self, Palette};
use crate::ui;

pub struct State {
    pub draft: AppSettings,
    pub status: Option<(bool, String)>,
    pub ini_detected: Option<String>,
    pub release: Option<Release>,
}

/// Actions interceptées par `App` (elles touchent le disque ou la fenêtre).
pub enum Action {
    Save,
    ToggleTheme,
    DetectIni,
    OpenTools(&'static str),
}

#[derive(Debug, Clone)]
pub enum Message {
    EpicName(String),
    Region(String),
    ApiKey(String),
    FontScale(u16),
    IniPath(String),
    HotkeyTimer(String),
    HotkeyTracker(String),
    HotkeyConsole(String),
    AutoUpdate(bool),
    Save,
    ToggleTheme,
    DetectIni,
    OpenTools(&'static str),
}

pub fn action(message: &Message) -> Option<Action> {
    match message {
        Message::Save => Some(Action::Save),
        Message::ToggleTheme => Some(Action::ToggleTheme),
        Message::DetectIni => Some(Action::DetectIni),
        Message::OpenTools(link) => Some(Action::OpenTools(link)),
        _ => None,
    }
}

impl State {
    pub fn new(settings: AppSettings) -> Self {
        let ini_detected = config_manager::locate(&settings.ini_path)
            .map(|path| path.display().to_string());
        Self {
            draft: settings,
            status: None,
            ini_detected,
            release: None,
        }
    }

    pub fn detect(&mut self) {
        self.ini_detected =
            config_manager::locate(&self.draft.ini_path).map(|path| path.display().to_string());
        self.status = Some(match &self.ini_detected {
            Some(path) => (true, format!("GameUserSettings.ini détecté: {path}")),
            None => (
                false,
                "GameUserSettings.ini introuvable — renseigner un chemin manuel".to_string(),
            ),
        });
    }

    pub fn set_release(&mut self, release: Option<Release>) {
        self.release = release;
    }

    pub fn update(&mut self, message: Message) {
        match message {
            Message::EpicName(value) => self.draft.epic_name = value,
            Message::Region(value) => self.draft.region = value,
            Message::ApiKey(value) => self.draft.api_key = value,
            Message::FontScale(value) => self.draft.font_scale = value,
            Message::IniPath(value) => self.draft.ini_path = value,
            Message::HotkeyTimer(value) => self.draft.hotkeys.timer = value,
            Message::HotkeyTracker(value) => self.draft.hotkeys.tracker = value,
            Message::HotkeyConsole(value) => self.draft.hotkeys.console = value,
            Message::AutoUpdate(value) => self.draft.auto_check_updates = value,
            Message::Save | Message::DetectIni | Message::ToggleTheme | Message::OpenTools(_) => {}
        }
    }
}

pub fn view<'a>(state: &'a State, shared: &'a Shared, p: Palette) -> Element<'a, Message> {
    let scale = shared.scale();
    let draft = &state.draft;

    let account = section(
        "1. COMPTE",
        p,
        scale,
        column![
            field("PSEUDO EPIC", &draft.epic_name, Message::EpicName, p, scale),
            field("REGION", &draft.region, Message::Region, p, scale),
            field_masked("CLE API FORTNITE-API", &draft.api_key, Message::ApiKey, p, scale),
            ui::dim(
                "Clé stockée en clair dans config.toml local, jamais journalisée.",
                p,
                scale,
            ),
        ],
    );

    let appearance = section(
        "2. APPARENCE",
        p,
        scale,
        column![
            row![
                text("INVERSION THEME [0=NOIR / 1=BLANC]")
                    .size(11.0)
                    .font(theme::MONO)
                    .color(p.fg()),
                Space::new().width(Length::Fill),
                button(
                    text(if draft.inverted { "[1]" } else { "[0]" })
                        .size(12.0)
                        .font(theme::MONO_BOLD)
                        .color(p.fg()),
                )
                .padding([3, 12])
                .style(theme::solid(p))
                .on_press(Message::ToggleTheme),
            ]
            .align_y(iced::Alignment::Center),
            Space::new().height(Length::Fixed(8.0)),
            row![
                text("TAILLE POLICE")
                    .size(11.0)
                    .font(theme::MONO)
                    .color(p.fg()),
                Space::new().width(Length::Fill),
                button(text("-").size(11.0).font(theme::MONO_BOLD).color(p.fg()))
                    .padding([2, 8])
                    .style(theme::ghost(p))
                    .on_press(Message::FontScale(draft.font_scale.saturating_sub(5).max(80))),
                text(format!("{} %", draft.font_scale))
                    .size(11.0)
                    .font(theme::MONO_BOLD)
                    .color(p.fg()),
                button(text("+").size(11.0).font(theme::MONO_BOLD).color(p.fg()))
                    .padding([2, 8])
                    .style(theme::ghost(p))
                    .on_press(Message::FontScale((draft.font_scale + 5).min(160))),
            ]
            .spacing(8)
            .align_y(iced::Alignment::Center),
        ],
    );

    let paths = section(
        "3. CHEMINS SYSTEME",
        p,
        scale,
        column![
            field("GameUserSettings.ini (vide = auto)", &draft.ini_path, Message::IniPath, p, scale),
            Space::new().height(Length::Fixed(6.0)),
            row![
                button(text("DETECTER").size(10.0).font(theme::MONO_BOLD).color(p.fg()))
                    .padding([4, 8])
                    .style(theme::ghost(p))
                    .on_press(Message::DetectIni),
                ui::dim(
                    state
                        .ini_detected
                        .as_deref()
                        .unwrap_or("non détecté"),
                    p,
                    scale * 0.95,
                ),
            ]
            .spacing(10)
            .align_y(iced::Alignment::Center),
            Space::new().height(Length::Fixed(4.0)),
            ui::dim(
                "AppData/FortniteGame/Saved/Config/WindowsClient",
                p,
                scale * 0.95,
            ),
        ],
    );

    let hotkeys = section(
        "4. RACCOURCIS CLAVIER",
        p,
        scale,
        row![
            field("TIMER", &draft.hotkeys.timer, Message::HotkeyTimer, p, scale),
            field("TRACKER", &draft.hotkeys.tracker, Message::HotkeyTracker, p, scale),
            field("CONSOLE", &draft.hotkeys.console, Message::HotkeyConsole, p, scale),
        ]
        .spacing(10),
    );

    let updates = section(
        "5. MISES A JOUR & MAINTENANCE",
        p,
        scale,
        column![
            ui::checkbox(
                draft.auto_check_updates,
                "Vérifier les mises à jour au démarrage",
                p,
                Message::AutoUpdate(!draft.auto_check_updates),
            ),
            Space::new().height(Length::Fixed(4.0)),
            ui::dim(
                match &state.release {
                    Some(release) => format!("version {} disponible ({})", release.tag, release.url),
                    None => format!("version installée {} — à jour", env!("CARGO_PKG_VERSION")),
                },
                p,
                scale * 0.95,
            ),
            Space::new().height(Length::Fixed(8.0)),
            row![
                link_button("EPIC GAMES", "https://www.epicgames.com/fortnite", p),
                link_button("CLASSEMENTS FNCS", "https://www.fortnite.com/competitive", p),
                link_button("REPLAYS LOCAUX", "https://www.epicgames.com/fortnite", p),
            ]
            .spacing(8),
            Space::new().height(Length::Fixed(6.0)),
            ui::dim(
                "Désinstallation : Paramètres Windows > Applications > FORT_CORE.",
                p,
                scale * 0.95,
            ),
        ],
    );

    let save_row = row![
        button(
            text("ENREGISTRER LA CONFIGURATION")
                .size(10.0)
                .font(theme::MONO_BOLD)
                .color(p.fg())
        )
        .padding([7, 14])
        .style(theme::solid(p))
        .on_press(Message::Save),
        Space::new().width(Length::Fill),
        ui::dim(
            match &state.status {
                Some((ok, message)) => format!("{} {message}", if *ok { "OK" } else { "ERR" }),
                None => String::new(),
            },
            p,
            scale * 0.95,
        ),
    ]
    .align_y(iced::Alignment::Center);

    scrollable(
        column![
            ui::heading("PARAMETRES", p, scale),
            Space::new().height(Length::Fixed(10.0)),
            account,
            appearance,
            paths,
            hotkeys,
            updates,
            save_row,
        ]
        .spacing(10),
    )
    .height(Length::Fill)
    .into()
}

fn section<'a>(
    title: &'a str,
    p: Palette,
    scale: f32,
    content: impl Into<Element<'a, Message>>,
) -> Element<'a, Message> {
    ui::panel(
        column![
            ui::heading(title, p, scale * 0.9),
            Space::new().height(Length::Fixed(8.0)),
            content.into(),
        ],
        p,
    )
}

fn field<'a>(
    label: &'a str,
    value: &'a str,
    on_input: fn(String) -> Message,
    p: Palette,
    scale: f32,
) -> Element<'a, Message> {
    column![
        ui::dim(label, p, scale * 0.9),
        text_input("", value)
            .on_input(on_input)
            .padding(6)
            .size(11.0)
            .font(theme::MONO)
            .style(theme::input(p)),
    ]
    .spacing(3)
    .width(Length::Fill)
    .into()
}

fn field_masked<'a>(
    label: &'a str,
    value: &'a str,
    on_input: fn(String) -> Message,
    p: Palette,
    scale: f32,
) -> Element<'a, Message> {
    column![
        ui::dim(label, p, scale * 0.9),
        text_input("coller la clé ici", value)
            .on_input(on_input)
            .secure(true)
            .padding(6)
            .size(11.0)
            .font(theme::MONO)
            .style(theme::input(p)),
    ]
    .spacing(3)
    .width(Length::Fill)
    .into()
}

fn link_button<'a>(label: &'a str, url: &'static str, p: Palette) -> Element<'a, Message> {
    button(text(label).size(10.0).font(theme::MONO_BOLD).color(p.fg()))
        .padding([4, 8])
        .style(theme::ghost(p))
        .on_press(Message::OpenTools(url))
        .into()
}

/// Conteneur utilitaire, pour garder `container` importé même en refonte.
#[allow(dead_code)]
fn _unused<'a>(p: Palette) -> Element<'a, Message> {
    container(text("")).style(theme::frame(p)).into()
}

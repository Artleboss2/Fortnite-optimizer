//! Système & Config : sauvegarde, comparaison et restauration de
//! `GameUserSettings.ini`. Toute écriture est précédée d'un backup.

use std::path::PathBuf;
use std::sync::Arc;

use iced::widget::{button, column, container, row, scrollable, text, Space};
use iced::{Element, Length, Task};

use crate::app::Shared;
use crate::core::config_manager::{self, GuideRow, IniDiff, GUIDE, RESOLUTIONS};
use crate::core::log::Level;
use crate::core::store::{BackupRow, Store};
use crate::theme::{self, Palette};
use crate::ui;

pub struct State {
    pub path: Option<PathBuf>,
    pub raw: Option<String>,
    pub backups: Vec<BackupRow>,
    pub selected: Option<i64>,
    pub diff: Vec<IniDiff>,
    pub status: Option<(bool, String)>,
    pub guide_tag: Option<&'static str>,
}

impl Default for State {
    fn default() -> Self {
        Self {
            path: None,
            raw: None,
            backups: Vec::new(),
            selected: None,
            diff: Vec::new(),
            status: None,
            guide_tag: None,
        }
    }
}

#[derive(Debug, Clone)]
pub struct Snapshot {
    path: PathBuf,
    raw: String,
    backups: Vec<BackupRow>,
}

#[derive(Debug, Clone)]
pub enum Message {
    Load,
    Loaded(Result<Snapshot, String>),
    Backup,
    Backed(Result<usize, String>),
    Select(i64),
    DiffLoaded(Result<(i64, Vec<IniDiff>), String>),
    Restore,
    Restored(Result<String, String>),
    ApplyResolution(u32, u32),
    ResolutionApplied(Result<String, String>),
    GuideTag(Option<&'static str>),
}

pub fn update(state: &mut State, message: Message, shared: &Shared) -> Task<Message> {
    match message {
        Message::Load => {
            let settings = shared.settings.clone();
            let store: Arc<Store> = shared.store.clone();
            Task::perform(
                async move {
                    crate::core::blocking(move || -> Result<Snapshot, String> {
                        let path = config_manager::locate(&settings.ini_path)
                            .ok_or_else(|| "GameUserSettings.ini introuvable".to_string())?;
                        let raw = std::fs::read_to_string(&path)
                            .map_err(|e| format!("lecture {}: {e}", path.display()))?;
                        let backups = store.backups();
                        Ok(Snapshot {
                            path,
                            raw,
                            backups,
                        })
                    })
                    .await
                },
                |result| Message::Loaded(result.and_then(|inner| inner)),
            )
        }
        Message::Loaded(result) => {
            match result {
            Ok(snapshot) => {
                shared.note(
                    Level::System,
                    format!(
                        "INI chargé: {} ({} octets)",
                        snapshot.path.display(),
                        snapshot.raw.len()
                    ),
                );
                state.path = Some(snapshot.path);
                state.raw = Some(snapshot.raw);
                state.backups = snapshot.backups;
                state.status = Some((true, "configuration détectée".into()));
            }
            Err(err) => {
                shared.note(Level::Error, err.clone());
                state.status = Some((false, err));
            }
            }
            Task::none()
        }
        Message::Backup => {
            let Some(raw) = state.raw.clone() else {
                state.status = Some((false, "charger l'INI avant toute sauvegarde".into()));
                return Task::none();
            };
            let store: Arc<Store> = shared.store.clone();
            Task::perform(
                async move {
                    crate::core::blocking(move || -> Result<usize, String> {
                        config_manager::backup_file(&raw, "manual")
                            .map_err(|e| format!("backup fichier: {e}"))?;
                        store
                            .save_backup("manual", &raw)
                            .ok_or_else(|| "backup SQLite impossible".to_string())?;
                        store.prune_backups(20);
                        Ok(store.backups().len())
                    })
                    .await
                },
                |result| Message::Backed(result.and_then(|inner| inner)),
            )
        }
        Message::Backed(result) => {
            match result {
                Ok(count) => {
                    shared.note(Level::System, format!("backup enregistré ({count} profils)"));
                    state.status = Some((true, format!("{count} profils sauvegardés")));
                }
                Err(err) => {
                    shared.note(Level::Error, err.clone());
                    state.status = Some((false, err));
                }
            }
            Task::perform(async { Message::Load }, |msg| msg)
        }
        Message::Select(id) => {
            state.selected = Some(id);
            let Some(raw) = state.raw.clone() else {
                return Task::none();
            };
            let store: Arc<Store> = shared.store.clone();
            Task::perform(
                async move {
                    crate::core::blocking(move || -> Result<(i64, Vec<IniDiff>), String> {
                        let body = store
                            .backup_body(id)
                            .ok_or_else(|| "profil introuvable".to_string())?;
                        let diff = config_manager::diff(&config_manager::parse(&body), &config_manager::parse(&raw));
                        Ok((id, diff))
                    })
                    .await
                },
                |result| Message::DiffLoaded(result.and_then(|inner| inner)),
            )
        }
        Message::DiffLoaded(result) => {
            match result {
                Ok((id, diff)) => {
                    state.selected = Some(id);
                    state.diff = diff;
                }
                Err(err) => {
                    shared.note(Level::Error, err.clone());
                    state.status = Some((false, err));
                }
            }
            Task::none()
        }
        Message::Restore => {
            let (Some(path), Some(id), Some(raw)) =
                (state.path.clone(), state.selected, state.raw.clone())
            else {
                state.status = Some((false, "sélectionner un profil à restaurer".into()));
                return Task::none();
            };
            let store: Arc<Store> = shared.store.clone();
            Task::perform(
                async move {
                    crate::core::blocking(move || -> Result<String, String> {
                        let body = store
                            .backup_body(id)
                            .ok_or_else(|| "profil introuvable".to_string())?;
                        // Filet de sécurité avant écrasement.
                        config_manager::backup_file(&raw, "pre-restore")
                            .map_err(|e| format!("backup pré-restauration: {e}"))?;
                        store.save_backup("pre-restore", &raw);
                        std::fs::write(&path, body)
                            .map_err(|e| format!("écriture {}: {e}", path.display()))?;
                        Ok(format!("restauré dans {}", path.display()))
                    })
                    .await
                },
                |result| Message::Restored(result.and_then(|inner| inner)),
            )
        }
        Message::Restored(result) => match result {
            Ok(message) => {
                shared.note(Level::System, message.clone());
                state.status = Some((true, message));
                Task::perform(async { Message::Load }, |msg| msg)
            }
            Err(err) => {
                shared.note(Level::Error, err.clone());
                state.status = Some((false, err));
                Task::none()
            }
        },
        Message::ApplyResolution(width, height) => {
            let (Some(path), Some(raw)) = (state.path.clone(), state.raw.clone()) else {
                state.status = Some((false, "charger l'INI avant de changer la resolution".into()));
                return Task::none();
            };
            let store: Arc<Store> = shared.store.clone();
            Task::perform(
                async move {
                    crate::core::blocking(move || -> Result<String, String> {
                        config_manager::backup_file(&raw, "pre-resolution")
                            .map_err(|e| format!("backup fichier: {e}"))?;
                        store.save_backup("pre-resolution", &raw);
                        store.prune_backups(20);
                        let updated = config_manager::set_resolution(&raw, width, height);
                        std::fs::write(&path, updated)
                            .map_err(|e| format!("écriture {}: {e}", path.display()))?;
                        Ok(format!("resolution {width}×{height} appliquee"))
                    })
                    .await
                },
                |result| Message::ResolutionApplied(result.and_then(|inner| inner)),
            )
        }
        Message::ResolutionApplied(result) => match result {
            Ok(message) => {
                shared.note(Level::System, message.clone());
                state.status = Some((true, message));
                Task::perform(async { Message::Load }, |msg| msg)
            }
            Err(err) => {
                shared.note(Level::Error, err.clone());
                state.status = Some((false, err));
                Task::none()
            }
        },
        Message::GuideTag(tag) => {
            state.guide_tag = tag;
            Task::none()
        }
    }
}

// ---------------------------------------------------------------------------
// Vue
// ---------------------------------------------------------------------------

pub fn view<'a>(state: &'a State, shared: &'a Shared, p: Palette) -> Element<'a, Message> {
    let scale = shared.scale();

    let header = row![
        ui::heading("SYSTEME & CONFIG", p, scale),
        Space::new().width(Length::Fill),
        button(text("CHARGER L'INI").size(10.0).font(theme::MONO_BOLD).color(p.fg()))
            .padding([5, 10])
            .style(theme::ghost(p))
            .on_press(Message::Load),
        button(text("SAUVEGARDER").size(10.0).font(theme::MONO_BOLD).color(p.fg()))
            .padding([5, 10])
            .style(theme::ghost(p))
            .on_press(Message::Backup),
        button(text("RESTAURER").size(10.0).font(theme::MONO_BOLD).color(p.fg()))
            .padding([5, 10])
            .style(theme::solid(p))
            .on_press(Message::Restore),
    ]
    .spacing(6)
    .align_y(iced::Alignment::Center);

    let path_line = match &state.path {
        Some(path) => format!("{}", path.display()),
        None => "aucun fichier chargé".to_string(),
    };

    let status = match &state.status {
        Some((ok, message)) => format!("{} {message}", if *ok { "OK" } else { "ERR" }),
        None => "en attente".to_string(),
    };

    scrollable(
        column![
            header,
            Space::new().height(Length::Fixed(6.0)),
            ui::dim(path_line, p, scale * 0.95),
            ui::dim(status, p, scale * 0.95),
            Space::new().height(Length::Fixed(10.0)),
            row![
                container(profiles_panel(state, p, scale))
                    .width(Length::FillPortion(4))
                    .height(Length::Fill),
                Space::new().width(Length::Fixed(10.0)),
                container(diff_panel(state, p, scale))
                    .width(Length::FillPortion(8))
                    .height(Length::Fill),
            ]
            .height(Length::Fixed(240.0)),
            Space::new().height(Length::Fixed(10.0)),
            resolution_panel(state, p, scale),
            Space::new().height(Length::Fixed(10.0)),
            guide_panel(state, p, scale),
        ]
        .spacing(0),
    )
    .height(Length::Fill)
    .into()
}

fn resolution_panel<'a>(state: &'a State, p: Palette, scale: f32) -> Element<'a, Message> {
    let ready = state.raw.is_some();
    let mut presets = row![].spacing(6);
    for preset in RESOLUTIONS {
        let label = format!(
            "{} {}",
            if preset.stretched { "STRETCH" } else { "NORMALE" },
            preset.label
        );
        presets = presets.push(preset_button(
            label,
            !preset.stretched,
            p,
            ready.then_some(Message::ApplyResolution(preset.width, preset.height)),
        ));
    }

    ui::panel(
        column![
            ui::panel_header("RESOLUTION & STRETCH", "PLEIN ECRAN", p, scale),
            Space::new().height(Length::Fixed(8.0)),
            ui::dim(
                "Changer de resolution reecrit GameUserSettings.ini (backup automatique) et \
                 force le plein ecran exclusif : relancer Fortnite pour appliquer. \
                 Charger l'INI avant de choisir une resolution.",
                p,
                scale * 0.95,
            ),
            Space::new().height(Length::Fixed(8.0)),
            presets,
        ],
        p,
    )
}

fn preset_button<'a>(
    label: String,
    primary: bool,
    p: Palette,
    on_press: Option<Message>,
) -> Element<'a, Message> {
    if primary {
        button(
            text(label)
                .size(9.5)
                .font(theme::MONO_BOLD)
                .line_height(theme::LINE)
                .color(p.on_accent()),
        )
        .padding([5, 10])
        .style(theme::solid(p))
        .on_press_maybe(on_press)
        .into()
    } else {
        button(
            text(label)
                .size(9.5)
                .font(theme::MONO_BOLD)
                .line_height(theme::LINE)
                .color(p.fg()),
        )
        .padding([5, 10])
        .style(theme::ghost(p))
        .on_press_maybe(on_press)
        .into()
    }
}

fn profiles_panel<'a>(state: &'a State, p: Palette, scale: f32) -> Element<'a, Message> {
    let mut list = column![].spacing(3);
    if state.backups.is_empty() {
        list = list.push(ui::dim("aucun profil sauvegardé", p, scale));
    }
    for backup in &state.backups {
        let active = state.selected == Some(backup.id);
        list = list.push(
            button(
                column![
                    text(crate::core::stamp(backup.created_at))
                        .size(10.0)
                        .font(theme::MONO_BOLD)
                        .color(if active { p.bg() } else { p.fg() }),
                    text(format!("{} · {} o", backup.label, backup.bytes))
                        .size(9.0)
                        .font(theme::MONO)
                        .color(if active { p.bg() } else { p.muted() }),
                ]
                .spacing(1)
                .width(Length::Fill),
            )
            .padding([4, 6])
            .width(Length::Fill)
            .style(theme::nav(p, active))
            .on_press(Message::Select(backup.id)),
        );
    }

    ui::panel(
        column![
            ui::panel_header("PROFILS", "LOCAL", p, scale),
            Space::new().height(Length::Fixed(8.0)),
            scrollable(list).height(Length::Fixed(190.0)),
        ],
        p,
    )
}

fn diff_panel<'a>(state: &'a State, p: Palette, scale: f32) -> Element<'a, Message> {
    let mut list = column![].spacing(2);
    if state.diff.is_empty() {
        list = list.push(ui::dim(
            "Sélectionner un profil sauvegardé pour afficher les différences.",
            p,
            scale,
        ));
    }
    for entry in state.diff.iter().take(40) {
        list = list.push(
            row![
                text(entry.label())
                    .size(9.5)
                    .font(theme::MONO)
                    .color(p.fg())
                    .width(Length::FillPortion(5)),
                text(entry.before.as_deref().unwrap_or("∅"))
                    .size(9.5)
                    .font(theme::MONO)
                    .color(p.muted())
                    .width(Length::FillPortion(3)),
                text("->")
                    .size(9.5)
                    .font(theme::MONO)
                    .color(p.muted()),
                text(entry.after.as_deref().unwrap_or("∅"))
                    .size(9.5)
                    .font(theme::MONO_BOLD)
                    .color(p.fg()),
            ]
            .spacing(8),
        );
    }

    ui::panel(
        column![
            ui::panel_header("DIFF VIEWER", "SAUVEGARDE -> ACTUEL", p, scale),
            Space::new().height(Length::Fixed(8.0)),
            scrollable(list).height(Length::Fixed(190.0)),
            ui::dim(
                "∅ = clé absente d'un côté. Restauration = écriture du profil choisi.",
                p,
                scale * 0.9,
            ),
        ],
        p,
    )
}

fn guide_panel<'a>(state: &'a State, p: Palette, scale: f32) -> Element<'a, Message> {
    let mut filters = row![].spacing(4);
    for tag in [None, Some("COMPÉTITIF"), Some("OPTIMAL")] {
        let label = tag.unwrap_or("TOUT");
        let active = state.guide_tag == tag;
        filters = filters.push(
            button(
                text(label)
                    .size(9.5)
                    .font(theme::MONO_BOLD)
                    .color(if active { p.bg() } else { p.fg() }),
            )
            .padding([4, 8])
            .style(theme::nav(p, active))
            .on_press(Message::GuideTag(tag)),
        );
    }

    let mut list = column![].spacing(5);
    for GuideRow {
        path,
        value,
        tag,
        why,
    } in GUIDE.iter()
    {
        if let Some(filter) = state.guide_tag {
            if filter != *tag {
                continue;
            }
        }
        list = list.push(
            row![
                text(*path)
                    .size(9.5)
                    .font(theme::MONO)
                    .color(p.muted())
                    .width(Length::FillPortion(5)),
                text(*value)
                    .size(9.5)
                    .font(theme::MONO_BOLD)
                    .color(p.fg())
                    .width(Length::FillPortion(2)),
                ui::tag(*tag, p, *tag == "COMPÉTITIF"),
                Space::new().width(Length::Fixed(8.0)),
                text(*why)
                    .size(9.5)
                    .font(theme::MONO)
                    .color(p.fg())
                    .width(Length::FillPortion(5)),
            ]
            .spacing(6)
            .align_y(iced::Alignment::Center),
        );
    }

    ui::panel(
        column![
            ui::panel_header("GUIDE DES REGLAGES", "FPS / X250", p, scale),
            Space::new().height(Length::Fixed(8.0)),
            filters,
            Space::new().height(Length::Fixed(8.0)),
            scrollable(list).height(Length::Fixed(140.0)),
            ui::dim(
                "Appliquer les valeurs une à une, puis vérifier en jeu : aucun réglage n'est écrit automatiquement.",
                p,
                scale * 0.9,
            ),
        ],
        p,
    )
}

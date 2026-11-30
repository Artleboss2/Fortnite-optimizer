//! Configuration locale.
//!
//! Deux périmètres distincts, volontairement séparés :
//! - `GameUserSettings.ini` de Fortnite : lu, comparé, sauvegardé, restauré.
//! - `config.toml` de FORT_CORE : préférences de l'application.
//!
//! Aucune écriture n'est faite sans action explicite de l'utilisateur, et un
//! backup horodaté précède chaque restauration.

use std::collections::BTreeMap;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

pub const APP_DIR: &str = "fort_core";

// ---------------------------------------------------------------------------
// Préférences applicatives
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Hotkeys {
    pub timer: String,
    pub tracker: String,
}

impl Default for Hotkeys {
    fn default() -> Self {
        Self {
            timer: "F1".into(),
            tracker: "F2".into(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct AppSettings {
    pub epic_name: String,
    pub region: String,
    pub inverted: bool,
    pub font_scale: u16,
    /// Chemin forcé vers GameUserSettings.ini (vide = auto-détection).
    pub ini_path: String,
    pub hotkeys: Hotkeys,
    pub auto_check_updates: bool,
    pub font_scale_announced: bool,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            epic_name: String::new(),
            region: "EU".into(),
            inverted: false,
            font_scale: 100,
            ini_path: String::new(),
            hotkeys: Hotkeys::default(),
            auto_check_updates: true,
            font_scale_announced: false,
        }
    }
}

/// Répertoire de données : `%APPDATA%\fort_core` / `~/.local/share/fort_core`.
pub fn data_dir() -> PathBuf {
    dirs::data_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join(APP_DIR)
}

pub fn settings_path() -> PathBuf {
    data_dir().join("config.toml")
}

impl AppSettings {
    pub fn load() -> Self {
        match fs::read_to_string(settings_path()) {
            Ok(raw) => toml::from_str(&raw).unwrap_or_default(),
            Err(_) => Self::default(),
        }
    }

    pub fn save(&self) -> io::Result<()> {
        let dir = data_dir();
        fs::create_dir_all(&dir)?;
        let raw = toml::to_string_pretty(self)
            .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;
        fs::write(settings_path(), raw)
    }

    /// Échelle typographique appliquée aux tailles de police (100-125 %).
    pub fn scale(&self) -> f32 {
        (self.font_scale.clamp(80, 160) as f32) / 100.0
    }
}

// ---------------------------------------------------------------------------
// GameUserSettings.ini
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IniKey {
    pub section: String,
    pub key: String,
    pub value: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IniDiff {
    pub section: String,
    pub key: String,
    pub before: Option<String>,
    pub after: Option<String>,
}

impl IniDiff {
    pub fn label(&self) -> String {
        let section = self.section.trim_matches(|c| c == '[' || c == ']');
        if section.is_empty() {
            self.key.clone()
        } else {
            format!("{section}.{}", self.key)
        }
    }
}

/// Analyse ligne à ligne : ordre conservé, commentaires et lignes vides ignorés.
pub fn parse(raw: &str) -> Vec<IniKey> {
    let mut section = String::new();
    let mut out = Vec::with_capacity(64);
    for line in raw.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with(';') || line.starts_with('#') {
            continue;
        }
        if line.starts_with('[') && line.ends_with(']') {
            section = line.to_string();
            continue;
        }
        if let Some((key, value)) = line.split_once('=') {
            out.push(IniKey {
                section: section.clone(),
                key: key.trim().to_string(),
                value: value.trim().to_string(),
            });
        }
    }
    out
}

pub fn as_map(keys: &[IniKey]) -> BTreeMap<String, String> {
    keys.iter()
        .map(|k| (format!("{}.{}", k.section, k.key), k.value.clone()))
        .collect()
}

/// Diff ordonné et stable (avant / après), sans allocation superflue.
pub fn diff(before: &[IniKey], after: &[IniKey]) -> Vec<IniDiff> {
    let before_map = as_map(before);
    let after_map = as_map(after);
    let mut out = Vec::new();

    for (composite, value) in &before_map {
        let (section, key) = split_composite(composite);
        match after_map.get(composite) {
            Some(new) if new == value => {}
            Some(new) => out.push(IniDiff {
                section: section.to_string(),
                key: key.to_string(),
                before: Some(value.clone()),
                after: Some(new.clone()),
            }),
            None => out.push(IniDiff {
                section: section.to_string(),
                key: key.to_string(),
                before: Some(value.clone()),
                after: None,
            }),
        }
    }

    for (composite, value) in &after_map {
        if before_map.contains_key(composite) {
            continue;
        }
        let (section, key) = split_composite(composite);
        out.push(IniDiff {
            section: section.to_string(),
            key: key.to_string(),
            before: None,
            after: Some(value.clone()),
        });
    }

    out
}

fn split_composite(composite: &str) -> (&str, &str) {
    match composite.split_once('.') {
        Some((section, key)) => (section, key),
        None => ("", composite),
    }
}

/// Détecte `GameUserSettings.ini` : override utilisateur puis emplacements
/// standards (Windows natif, préfixes Wine/Heroic sous Linux).
pub fn locate(override_path: &str) -> Option<PathBuf> {
    let trimmed = override_path.trim();
    if !trimmed.is_empty() {
        let path = PathBuf::from(trimmed);
        return if path.is_file() { Some(path) } else { None };
    }

    let mut candidates: Vec<PathBuf> = Vec::with_capacity(4);
    if let Ok(local) = std::env::var("LOCALAPPDATA") {
        candidates.push(
            Path::new(&local)
                .join("FortniteGame/Saved/Config/WindowsClient/GameUserSettings.ini"),
        );
        candidates.push(
            Path::new(&local).join("FortniteGame/Saved/Config/Windows/GameUserSettings.ini"),
        );
    }
    if let Some(home) = dirs::home_dir() {
        candidates.push(
            home.join(".local/share/FortniteGame/Saved/Config/WindowsClient/GameUserSettings.ini"),
        );
        candidates.push(
            home.join(".wine/drive_c/users")
                .join(std::env::var("USER").unwrap_or_default())
                .join("AppData/Local/FortniteGame/Saved/Config/WindowsClient/GameUserSettings.ini"),
        );
    }

    candidates.into_iter().find(|p| p.is_file())
}

/// Écrit un backup horodaté et renvoie son chemin.
pub fn backup_file(raw: &str, label: &str) -> io::Result<PathBuf> {
    let dir = data_dir().join("backups");
    fs::create_dir_all(&dir)?;
    let stamp = crate::core::stamp(crate::core::unix_now()).replace([':', ' '], "-");
    let name = format!("{stamp}-{label}.ini");
    let path = dir.join(name);
    fs::write(&path, raw)?;
    Ok(path)
}

// ---------------------------------------------------------------------------
// Résolution (stretched res)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy)]
pub struct ResolutionPreset {
    pub label: &'static str,
    pub width: u32,
    pub height: u32,
    pub stretched: bool,
}

/// Résolutions proposées dans la page CONFIG.
pub const RESOLUTIONS: &[ResolutionPreset] = &[
    ResolutionPreset {
        label: "1920×1080",
        width: 1920,
        height: 1080,
        stretched: false,
    },
    ResolutionPreset {
        label: "1728×1080",
        width: 1728,
        height: 1080,
        stretched: true,
    },
    ResolutionPreset {
        label: "1600×1080",
        width: 1600,
        height: 1080,
        stretched: true,
    },
    ResolutionPreset {
        label: "1440×1080",
        width: 1440,
        height: 1080,
        stretched: true,
    },
    ResolutionPreset {
        label: "1280×960",
        width: 1280,
        height: 960,
        stretched: true,
    },
];

/// Réécrit la résolution de `GameUserSettings.ini` en conservant tout le reste.
///
/// Passe en plein écran exclusif (nécessaire pour que le étirement s'applique)
/// et met à jour la résolution confirmée au dernier lancement.
pub fn set_resolution(raw: &str, width: u32, height: u32) -> String {
    const SECTION: &str = "[/Script/Engine.GameUserSettings]";
    let updates: [(&str, String); 5] = [
        ("ResolutionSizeX", width.to_string()),
        ("ResolutionSizeY", height.to_string()),
        ("LastUserConfirmedResolutionSizeX", width.to_string()),
        ("LastUserConfirmedResolutionSizeY", height.to_string()),
        ("FullscreenMode", "0".to_string()),
    ];

    let mut lines: Vec<String> = raw.lines().map(|line| line.to_string()).collect();
    let Some(start) = lines
        .iter()
        .position(|line| line.trim().eq_ignore_ascii_case(SECTION))
    else {
        if !lines.is_empty() {
            lines.push(String::new());
        }
        lines.push(SECTION.to_string());
        for (key, value) in &updates {
            lines.push(format!("{key}={value}"));
        }
        lines.push(String::new());
        return lines.join("\n");
    };

    let end = lines[start + 1..]
        .iter()
        .position(|line| {
            let trimmed = line.trim();
            trimmed.starts_with('[') && trimmed.ends_with(']')
        })
        .map(|offset| start + 1 + offset)
        .unwrap_or(lines.len());

    let mut missing: Vec<&str> = updates.iter().map(|(key, _)| *key).collect();
    for line in lines.iter_mut().take(end).skip(start + 1) {
        let Some((key, _)) = line.split_once('=') else {
            continue;
        };
        let key = key.trim().to_string();
        let Some((_, value)) = updates
            .iter()
            .find(|(candidate, _)| candidate.eq_ignore_ascii_case(&key))
        else {
            continue;
        };
        *line = format!("{key}={value}");
        missing.retain(|pending| !pending.eq_ignore_ascii_case(&key));
    }

    let mut insert_at = end;
    for key in missing {
        if let Some((_, value)) = updates.iter().find(|(candidate, _)| *candidate == key) {
            lines.insert(insert_at, format!("{key}={value}"));
            insert_at += 1;
        }
    }

    let mut out = lines.join("\n");
    if raw.ends_with('\n') {
        out.push('\n');
    }
    out
}

// ---------------------------------------------------------------------------
// Guide des réglages
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy)]
pub struct GuideRow {
    pub path: &'static str,
    pub value: &'static str,
    pub tag: &'static str,
    pub why: &'static str,
}

/// Recommandations FPS compétitives. `tag` : OPTIMAL (qualité) ou COMPÉTITIF.
pub const GUIDE: &[GuideRow] = &[
    GuideRow {
        path: "[ScalabilityGroups] sg.ResolutionQuality",
        value: "100.000000",
        tag: "COMPÉTITIF",
        why: "Résolution native : netteté des modèles à distance.",
    },
    GuideRow {
        path: "[ScalabilityGroups] sg.ViewDistanceQuality",
        value: "2",
        tag: "COMPÉTITIF",
        why: "Voir les rotations lointaines sans charger le GPU.",
    },
    GuideRow {
        path: "[ScalabilityGroups] sg.AntiAliasingQuality",
        value: "1",
        tag: "COMPÉTITIF",
        why: "TSR bas : contours nets, coût GPU minimal.",
    },
    GuideRow {
        path: "[ScalabilityGroups] sg.ShadowQuality",
        value: "0",
        tag: "COMPÉTITIF",
        why: "Ombres inutiles en build fight, gain net sur HD 5500.",
    },
    GuideRow {
        path: "[ScalabilityGroups] sg.PostProcessQuality",
        value: "0",
        tag: "COMPÉTITIF",
        why: "Supprime bloom et flou de mouvement.",
    },
    GuideRow {
        path: "[ScalabilityGroups] sg.TextureQuality",
        value: "2",
        tag: "OPTIMAL",
        why: "Textures basses : moins de VRAM partagée.",
    },
    GuideRow {
        path: "[ScalabilityGroups] sg.EffectsQuality",
        value: "1",
        tag: "COMPÉTITIF",
        why: "Effets réduits, visibilité des impacts conservée.",
    },
    GuideRow {
        path: "[ScalabilityGroups] sg.FoliageQuality",
        value: "0",
        tag: "COMPÉTITIF",
        why: "Moins de géométrie à dessiner en forêt.",
    },
    GuideRow {
        path: "[ScalabilityGroups] sg.ShadingQuality",
        value: "1",
        tag: "COMPÉTITIF",
        why: "Éclairage simplifié, contraste des skins accru.",
    },
    GuideRow {
        path: "[/Script/Engine.GameUserSettings] bUseVSync",
        value: "False",
        tag: "COMPÉTITIF",
        why: "Supprime la latence ajoutée par la synchronisation verticale.",
    },
    GuideRow {
        path: "[/Script/Engine.GameUserSettings] FrameRateLimit",
        value: "60.000000",
        tag: "OPTIMAL",
        why: "Plafond adapté au HD 5500 : évite la surchauffe du X250.",
    },
    GuideRow {
        path: "[/Script/Engine.GameUserSettings] bUseDynamicResolution",
        value: "0",
        tag: "OPTIMAL",
        why: "Résolution stable, pas de pompage d'échelle.",
    },
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolution_rewrites_only_known_keys() {
        let raw = "[/Script/Engine.GameUserSettings]\nResolutionSizeX=1920\nResolutionSizeY=1080\nbUseVSync=True\n[/Script/Engine.RendererSettings]\nResolutionSizeX=1\n";
        let out = set_resolution(raw, 1440, 1080);
        assert!(out.contains("ResolutionSizeX=1440"));
        assert!(out.contains("ResolutionSizeY=1080"));
        assert!(out.contains("LastUserConfirmedResolutionSizeX=1440"));
        assert!(out.contains("LastUserConfirmedResolutionSizeY=1080"));
        assert!(out.contains("FullscreenMode=0"));
        assert!(out.contains("bUseVSync=True"));
        // L'autre section n'est pas touchée.
        assert!(out.contains("[/Script/Engine.RendererSettings]\nResolutionSizeX=1"));
        assert!(out.ends_with('\n'));
    }

    #[test]
    fn resolution_adds_missing_section() {
        let out = set_resolution("[Core.System]\nPaths=..", 1600, 1080);
        assert!(out.contains("[/Script/Engine.GameUserSettings]"));
        assert!(out.contains("ResolutionSizeX=1600"));
        assert!(out.contains("[Core.System]"));
    }
}

//! Mises à jour depuis GitHub Releases : vérification, téléchargement, installation.
//!
//! Le dépôt peut être public (aucun jeton nécessaire) ou privé : dans ce cas
//! l'utilisateur renseigne dans PARAMETRES un jeton GitHub en lecture seule, qui
//! ne sert qu'à ces deux requêtes.
//!
//! Aucune donnée n'est écrite hors du répertoire temporaire avant que le
//! binaire téléchargé ne soit complet et vérifié (taille + en-tête exécutable).
//!
//! Installation :
//! - Windows : remplacement différé du binaire portable via un script `cmd`
//!   écrit sur disque (aucun échappement de ligne de commande), ou installeur
//!   NSIS silencieux quand le dossier d'installation est protégé (Program Files).
//! - Linux : remplacement du fichier réellement exécuté s'il est inscriptible ;
//!   sinon (paquet `.deb` dans `/usr/bin`) l'AppImage est posée dans le dossier
//!   de données de l'utilisateur — jamais d'écriture système sans élévation.
//!   Sans FUSE (Ubuntu 24.04), l'AppImage est relancée en mode extraction.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

use serde::Deserialize;

use crate::core::api::UA;

/// Dépôt de distribution des binaires.
pub const REPO: &str = "Artleboss2/Fortnite-optimizer";

#[derive(Debug, Clone)]
pub struct Asset {
    pub name: String,
    pub size: u64,
    /// URL API (`Accept: application/octet-stream`), valable en privé comme en public.
    pub url: String,
}

#[derive(Debug, Clone)]
pub struct Release {
    pub tag: String,
    pub page: String,
    pub notes: String,
    pub published_at: String,
    /// Binaire principal de la plateforme (portable, AppImage, `.deb`).
    pub asset: Option<Asset>,
    /// Installeur officiel de la release (NSIS sous Windows), s'il existe.
    /// Seul le remplacement Windows s'en sert ; la sélection Linux le laisse vide.
    #[cfg_attr(not(windows), allow(dead_code))]
    pub installer: Option<Asset>,
}

impl Release {
    /// Nom du fichier qui sera installé (vide si aucun binaire compatible).
    pub fn asset_name(&self) -> &str {
        self.asset.as_ref().map(|a| a.name.as_str()).unwrap_or("—")
    }

    /// Résumé lisible (logs, écran Paramètres).
    pub fn summary(&self) -> String {
        let first_note = self
            .notes
            .lines()
            .map(str::trim)
            .find(|line| !line.is_empty() && !line.starts_with('#'))
            .unwrap_or("");
        format!(
            "{} · {} · publiée le {} · {}{}",
            self.tag,
            self.asset_name(),
            self.published_at,
            self.page,
            if first_note.is_empty() {
                String::new()
            } else {
                format!(" · {first_note}")
            }
        )
    }

    pub fn asset_mb(&self) -> String {
        match &self.asset {
            Some(asset) => format!("{:.1} Mo", asset.size as f64 / 1_048_576.0),
            None => "—".into(),
        }
    }
}

#[derive(Deserialize)]
struct GithubRelease {
    tag_name: String,
    html_url: String,
    #[serde(default)]
    body: Option<String>,
    #[serde(default)]
    published_at: Option<String>,
    #[serde(default)]
    assets: Vec<GithubAsset>,
}

#[derive(Clone, Deserialize)]
struct GithubAsset {
    name: String,
    size: u64,
    url: String,
    browser_download_url: String,
}

impl GithubAsset {
    fn into_asset(self) -> Asset {
        // URL API : fonctionne aussi pour un dépôt privé (avec jeton).
        let url = if self.url.is_empty() {
            self.browser_download_url
        } else {
            self.url
        };
        Asset {
            name: self.name,
            size: self.size,
            url,
        }
    }
}

fn client() -> Result<reqwest::Client, String> {
    reqwest::Client::builder()
        .user_agent(UA)
        .timeout(Duration::from_secs(60))
        .connect_timeout(Duration::from_secs(10))
        .build()
        .map_err(|e| format!("client HTTP: {e}"))
}

/// Renvoie `Some(release)` si une version plus récente que `current` existe.
pub async fn check(current: &str) -> Result<Option<Release>, String> {
    let http = client()?;
    // Dépôt public : aucune authentification nécessaire.
    let request = http
        .get(format!(
            "https://api.github.com/repos/{REPO}/releases/latest"
        ))
        .header("Accept", "application/vnd.github+json");

    let response = request.send().await.map_err(|e| format!("réseau: {e}"))?;
    let status = response.status();

    if status == reqwest::StatusCode::NOT_FOUND {
        return Err(
            "release introuvable : dépôt privé ou aucune release publiée. \
             Renseigne un jeton GitHub en lecture dans PARAMETRES, ou rends le dépôt public."
                .into(),
        );
    }
    if !status.is_success() {
        return Err(format!("GitHub HTTP {}", status.as_u16()));
    }

    let release: GithubRelease = response.json().await.map_err(|e| format!("JSON: {e}"))?;
    if !is_newer(&release.tag_name, current) {
        return Ok(None);
    }

    let (asset, installer) = pick_assets(&release.assets);
    Ok(Some(Release {
        tag: release.tag_name,
        page: release.html_url,
        notes: release.body.unwrap_or_default(),
        published_at: release.published_at.unwrap_or_default(),
        asset: asset.cloned().map(GithubAsset::into_asset),
        installer: installer.cloned().map(GithubAsset::into_asset),
    }))
}

/// Choisit le binaire adapté à la plateforme courante, et l'installeur s'il
/// existe (Windows uniquement).
fn pick_assets(assets: &[GithubAsset]) -> (Option<&GithubAsset>, Option<&GithubAsset>) {
    let matches = |asset: &GithubAsset, suffix: &str| asset.name.ends_with(suffix);

    #[cfg(windows)]
    {
        let installer = assets
            .iter()
            .find(|a| matches(a, ".exe") && a.name.contains("setup"));
        // Binaire portable d'abord : remplacement direct, sans installeur.
        let portable = assets
            .iter()
            .find(|a| matches(a, ".exe") && !a.name.contains("setup"));
        (portable.or(installer), installer)
    }
    #[cfg(not(windows))]
    {
        let portable = assets
            .iter()
            .find(|a| matches(a, ".AppImage"))
            .or_else(|| assets.iter().find(|a| a.name.ends_with("-linux-x86_64")))
            .or_else(|| assets.iter().find(|a| matches(a, ".deb")));
        (portable, None)
    }
}

/// Télécharge un asset et vérifie qu'il ressemble à un exécutable complet.
async fn download(asset: &Asset) -> Result<Vec<u8>, String> {
    let http = client()?;
    let response = http
        .get(&asset.url)
        .header("Accept", "application/octet-stream")
        .send()
        .await
        .map_err(|e| format!("téléchargement: {e}"))?;
    let status = response.status();
    if !status.is_success() {
        return Err(format!("téléchargement HTTP {}", status.as_u16()));
    }
    let bytes = response
        .bytes()
        .await
        .map_err(|e| format!("lecture: {e}"))?;

    if bytes.len() < 1_000_000 {
        return Err(format!(
            "fichier suspect ({} octets) : téléchargement interrompu",
            bytes.len()
        ));
    }
    if !looks_executable(&bytes) {
        return Err("le fichier téléchargé n'est pas un exécutable valide".into());
    }
    Ok(bytes.to_vec())
}

/// Écrit le téléchargement dans le dossier temporaire, sous son nom d'origine.
fn stage(bytes: &[u8], name: &str) -> Result<PathBuf, String> {
    let dir = std::env::temp_dir().join("fort_core_update");
    fs::create_dir_all(&dir).map_err(|e| format!("dossier temporaire: {e}"))?;
    let path = dir.join(name);
    if path.exists() {
        let _ = fs::remove_file(&path);
    }
    fs::write(&path, bytes).map_err(|e| format!("écriture: {e}"))?;
    Ok(path)
}

/// Télécharge puis installe la release. En cas de succès, l'application doit
/// se fermer : le nouveau binaire (ou l'installeur) prend le relais.
pub async fn install(release: &Release) -> Result<String, String> {
    let asset = release
        .asset
        .as_ref()
        .ok_or_else(|| "aucun binaire compatible dans cette release".to_string())?;

    // Windows : dans un dossier protégé (Program Files), l'exécutable ne peut
    // pas être remplacé sans élévation. L'installeur officiel, lui, gère son
    // propre dossier : on le lance silencieusement et il reprend la main.
    #[cfg(windows)]
    if let Some(installer) = &release.installer {
        let current = std::env::current_exe().map_err(|e| format!("chemin exe: {e}"))?;
        let dir = current.parent().unwrap_or_else(|| Path::new("."));
        if !dir_writable(dir) {
            let bytes = download(installer).await?;
            let path = stage(&bytes, &installer.name)?;
            std::process::Command::new(&path)
                .arg("/S")
                .spawn()
                .map_err(|e| format!("lancement de l'installeur: {e}"))?;
            return Ok(format!(
                "installeur {} lancé dans un dossier protégé — fermeture de l'application",
                installer.name
            ));
        }
    }

    let bytes = download(asset).await?;
    let downloaded = stage(&bytes, &asset.name)?;
    apply(&downloaded, &asset.name)
}

/// ELF (Linux) ou PE (Windows).
fn looks_executable(bytes: &[u8]) -> bool {
    bytes.starts_with(b"\x7fELF") || bytes.starts_with(b"MZ")
}

/// Le dossier accepte-t-il une écriture ? (Program Files et `/usr/bin` non.)
fn dir_writable(dir: &Path) -> bool {
    let probe = dir.join(".fort_core_write_probe");
    let writable = fs::write(&probe, b"").is_ok();
    let _ = fs::remove_file(&probe);
    writable
}

#[cfg(unix)]
fn apply(downloaded: &Path, name: &str) -> Result<String, String> {
    use std::os::unix::fs::PermissionsExt;

    let is_appimage = name.ends_with(".AppImage");

    // Cible : le fichier réellement exécuté (AppImage via `$APPIMAGE`, binaire
    // autonome via `current_exe`), à condition qu'il soit inscriptible.
    let mut in_place = true;
    let target = match std::env::var_os("APPIMAGE").map(PathBuf::from) {
        Some(path) => path,
        None => {
            let current = std::env::current_exe()
                .map_err(|e| format!("chemin de l'exécutable: {e}"))?;
            let parent = current.parent().unwrap_or_else(|| Path::new("."));
            if dir_writable(parent) {
                current
            } else {
                // Installation système (`.deb` dans /usr/bin) : jamais d'écriture
                // sans élévation. L'AppImage va dans les données utilisateur.
                in_place = false;
                let dir = crate::core::config_manager::data_dir().join("updates");
                fs::create_dir_all(&dir)
                    .map_err(|e| format!("dossier des mises à jour: {e}"))?;
                dir.join(name)
            }
        }
    };

    let staged = target.with_extension("update");
    fs::copy(downloaded, &staged).map_err(|e| format!("copie: {e}"))?;
    let mut permissions = fs::metadata(&staged)
        .map_err(|e| format!("permissions: {e}"))?
        .permissions();
    permissions.set_mode(0o755);
    fs::set_permissions(&staged, permissions).map_err(|e| format!("permissions: {e}"))?;

    // Renommer par-dessus un binaire en cours d'exécution est autorisé sur Unix.
    fs::rename(&staged, &target).map_err(|e| format!("remplacement: {e}"))?;

    // Sans FUSE (Ubuntu 24.04, conteneurs), le runtime AppImage sait s'extraire
    // dans le dossier temporaire avant de démarrer : l'application revient.
    let mut command = std::process::Command::new(&target);
    if is_appimage && !fuse_available() {
        command.env("APPIMAGE_EXTRACT_AND_RUN", "1");
    }
    let _ = command.spawn();

    if in_place {
        Ok(format!("installé dans {} — redémarrage", target.display()))
    } else {
        Ok(format!(
            "installation système protégée : nouvelle version posée dans {} et lancée — redémarrage",
            target.display()
        ))
    }
}

/// Vrai si le montage FUSE est utilisable (périphérique + `fusermount[3]`).
#[cfg(unix)]
fn fuse_available() -> bool {
    if !Path::new("/dev/fuse").exists() {
        return false;
    }
    std::env::var_os("PATH")
        .map(|paths| {
            std::env::split_paths(&paths).any(|dir| {
                dir.join("fusermount").is_file() || dir.join("fusermount3").is_file()
            })
        })
        .unwrap_or(false)
}

#[cfg(windows)]
fn apply(downloaded: &Path, _name: &str) -> Result<String, String> {
    use std::os::windows::process::CommandExt;

    const CREATE_NO_WINDOW: u32 = 0x0800_0000;

    let current = std::env::current_exe().map_err(|e| format!("chemin exe: {e}"))?;
    let dir = current.parent().unwrap_or_else(|| Path::new("."));
    if !dir_writable(dir) {
        return Err(
            "dossier d'installation protégé : relance l'installeur de la release".into(),
        );
    }

    // Windows verrouille l'exécutable en cours : un script écrit sur disque
    // attend la fermeture, remplace le binaire puis relance. Un fichier évite
    // tout échappement de ligne de commande (les anciens guillemets imbriqués
    // passés à `cmd /C start` ne s'exécutaient pas).
    let old = current.with_extension("old.exe");
    let helper = downloaded.with_file_name("apply-update.cmd");
    let script = format!(
        "@echo off\r\n\
         setlocal\r\n\
         set /a tries=0\r\n\
         :wait\r\n\
         set /a tries+=1\r\n\
         if %tries% gtr 40 exit /b 1\r\n\
         timeout /t 1 /nobreak >NUL\r\n\
         if exist \"{current}\" move /Y \"{current}\" \"{old}\" >NUL 2>&1\r\n\
         move /Y \"{downloaded}\" \"{current}\" >NUL 2>&1\r\n\
         if errorlevel 1 goto wait\r\n\
         start \"\" \"{current}\"\r\n\
         exit /b 0\r\n",
        current = current.display(),
        old = old.display(),
        downloaded = downloaded.display(),
    );
    fs::write(&helper, script).map_err(|e| format!("script de mise à jour: {e}"))?;

    std::process::Command::new("cmd")
        .arg("/C")
        .arg(&helper)
        .creation_flags(CREATE_NO_WINDOW)
        .spawn()
        .map_err(|e| format!("script de mise à jour: {e}"))?;

    Ok("mise à jour planifiée — redémarrage automatique".into())
}

/// Comparaison semver tolérante : `v1.2.3` vs `1.2.3`.
pub fn is_newer(candidate: &str, current: &str) -> bool {
    let parse = |raw: &str| -> Vec<u32> {
        raw.trim_start_matches(['v', 'V'])
            .split(['.', '-', '+'])
            .take(3)
            .map(|part| part.parse::<u32>().unwrap_or(0))
            .collect()
    };
    let a = parse(candidate);
    let b = parse(current);
    for i in 0..3 {
        let av = a.get(i).copied().unwrap_or(0);
        let bv = b.get(i).copied().unwrap_or(0);
        if av != bv {
            return av > bv;
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::is_newer;

    #[test]
    fn compare_versions() {
        assert!(is_newer("v1.1.0", "1.0.0"));
        assert!(is_newer("1.0.10", "v1.0.9"));
        assert!(!is_newer("v1.0.0", "1.0.0"));
        assert!(!is_newer("v0.9.9", "1.0.0"));
    }
}

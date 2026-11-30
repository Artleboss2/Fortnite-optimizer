//! Mises à jour depuis GitHub Releases : vérification, téléchargement, installation.
//!
//! Le dépôt peut être public (aucun jeton nécessaire) ou privé : dans ce cas
//! l'utilisateur renseigne dans PARAMETRES un jeton GitHub en lecture seule, qui
//! ne sert qu'à ces deux requêtes.
//!
//! Aucune donnée n'est écrite hors du répertoire temporaire avant que le
//! binaire téléchargé ne soit complet et vérifié (taille + en-tête exécutable).

use std::fs;
use std::path::PathBuf;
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
    pub asset: Option<Asset>,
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
pub async fn check(current: &str, token: Option<String>) -> Result<Option<Release>, String> {
    let http = client()?;
    let mut request = http
        .get(format!(
            "https://api.github.com/repos/{REPO}/releases/latest"
        ))
        .header("Accept", "application/vnd.github+json");
    if let Some(token) = token.as_deref().filter(|t| !t.trim().is_empty()) {
        request = request.bearer_auth(token.trim());
    }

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

    let asset = pick_asset(&release.assets).cloned().map(GithubAsset::into_asset);
    Ok(Some(Release {
        tag: release.tag_name,
        page: release.html_url,
        notes: release.body.unwrap_or_default(),
        published_at: release.published_at.unwrap_or_default(),
        asset,
    }))
}

/// Choisit le binaire adapté à la plateforme courante.
fn pick_asset(assets: &[GithubAsset]) -> Option<&GithubAsset> {
    let matches = |asset: &GithubAsset, suffix: &str| asset.name.ends_with(suffix);

    #[cfg(windows)]
    {
        // Binaire portable d'abord : remplacement direct, sans installeur.
        assets
            .iter()
            .find(|a| matches(a, ".exe") && !a.name.contains("setup"))
            .or_else(|| assets.iter().find(|a| matches(a, "-setup.exe")))
    }
    #[cfg(not(windows))]
    {
        assets
            .iter()
            .find(|a| matches(a, ".AppImage"))
            .or_else(|| assets.iter().find(|a| a.name.ends_with("-linux-x86_64")))
            .or_else(|| assets.iter().find(|a| matches(a, ".deb")))
    }
}

/// Télécharge puis installe la release. En cas de succès, l'application doit
/// se fermer : le nouveau binaire (ou l'installeur) prend le relais.
pub async fn install(release: &Release, token: Option<String>) -> Result<String, String> {
    let asset = release
        .asset
        .as_ref()
        .ok_or_else(|| "aucun binaire compatible dans cette release".to_string())?;

    let http = client()?;
    let mut request = http
        .get(&asset.url)
        .header("Accept", "application/octet-stream");
    if let Some(token) = token.as_deref().filter(|t| !t.trim().is_empty()) {
        request = request.bearer_auth(token.trim());
    }

    let response = request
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

    let dir = std::env::temp_dir().join("fort_core_update");
    fs::create_dir_all(&dir).map_err(|e| format!("dossier temporaire: {e}"))?;
    let downloaded = dir.join(&asset.name);
    fs::write(&downloaded, &bytes).map_err(|e| format!("écriture: {e}"))?;

    apply(&downloaded, &asset.name)
}

/// ELF (Linux) ou PE (Windows).
fn looks_executable(bytes: &[u8]) -> bool {
    bytes.starts_with(b"\x7fELF") || bytes.starts_with(b"MZ")
}

#[cfg(unix)]
fn apply(downloaded: &PathBuf, _name: &str) -> Result<String, String> {
    use std::os::unix::fs::PermissionsExt;

    // AppImage : la variable APPIMAGE pointe le fichier réellement exécuté.
    let target = std::env::var_os("APPIMAGE")
        .map(PathBuf::from)
        .or_else(|| std::env::current_exe().ok())
        .ok_or_else(|| "chemin de l'exécutable introuvable".to_string())?;

    let staged = target.with_extension("update");
    fs::copy(downloaded, &staged).map_err(|e| format!("copie: {e}"))?;
    let mut permissions = fs::metadata(&staged)
        .map_err(|e| format!("permissions: {e}"))?
        .permissions();
    permissions.set_mode(0o755);
    fs::set_permissions(&staged, permissions).map_err(|e| format!("permissions: {e}"))?;

    // Renommer par-dessus un binaire en cours d'exécution est autorisé sur Unix.
    fs::rename(&staged, &target).map_err(|e| format!("remplacement: {e}"))?;

    let _ = std::process::Command::new(&target).spawn();
    Ok(format!(
        "installé dans {} — redémarrage",
        target.display()
    ))
}

#[cfg(windows)]
fn apply(downloaded: &PathBuf, name: &str) -> Result<String, String> {
    let current = std::env::current_exe().map_err(|e| format!("chemin exe: {e}"))?;

    if name.contains("setup") {
        std::process::Command::new(downloaded)
            .arg("/S")
            .spawn()
            .map_err(|e| format!("lancement de l'installeur: {e}"))?;
        return Ok("installeur NSIS lancé — fermeture de l'application".into());
    }

    // Remplacement différé : Windows verrouille l'exécutable en cours.
    let old = current.with_extension("old.exe");
    let script = format!(
        "/C timeout /t 2 /nobreak >NUL & move /Y \"{}\" \"{}\" >NUL & move /Y \"{}\" \"{}\" >NUL & start \"\" \"{}\"",
        current.display(),
        old.display(),
        downloaded.display(),
        current.display(),
        current.display()
    );
    std::process::Command::new("cmd")
        .args(["/C", "start", "", "/MIN", "cmd", &script])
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

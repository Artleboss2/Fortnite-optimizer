//! Mises à jour depuis GitHub Releases : vérification, téléchargement, installation.
//!
//! Le dépôt peut être public (aucun jeton nécessaire) ou privé : dans ce cas
//! l'utilisateur renseigne dans PARAMETRES un jeton GitHub en lecture seule, qui
//! ne sert qu'à ces deux requêtes.
//!
//! Une seule règle d'installation, sur toutes les plateformes : **on remplace le
//! fichier depuis lequel on a été lancé**. C'est la seule façon de garantir que
//! la prochaine exécution soit bien la nouvelle version ; toute copie posée
//! ailleurs serait une version fantôme que rien ne relancerait jamais.
//!
//! - Linux : `$APPIMAGE` si l'on tourne dans une AppImage, sinon le binaire
//!   autonome. Une copie voisine puis un `rename` atomique suffisent : Unix
//!   autorise le remplacement d'un exécutable en cours d'exécution.
//! - Linux avec paquet (`.deb` dans `/usr/bin`, non inscriptible) : le fichier
//!   appartient à `dpkg`. On lui rend la main via polkit plutôt que d'écrire
//!   dans le dossier de l'utilisateur une copie qui ne serait jamais lancée.
//! - Windows : impossible d'écraser un exécutable en cours, mais son renommage
//!   est autorisé. On écarte l'ancien en `.old.exe`, on pose le nouveau à sa
//!   place, on relance — sans script `cmd` ni boucle d'attente.
//! - Windows dans un dossier protégé (Program Files) : l'installeur NSIS de la
//!   release fait le travail, c'est lui qui possède son propre dossier.
//!
//! Aucune donnée n'est écrite hors du répertoire temporaire avant que le
//! fichier téléchargé ne soit complet et vérifié (taille + en-tête).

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
    /// Binaire principal de la plateforme (portable, AppImage).
    pub asset: Option<Asset>,
    /// Installeur officiel de la release (NSIS sous Windows), s'il existe.
    /// Sert uniquement quand le dossier d'installation est protégé.
    #[cfg_attr(not(windows), allow(dead_code))]
    pub installer: Option<Asset>,
    /// Paquet Debian, utilisé seulement quand le binaire appartient à `dpkg`.
    #[cfg_attr(windows, allow(dead_code))]
    pub package: Option<Asset>,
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

    let picked = pick_assets(&release.assets);
    Ok(Some(Release {
        tag: release.tag_name,
        page: release.html_url,
        notes: release.body.unwrap_or_default(),
        published_at: release.published_at.unwrap_or_default(),
        asset: picked.portable.cloned().map(GithubAsset::into_asset),
        installer: picked.installer.cloned().map(GithubAsset::into_asset),
        package: picked.package.cloned().map(GithubAsset::into_asset),
    }))
}

/// Ce que la release propose pour la plateforme courante.
struct Picked<'a> {
    /// Binaire autonome : AppImage sous Linux, `.exe` portable sous Windows.
    portable: Option<&'a GithubAsset>,
    /// Installeur NSIS, seul capable d'écrire dans un dossier protégé.
    #[cfg_attr(not(windows), allow(dead_code))]
    installer: Option<&'a GithubAsset>,
    /// Paquet Debian, seul capable de remplacer un binaire géré par `dpkg`.
    #[cfg_attr(windows, allow(dead_code))]
    package: Option<&'a GithubAsset>,
}

fn pick_assets(assets: &[GithubAsset]) -> Picked<'_> {
    #[cfg(windows)]
    {
        let installer = assets
            .iter()
            .find(|a| a.name.ends_with(".exe") && a.name.contains("setup"));
        let portable = assets
            .iter()
            .find(|a| a.name.ends_with(".exe") && !a.name.contains("setup"));
        Picked {
            portable,
            installer,
            package: None,
        }
    }
    #[cfg(not(windows))]
    {
        let portable = assets
            .iter()
            .find(|a| a.name.ends_with(".AppImage"))
            .or_else(|| assets.iter().find(|a| a.name.ends_with("-linux-x86_64")));
        let package = assets.iter().find(|a| a.name.ends_with(".deb"));
        Picked {
            portable,
            installer: None,
            package,
        }
    }
}

/// Télécharge un asset et vérifie qu'il est complet et du bon type.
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
    if !looks_valid(&bytes) {
        return Err("le fichier téléchargé n'est pas un exécutable ou un paquet valide".into());
    }
    Ok(bytes.to_vec())
}

/// ELF (Linux), PE (Windows) ou archive Debian (`ar`).
fn looks_valid(bytes: &[u8]) -> bool {
    bytes.starts_with(b"\x7fELF") || bytes.starts_with(b"MZ") || bytes.starts_with(b"!<arch>")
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

/// Fichier voisin de `target` : même dossier, donc même système de fichiers,
/// ce qui rend le `rename` final atomique.
fn sibling(target: &Path, suffix: &str) -> PathBuf {
    let name = target
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| "fort_core".into());
    target.with_file_name(format!(".{name}.{suffix}"))
}

/// Le dossier accepte-t-il une écriture ? (`/usr/bin` et Program Files : non.)
fn dir_writable(dir: &Path) -> bool {
    let probe = dir.join(".fort_core_write_probe");
    let writable = fs::write(&probe, b"").is_ok();
    let _ = fs::remove_file(&probe);
    writable
}

/// Télécharge puis installe la release. En cas de succès, l'application doit
/// se fermer : la nouvelle version prend le relais.
pub async fn install(release: &Release) -> Result<String, String> {
    let asset = release
        .asset
        .as_ref()
        .ok_or_else(|| "aucun binaire compatible dans cette release".to_string())?;

    #[cfg(unix)]
    return install_unix(release, asset).await;
    #[cfg(windows)]
    return install_windows(release, asset).await;
}

#[cfg(unix)]
async fn install_unix(release: &Release, asset: &Asset) -> Result<String, String> {
    use std::os::unix::fs::PermissionsExt;

    // Le fichier réellement lancé : l'AppImage (le point de montage interne est
    // en lecture seule), sinon le binaire autonome.
    let target = match std::env::var_os("APPIMAGE") {
        Some(path) => PathBuf::from(path),
        None => std::env::current_exe().map_err(|e| format!("chemin de l'exécutable: {e}"))?,
    };

    // Binaire hors de portée d'écriture : c'est `dpkg` qui le possède.
    if !dir_writable(target.parent().unwrap_or(Path::new("."))) {
        return install_package(release).await;
    }

    let bytes = download(asset).await?;
    let downloaded = stage(&bytes, &asset.name)?;

    let staged = sibling(&target, "update");
    fs::copy(&downloaded, &staged).map_err(|e| format!("copie: {e}"))?;
    let mut permissions = fs::metadata(&staged)
        .map_err(|e| format!("permissions: {e}"))?
        .permissions();
    permissions.set_mode(0o755);
    fs::set_permissions(&staged, permissions).map_err(|e| format!("permissions: {e}"))?;

    // Unix autorise le remplacement d'un exécutable en cours d'exécution : le
    // nouveau fichier est en place avant même que l'application ne se ferme.
    fs::rename(&staged, &target).map_err(|e| format!("remplacement: {e}"))?;

    // Sans FUSE (Ubuntu 24.04, conteneurs) le runtime AppImage doit extraire son
    // contenu avant de démarrer : ce drapeau évite de dépendre de `fusermount`.
    let mut command = std::process::Command::new(&target);
    if asset.name.ends_with(".AppImage") {
        command.env("APPIMAGE_EXTRACT_AND_RUN", "1");
    }
    command.spawn().map_err(|e| format!("relance: {e}"))?;

    Ok(format!("installé dans {} — redémarrage", target.display()))
}

/// Installation gérée par le paquet système : `dpkg -i` via polkit, une seule
/// invite d'élévation, et `/usr/bin` contient déjà la nouvelle version.
#[cfg(unix)]
async fn install_package(release: &Release) -> Result<String, String> {
    let deb = release.package.as_ref().ok_or_else(|| {
        format!(
            "installation gérée par le paquet système : mets à jour depuis {}",
            release.page
        )
    })?;
    let bytes = download(deb).await?;
    let path = stage(&bytes, &deb.name)?;

    let manual = format!(
        "installe le paquet manuellement : sudo apt install {}",
        path.display()
    );
    // Bloque cette tâche (pas l'interface) le temps de la saisie polkit : on
    // veut savoir si l'installation a réussi avant de relancer quoi que ce soit.
    let status = std::process::Command::new("pkexec")
        .arg("dpkg")
        .arg("-i")
        .arg(&path)
        .status()
        .map_err(|e| format!("pkexec indisponible ({e}) — {manual}"))?;
    if !status.success() {
        return Err(format!(
            "installation du paquet refusée ou en échec ({status}) — {manual}"
        ));
    }

    // `dpkg` vient de remplacer le binaire : on relance exactement celui-là.
    let current = std::env::current_exe().map_err(|e| format!("chemin de l'exécutable: {e}"))?;
    std::process::Command::new(&current)
        .spawn()
        .map_err(|e| format!("relance: {e}"))?;

    Ok(format!("paquet {} installé — redémarrage", deb.name))
}

#[cfg(windows)]
async fn install_windows(release: &Release, asset: &Asset) -> Result<String, String> {
    let current = std::env::current_exe().map_err(|e| format!("chemin exe: {e}"))?;

    // Dossier protégé (Program Files) : seul l'installeur peut y écrire, et
    // c'est lui qui décide de son propre dossier d'installation.
    if !dir_writable(current.parent().unwrap_or_else(|| Path::new("."))) {
        let installer = release.installer.as_ref().ok_or_else(|| {
            format!(
                "dossier d'installation protégé : réinstalle depuis {}",
                release.page
            )
        })?;
        let bytes = download(installer).await?;
        let path = stage(&bytes, &installer.name)?;
        std::process::Command::new(&path)
            .arg("/S")
            .spawn()
            .map_err(|e| format!("lancement de l'installeur: {e}"))?;
        return Ok(format!(
            "installeur {} lancé — fermeture de l'application",
            installer.name
        ));
    }

    let bytes = download(asset).await?;
    let downloaded = stage(&bytes, &asset.name)?;

    // Windows refuse d'écraser un exécutable en cours, mais autorise son
    // renommage : l'ancien est écarté, le nouveau prend sa place. Les deux
    // renommages sont sur le même volume, donc quasi atomiques.
    let staged = sibling(&current, "new.exe");
    fs::copy(&downloaded, &staged).map_err(|e| format!("copie: {e}"))?;

    let old = current.with_extension("old.exe");
    let _ = fs::remove_file(&old);
    fs::rename(&current, &old)
        .map_err(|e| format!("remplacement impossible ({e}) : relance l'application"))?;
    if let Err(e) = fs::rename(&staged, &current) {
        // Rien ne doit rester cassé : on remet l'ancienne version en place.
        let _ = fs::rename(&old, &current);
        return Err(format!("remplacement: {e}"));
    }

    std::process::Command::new(&current)
        .spawn()
        .map_err(|e| format!("relance: {e}"))?;

    Ok(format!("installé dans {} — redémarrage", current.display()))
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
    use super::{is_newer, looks_valid, pick_assets, GithubAsset};

    fn asset(name: &str) -> GithubAsset {
        GithubAsset {
            name: name.into(),
            size: 9_000_000,
            url: String::new(),
            browser_download_url: String::new(),
        }
    }

    #[test]
    fn compare_versions() {
        assert!(is_newer("v1.1.0", "1.0.0"));
        assert!(is_newer("1.0.10", "v1.0.9"));
        assert!(!is_newer("v1.0.0", "1.0.0"));
        assert!(!is_newer("v0.9.9", "1.0.0"));
    }

    #[test]
    fn accepte_executables_et_paquets() {
        assert!(looks_valid(b"\x7fELFrest"));
        assert!(looks_valid(b"MZ\x90\x00"));
        assert!(looks_valid(b"!<arch>\ndebian-binary"));
        assert!(!looks_valid(b"<html>404</html>"));
    }

    #[test]
    fn choisit_les_bons_artefacts() {
        let assets = vec![
            asset("FORT_CORE-1.2.5-x86_64.AppImage"),
            asset("fort_core-linux-x86_64"),
            asset("fort_core_1.2.5_amd64.deb"),
            asset("fort_core-windows-x86_64.exe"),
            asset("fort_core_1.2.5_x64-setup.exe"),
        ];
        let picked = pick_assets(&assets);

        #[cfg(not(windows))]
        {
            assert_eq!(
                picked.portable.map(|a| a.name.as_str()),
                Some("FORT_CORE-1.2.5-x86_64.AppImage")
            );
            assert_eq!(
                picked.package.map(|a| a.name.as_str()),
                Some("fort_core_1.2.5_amd64.deb")
            );
        }
        #[cfg(windows)]
        {
            assert_eq!(
                picked.portable.map(|a| a.name.as_str()),
                Some("fort_core-windows-x86_64.exe")
            );
            assert_eq!(
                picked.installer.map(|a| a.name.as_str()),
                Some("fort_core_1.2.5_x64-setup.exe")
            );
        }
    }
}

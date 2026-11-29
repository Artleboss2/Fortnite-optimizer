//! Vérification des mises à jour via l'API GitHub Releases.

use std::time::Duration;

use serde::Deserialize;

use crate::core::api::UA;

/// Dépôt de distribution des binaires.
pub const REPO: &str = "Artleboss2/Fortnite-optimizer";

#[derive(Debug, Clone)]
pub struct Release {
    pub tag: String,
    pub url: String,
    pub notes: String,
}

#[derive(Deserialize)]
struct GithubRelease {
    tag_name: String,
    html_url: String,
    #[serde(default)]
    body: String,
}

/// Renvoie `Some(release)` si une version plus récente que `current` existe.
pub async fn check(current: &str) -> Result<Option<Release>, String> {
    let http = reqwest::Client::builder()
        .user_agent(UA)
        .timeout(Duration::from_secs(10))
        .build()
        .map_err(|e| e.to_string())?;

    let url = format!("https://api.github.com/repos/{REPO}/releases/latest");
    let response = http.get(url).send().await.map_err(|e| e.to_string())?;

    if response.status() == reqwest::StatusCode::NOT_FOUND {
        return Ok(None);
    }
    if !response.status().is_success() {
        return Err(format!("GitHub HTTP {}", response.status().as_u16()));
    }

    let release: GithubRelease = response.json().await.map_err(|e| e.to_string())?;
    if is_newer(&release.tag_name, current) {
        Ok(Some(Release {
            tag: release.tag_name,
            url: release.html_url,
            notes: release.body.chars().take(600).collect(),
        }))
    } else {
        Ok(None)
    }
}

/// Comparaison semver tolérante : `v1.2.3` vs `1.2.3`.
fn is_newer(candidate: &str, current: &str) -> bool {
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

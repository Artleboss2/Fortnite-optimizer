//! Client réseau : statut Epic, boutique, profil joueur, actus, icônes.
//!
//! Toutes les requêtes passent par `reqwest` + `rustls` (aucun OpenSSL requis)
//! et sont appelées depuis des tâches iced/Tokio : jamais sur le thread UI.
//!
//! Sans clé `fortnite-api.com`, les endpoints qui l'exigent renvoient une
//! erreur explicite ; l'UI affiche alors un jeu de démonstration *marqué comme
//! tel*. Aucune donnée inventée n'est présentée comme réelle.

use std::time::{Duration, Instant};

use serde::Deserialize;

use crate::core::config_manager::AppSettings;

pub const UA: &str = concat!("FORT_CORE/", env!("CARGO_PKG_VERSION"));
const FORTNITE_API: &str = "https://fortnite-api.com";
const EPIC_STATUS: &str = "https://status.epicgames.com/api/v2";

/// Résultat d'appel + latence mesurée (ms) pour la page Console.
#[derive(Debug, Clone)]
pub struct Outcome<T> {
    pub result: Result<T, String>,
    pub ms: u128,
}

impl<T> Outcome<T> {
    pub fn ok(value: T, ms: u128) -> Self {
        Self {
            result: Ok(value),
            ms,
        }
    }

    pub fn err(message: String, ms: u128) -> Self {
        Self {
            result: Err(message),
            ms,
        }
    }
}

#[derive(Clone)]
pub struct ApiClient {
    http: reqwest::Client,
    key: Option<String>,
}

impl ApiClient {
    pub fn new(settings: &AppSettings) -> Self {
        let http = reqwest::Client::builder()
            .user_agent(UA)
            .timeout(Duration::from_secs(15))
            .connect_timeout(Duration::from_secs(8))
            .pool_max_idle_per_host(2)
            .build()
            .unwrap_or_default();

        Self {
            http,
            key: settings.api_key(),
        }
    }

    pub fn with_key(&self, key: Option<String>) -> Self {
        Self {
            http: self.http.clone(),
            key,
        }
    }

    async fn get_json<T: for<'de> Deserialize<'de>>(
        &self,
        url: &str,
        authenticated: bool,
    ) -> Result<T, String> {
        let mut req = self.http.get(url);
        if authenticated {
            let key = self
                .key
                .as_ref()
                .ok_or_else(|| "clé API fortnite-api absente".to_string())?;
            req = req.header("Authorization", key);
        }
        let response = req.send().await.map_err(|e| format!("réseau: {e}"))?;
        let status = response.status();
        let bytes = response.bytes().await.map_err(|e| format!("lecture: {e}"))?;
        if !status.is_success() {
            return Err(format!(
                "HTTP {} · {}",
                status.as_u16(),
                String::from_utf8_lossy(&bytes).chars().take(160).collect::<String>()
            ));
        }
        serde_json::from_slice(&bytes).map_err(|e| format!("JSON: {e}"))
    }

    /// Statut des services Epic (endpoint public, sans clé).
    pub async fn status(&self) -> Outcome<ServerStatus> {
        let started = Instant::now();
        let url = format!("{EPIC_STATUS}/status.json");
        let result = self.get_json::<StatusEnvelope>(&url, false).await;
        let ms = started.elapsed().as_millis();
        match result {
            Ok(env) => Outcome::ok(
                ServerStatus {
                    indicator: env.status.indicator,
                    summary: env.status.description,
                    components: Vec::new(),
                },
                ms,
            ),
            Err(e) => Outcome::err(e, ms),
        }
    }

    /// Composants détaillés (Fortnite, Epic Online Services, ...).
    pub async fn components(&self) -> Outcome<Vec<Component>> {
        let started = Instant::now();
        let url = format!("{EPIC_STATUS}/components.json");
        let result = self.get_json::<ComponentEnvelope>(&url, false).await;
        let ms = started.elapsed().as_millis();
        match result {
            Ok(env) => {
                let items: Vec<Component> = env
                    .components
                    .into_iter()
                    .filter(|c| c.group.unwrap_or_default() == false)
                    .take(12)
                    .collect();
                Outcome::ok(items, ms)
            }
            Err(e) => Outcome::err(e, ms),
        }
    }

    /// Boutique du jour, convertie en modèle d'UI.
    pub async fn shop(&self) -> Outcome<Shop> {
        let started = Instant::now();
        let url = format!("{FORTNITE_API}/v2/shop?language=fr");
        let result = self.get_json::<ShopEnvelope>(&url, true).await;
        let ms = started.elapsed().as_millis();
        match result {
            Ok(env) => match env.data {
                Some(data) => Outcome::ok(data.into_model(), ms),
                None => Outcome::err("réponse boutique vide".into(), ms),
            },
            Err(e) => Outcome::err(e, ms),
        }
    }

    /// Statistiques BR d'un pseudo Epic.
    pub async fn profile(&self, name: &str) -> Outcome<PlayerProfile> {
        let started = Instant::now();
        let encoded: String = name
            .trim()
            .chars()
            .map(|c| {
                if c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.') {
                    c.to_string()
                } else {
                    format!("%{:02X}", c as u32)
                }
            })
            .collect();
        let url = format!(
            "{FORTNITE_API}/v2/stats/br/v2?name={encoded}&accountType=epic&timeWindow=lifetime"
        );
        let result = self.get_json::<StatsEnvelope>(&url, true).await;
        let ms = started.elapsed().as_millis();
        match result {
            Ok(env) => match env.data {
                Some(data) => Outcome::ok(data.into_model(), ms),
                None => Outcome::err("profil introuvable".into(), ms),
            },
            Err(e) => Outcome::err(e, ms),
        }
    }

    /// Actus / notes de patch officielles.
    pub async fn news(&self) -> Outcome<Vec<NewsItem>> {
        let started = Instant::now();
        let url = format!("{FORTNITE_API}/v2/news/br?language=fr");
        let result = self.get_json::<NewsEnvelope>(&url, true).await;
        let ms = started.elapsed().as_millis();
        match result {
            Ok(env) => match env.data {
                Some(data) => {
                    let items = data
                        .motds
                        .into_iter()
                        .map(|m| NewsItem {
                            title: m.title,
                            body: m.body,
                            tag: "PATCH".into(),
                        })
                        .chain(data.messages.into_iter().map(|m| NewsItem {
                            title: m.title,
                            body: m.body,
                            tag: "INFO".into(),
                        }))
                        .take(10)
                        .collect();
                    Outcome::ok(items, ms)
                }
                None => Outcome::err("aucune actu".into(), ms),
            },
            Err(e) => Outcome::err(e, ms),
        }
    }

    /// Télécharge une icône et la convertit en PNG niveaux de gris 128px.
    ///
    /// Le décodage + redimensionnement est fait hors du thread UI
    /// (`spawn_blocking`) pour ne jamais bloquer le rendu.
    pub async fn grayscale_icon(&self, url: &str) -> Result<Vec<u8>, String> {
        let bytes = self
            .http
            .get(url)
            .send()
            .await
            .map_err(|e| format!("icône: {e}"))?
            .bytes()
            .await
            .map_err(|e| format!("icône: {e}"))?;

        let owned = bytes.to_vec();
        tokio::task::spawn_blocking(move || -> Result<Vec<u8>, String> {
            let img = image::load_from_memory(&owned).map_err(|e| format!("décodage: {e}"))?;
            let small = img
                .resize(128, 128, image::imageops::FilterType::Triangle)
                .grayscale();
            let mut out = Vec::with_capacity(8 * 1024);
            small
                .write_to(&mut std::io::Cursor::new(&mut out), image::ImageFormat::Png)
                .map_err(|e| format!("encodage: {e}"))?;
            Ok(out)
        })
        .await
        .map_err(|e| format!("tâche: {e}"))?
    }
}

// ---------------------------------------------------------------------------
// Modèles d'UI
// ---------------------------------------------------------------------------

#[derive(Debug, Clone)]
pub struct ServerStatus {
    pub indicator: String,
    pub summary: String,
    pub components: Vec<Component>,
}

impl ServerStatus {
    pub fn operational(&self) -> bool {
        self.indicator == "none" || self.indicator == "operational"
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct Component {
    pub name: String,
    pub status: String,
}

#[derive(Debug, Clone)]
pub struct ShopItem {
    pub name: String,
    pub kind: String,
    pub rarity: String,
    pub price: i64,
    pub regular: i64,
    pub icon_url: Option<String>,
}

#[derive(Debug, Clone)]
pub struct Shop {
    pub date: String,
    pub items: Vec<ShopItem>,
    pub demo: bool,
}

impl Shop {
    pub fn demo() -> Self {
        Self {
            date: "hors-ligne".into(),
            items: vec![
                demo_item("Skin démo — Sentinelle", "Outfit", "epic", 1500),
                demo_item("Pioche démo — Segments", "Pickaxe", "rare", 800),
                demo_item("Emote démo — Signal", "Emote", "uncommon", 500),
                demo_item("Sac démo — Module", "Back Bling", "rare", 700),
            ],
            demo: true,
        }
    }
}

fn demo_item(name: &str, kind: &str, rarity: &str, price: i64) -> ShopItem {
    ShopItem {
        name: name.into(),
        kind: kind.into(),
        rarity: rarity.into(),
        price,
        regular: price,
        icon_url: None,
    }
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct Overall {
    #[serde(rename = "kills")]
    pub kills: i64,
    pub deaths: i64,
    pub wins: i64,
    pub matches: i64,
    pub kd: f64,
    #[serde(rename = "winRate")]
    pub win_rate: f64,
    #[serde(rename = "minutesPlayed")]
    pub minutes_played: i64,
    #[serde(rename = "playersOutlived")]
    pub players_outlived: i64,
    pub score: i64,
    #[serde(rename = "killsPerMatch")]
    pub kills_per_match: f64,
    #[serde(rename = "top10")]
    pub top10: i64,
    #[serde(rename = "top25")]
    pub top25: i64,
}

#[derive(Debug, Clone)]
pub struct PlayerProfile {
    pub name: String,
    pub level: Option<i64>,
    pub lifetime: Overall,
    pub solo: Overall,
    pub duo: Overall,
    pub squad: Overall,
    pub demo: bool,
}

impl PlayerProfile {
    pub fn demo(name: &str) -> Self {
        let base = Overall {
            kills: 12_480,
            deaths: 9_870,
            wins: 214,
            matches: 3_420,
            kd: 1.26,
            win_rate: 6.3,
            minutes_played: 61_200,
            players_outlived: 38_540,
            score: 1_204_880,
            kills_per_match: 3.65,
            top10: 890,
            top25: 1_640,
        };
        Self {
            name: if name.trim().is_empty() {
                "DEMO".into()
            } else {
                name.trim().to_string()
            },
            level: Some(412),
            lifetime: base.clone(),
            solo: Overall {
                kills: 5_180,
                matches: 1_460,
                wins: 82,
                kd: 1.18,
                ..base.clone()
            },
            duo: Overall {
                kills: 3_640,
                matches: 940,
                wins: 61,
                kd: 1.31,
                ..base.clone()
            },
            squad: Overall {
                kills: 3_660,
                matches: 1_020,
                wins: 71,
                kd: 1.34,
                ..base
            },
            demo: true,
        }
    }

    pub fn hours(&self) -> f64 {
        self.lifetime.minutes_played as f64 / 60.0
    }
}

#[derive(Debug, Clone)]
pub struct NewsItem {
    pub title: String,
    pub body: String,
    pub tag: String,
}

/// Séries pour le graphique de saison : (label, valeur).
pub fn season_series(profile: &PlayerProfile) -> Vec<(String, f32)> {
    // Aucun endpoint public ne fournit l'historique saison par saison ;
    // on trace donc des paliers calculés depuis les stats de carrière,
    // clairement identifiés comme une projection.
    let mut out = Vec::with_capacity(8);
    let total = profile.lifetime.kills.max(1) as f32;
    for i in 0..8 {
        let step = (i + 1) as f32 / 8.0;
        let eased = step.powf(1.15);
        out.push((format!("S{}", 21 + i), total * eased / 8.0));
    }
    out
}

// ---------------------------------------------------------------------------
// Enveloppes JSON
// ---------------------------------------------------------------------------

#[derive(Deserialize)]
struct StatusEnvelope {
    status: StatusInner,
}

#[derive(Deserialize)]
struct StatusInner {
    indicator: String,
    description: String,
}

#[derive(Deserialize)]
struct ComponentEnvelope {
    #[serde(default)]
    components: Vec<ComponentRaw>,
}

#[derive(Deserialize)]
struct ComponentRaw {
    name: String,
    status: String,
    #[serde(default)]
    group: Option<bool>,
}

impl From<ComponentRaw> for Component {
    fn from(raw: ComponentRaw) -> Self {
        Component {
            name: raw.name,
            status: raw.status,
        }
    }
}

#[derive(Deserialize)]
struct ShopEnvelope {
    data: Option<ShopData>,
}

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct ShopData {
    date: Option<String>,
    entries: Vec<ShopEntry>,
}

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct ShopEntry {
    final_price: i64,
    regular_price: i64,
    br_items: Vec<ShopNamed>,
}

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct ShopNamed {
    name: String,
    images: ShopImages,
    rarity: ShopValue,
    r#type: ShopValue,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct ShopImages {
    icon: Option<String>,
}

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct ShopValue {
    value: String,
}

impl ShopData {
    fn into_model(self) -> Shop {
        let mut items = Vec::with_capacity(self.entries.len());
        for entry in self.entries {
            for item in entry.br_items {
                items.push(ShopItem {
                    name: item.name,
                    kind: item.r#type.value,
                    rarity: item.rarity.value,
                    price: entry.final_price,
                    regular: entry.regular_price,
                    icon_url: item.images.icon,
                });
            }
        }
        Shop {
            date: self.date.unwrap_or_else(|| "aujourd'hui".into()),
            items,
            demo: false,
        }
    }
}

#[derive(Deserialize)]
struct StatsEnvelope {
    data: Option<StatsData>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct StatsData {
    account: Option<Account>,
    battle_pass: Option<BattlePass>,
    stats: Option<StatsTree>,
}

#[derive(Deserialize)]
struct Account {
    name: String,
}

#[derive(Deserialize)]
struct BattlePass {
    level: Option<i64>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct StatsTree {
    all: StatsGroup,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct StatsGroup {
    overall: Overall,
    solo: Overall,
    duo: Overall,
    squad: Overall,
}

impl StatsData {
    fn into_model(self) -> PlayerProfile {
        let stats = self.stats.unwrap_or_default();
        PlayerProfile {
            name: self.account.map(|a| a.name).unwrap_or_else(|| "—".into()),
            level: self.battle_pass.and_then(|b| b.level),
            lifetime: stats.all.overall,
            solo: stats.all.solo,
            duo: stats.all.duo,
            squad: stats.all.squad,
            demo: false,
        }
    }
}

#[derive(Deserialize)]
struct NewsEnvelope {
    data: Option<NewsData>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct NewsData {
    motds: Vec<NewsRaw>,
    messages: Vec<NewsRaw>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct NewsRaw {
    title: String,
    body: String,
}

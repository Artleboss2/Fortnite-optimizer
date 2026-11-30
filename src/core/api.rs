//! Client réseau : statut Epic, boutique, profil joueur, actus, carte.
//!
//! - `status.epicgames.com` : public, sans clé.
//! - `fortnite-api.com` : boutique, actus, carte et statut fonctionnent sans
//!   clé ; seules les statistiques de joueur exigent une clé.
//! - La clé est lue d'abord dans `config.toml` (PARAMETRES), sinon dans le
//!   fichier versionné `assets/fortnite_api_key.txt` du dépôt.
//!
//! Aucune donnée inventée : en cas d'échec, l'erreur est remontée telle quelle
//! et l'UI affiche un état vide explicite.

use std::time::{Duration, Instant};

use serde::Deserialize;

use crate::core::config_manager::AppSettings;

pub const UA: &str = concat!("FORT_CORE/", env!("CARGO_PKG_VERSION"));
const FORTNITE_API: &str = "https://fortnite-api.com";
const EPIC_STATUS: &str = "https://status.epicgames.com/api/v2";

/// Clé partagée, versionnée avec le dépôt (voir `assets/fortnite_api_key.txt`).
pub const REPO_KEY: &str = include_str!("../../assets/fortnite_api_key.txt");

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

fn repo_key() -> Option<String> {
    let trimmed = REPO_KEY.trim();
    if trimmed.is_empty() {
        None
    } else {
        Some(trimmed.to_string())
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
            key: settings.api_key().or_else(repo_key),
        }
    }

    pub fn with_key(&self, key: Option<String>) -> Self {
        Self {
            http: self.http.clone(),
            key: key.or_else(repo_key),
        }
    }

    /// Une clé est-elle disponible (réglages ou dépôt) ?
    pub fn has_key(&self) -> bool {
        self.key.is_some()
    }

    async fn get_json<T: for<'de> Deserialize<'de>>(
        &self,
        url: &str,
        require_key: bool,
    ) -> Result<T, String> {
        let mut req = self.http.get(url);
        match &self.key {
            Some(key) => req = req.header("Authorization", key),
            None if require_key => return Err("clé API fortnite-api absente".to_string()),
            None => {}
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
    pub async fn status(self) -> Outcome<ServerStatus> {
        let started = Instant::now();
        let url = format!("{EPIC_STATUS}/status.json");
        let result = self.get_json::<StatusEnvelope>(&url, false).await;
        let ms = started.elapsed().as_millis();
        match result {
            Ok(env) => Outcome::ok(
                ServerStatus {
                    indicator: env.status.indicator,
                    summary: env.status.description,
                },
                ms,
            ),
            Err(e) => Outcome::err(e, ms),
        }
    }

    /// Composants détaillés (Fortnite, Epic Online Services, ...).
    pub async fn components(self) -> Outcome<Vec<Component>> {
        let started = Instant::now();
        let url = format!("{EPIC_STATUS}/components.json");
        let result = self.get_json::<ComponentEnvelope>(&url, false).await;
        let ms = started.elapsed().as_millis();
        match result {
            Ok(env) => {
                let items: Vec<Component> = env
                    .components
                    .into_iter()
                    .filter(|c| !c.group.unwrap_or(false))
                    .take(12)
                    .map(Component::from)
                    .collect();
                Outcome::ok(items, ms)
            }
            Err(e) => Outcome::err(e, ms),
        }
    }

    /// Boutique du jour (endpoint public).
    pub async fn shop(self) -> Outcome<Shop> {
        let started = Instant::now();
        let url = format!("{FORTNITE_API}/v2/shop?language=fr");
        let result = self.get_json::<ShopEnvelope>(&url, false).await;
        let ms = started.elapsed().as_millis();
        match result {
            Ok(env) => match env.data {
                Some(data) => Outcome::ok(data.into_model(), ms),
                None => Outcome::err("réponse boutique vide".into(), ms),
            },
            Err(e) => Outcome::err(e, ms),
        }
    }

    /// Statistiques BR d'un pseudo Epic (seul endpoint qui exige une clé).
    pub async fn profile(self, name: String) -> Outcome<PlayerProfile> {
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

    /// Actus / notes de patch officielles (endpoint public).
    pub async fn news(self) -> Outcome<Vec<NewsItem>> {
        let started = Instant::now();
        let url = format!("{FORTNITE_API}/v2/news/br?language=fr");
        let result = self.get_json::<NewsEnvelope>(&url, false).await;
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

    /// Carte officielle du chapitre courant + points d'intérêt (public).
    pub async fn game_map(self) -> Outcome<GameMap> {
        let started = Instant::now();
        let url = format!("{FORTNITE_API}/v1/map");
        let result = self.get_json::<MapEnvelope>(&url, false).await;
        let ms = started.elapsed().as_millis();
        match result {
            Ok(env) => match env.data {
                Some(data) => Outcome::ok(data.into_model(), ms),
                None => Outcome::err("carte vide".into(), ms),
            },
            Err(e) => Outcome::err(e, ms),
        }
    }

    /// Télécharge une image distante et la réencode en PNG borné à 900 px.
    ///
    /// Le décodage et le redimensionnement sont faits hors du thread UI
    /// (`spawn_blocking`) pour ne jamais bloquer le rendu.
    pub async fn fetch_png(self, url: String) -> Result<Vec<u8>, String> {
        let bytes = self
            .http
            .get(url.as_str())
            .send()
            .await
            .map_err(|e| format!("image: {e}"))?
            .bytes()
            .await
            .map_err(|e| format!("image: {e}"))?;

        let owned = bytes.to_vec();
        tokio::task::spawn_blocking(move || -> Result<Vec<u8>, String> {
            let img = image::load_from_memory(&owned).map_err(|e| format!("décodage: {e}"))?;
            let img = if img.width() > 900 || img.height() > 900 {
                img.resize(900, 900, image::imageops::FilterType::Triangle)
            } else {
                img
            };
            let mut out = Vec::with_capacity(512 * 1024);
            img.write_to(&mut std::io::Cursor::new(&mut out), image::ImageFormat::Png)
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
}

impl PlayerProfile {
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

/// Point d'intérêt de la carte, en coordonnées normalisées (0..1).
#[derive(Debug, Clone)]
pub struct MapPoi {
    pub name: String,
    pub x: f32,
    pub y: f32,
}

#[derive(Debug, Clone)]
pub struct GameMap {
    /// Image officielle sans libellés.
    pub image_url: Option<String>,
    pub pois: Vec<MapPoi>,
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

#[derive(Deserialize)]
struct MapEnvelope {
    data: Option<MapData>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct MapData {
    images: MapImages,
    pois: Vec<MapPoiRaw>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct MapImages {
    blank: Option<String>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct MapPoiRaw {
    name: String,
    location: MapLocation,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct MapLocation {
    x: f32,
    y: f32,
}

impl MapData {
    fn into_model(self) -> GameMap {
        GameMap {
            image_url: self.images.blank,
            pois: self.pois.into_iter().map(|poi| poi.into_model()).collect(),
        }
    }
}

impl MapPoiRaw {
    /// Projection des coordonnées monde vers l'image 2048 px de fortnite-api.
    ///
    /// Constantes calibrées sur les libellés de l'image officielle
    /// (`map_en.png`) : `x_img = 0.0067303·x + 972.78` et
    /// `y_img = 0.00649·y + 1019.14`, normalisées par 2048.
    fn into_model(self) -> MapPoi {
        const NX: f32 = 3.2863e-6;
        const OX: f32 = 0.47499;
        const NY: f32 = 3.1689e-6;
        const OY: f32 = 0.49763;
        MapPoi {
            name: self.name,
            x: (NX * self.location.x + OX).clamp(0.0, 1.0),
            y: (NY * self.location.y + OY).clamp(0.0, 1.0),
        }
    }
}

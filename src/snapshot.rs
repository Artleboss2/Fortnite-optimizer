//! Rendu hors écran des pages, pour contrôler la mise en page sur une machine
//! sans écran.
//!
//! Utilisation (développement uniquement) :
//!
//! ```text
//! cargo run --no-default-features --features snapshot -- --snapshot
//! ```
//!
//! Les PNG sont écrits dans `snapshots/`. Ce module n'existe pas dans le
//! binaire publié (feature `snapshot` désactivée par défaut).

use crate::app::{App, Page};
use crate::theme;
use iced::{Settings, Size};

pub fn run() -> iced::Result {
    let (app, _) = App::boot();
    let mut app = app;

    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .expect("runtime tokio");
    hydrate(&mut app, &runtime);

    let size = Size::new(1280.0, 800.0);
    let settings = || Settings {
        fonts: vec![
            include_bytes!("../assets/fonts/poppins-regular.ttf")
                .as_slice()
                .into(),
            include_bytes!("../assets/fonts/poppins-medium.ttf")
                .as_slice()
                .into(),
            include_bytes!("../assets/fonts/poppins-semibold.ttf")
                .as_slice()
                .into(),
            include_bytes!("../assets/fonts/fa-solid-900.ttf")
                .as_slice()
                .into(),
        ],
        default_font: theme::MONO,
        ..Settings::default()
    };

    let pages = [
        ("hub", Page::Dashboard),
        ("tracker", Page::Tracker),
        ("training", Page::Training),
        ("config", Page::Optimizer),
        ("carte", Page::Utilities),
        ("params", Page::Settings),
    ];

    for (name, page) in pages {
        app.page = page;
        shoot(&app, settings(), size, name);
    }

    // Carte zoomée sur un lieu, pour vérifier les repères et les étiquettes.
    app.page = Page::Utilities;
    app.map.zoom = 2.6;
    if let Some(poi) = app
        .map
        .map
        .as_ref()
        .and_then(|map| map.pois.first())
        .cloned()
    {
        app.map.center = iced::Point::new(poi.x, poi.y);
    }
    shoot(&app, settings(), size, "carte-zoom");

    println!("captures écrites dans snapshots/");
    std::process::exit(0);
}

fn shoot(app: &App, settings: Settings, size: Size, name: &str) {
    let mut ui = iced_test::Simulator::with_size(settings, size, app.view());
    let snapshot = ui.snapshot(&app.theme()).expect("capture");
    let path = format!("snapshots/{name}.png");
    snapshot.matches_image(&path).expect("écriture PNG");
}

/// Remplit l'application avec les données réelles (réseau), comme au démarrage.
fn hydrate(app: &mut App, runtime: &tokio::runtime::Runtime) {
    let api = app.shared.api.clone();

    if let Ok(status) = runtime.block_on(api.clone().status()).result {
        app.dashboard.status = Some(status);
    }
    if let Ok(components) = runtime.block_on(api.clone().components()).result {
        app.dashboard.components = components;
    }
    if let Ok(news) = runtime.block_on(api.clone().news()).result {
        app.dashboard.news = news;
    }

    if let Ok(shop) = runtime.block_on(api.clone().shop()).result {
        app.dashboard.icons = vec![None; shop.items.len()];
        for (index, item) in shop.items.iter().take(12).enumerate() {
            let Some(url) = item.icon_url.clone() else {
                continue;
            };
            let Ok(bytes) = runtime.block_on(api.clone().fetch_png(url, 256)) else {
                continue;
            };
            if let Ok(handle) = crate::ui::decode_image(bytes) {
                if let Some(slot) = app.dashboard.icons.get_mut(index) {
                    *slot = Some(handle);
                }
            }
        }
        app.dashboard.shop = Some(shop);
    }
    app.dashboard.updated_at = Some("snapshot".into());

    if let Ok(map) = runtime.block_on(api.clone().game_map()).result {
        let url = map.image_url.clone();
        app.map.map = Some(map);
        app.map.updated = Some("snapshot".into());
        if let Some(url) = url {
            if let Ok(bytes) = runtime.block_on(api.fetch_png(url, 1600)) {
                let _ = app.map.set_background(bytes);
            }
        }
    }

    if let Ok(profile) = runtime
        .block_on(app.shared.api.clone().profile("Ninja".to_string()))
        .result
    {
        app.tracker.profile = Some(profile);
    }
}

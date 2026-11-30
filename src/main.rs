//! FORT_CORE — poste de commandement Fortnite, monochrome et sobre.
//!
//! Contraintes de conception (ThinkPad X250, i5-5300U, 8 Go) :
//! - rendu strictement événementiel : aucune boucle de rendu au repos ;
//! - une seule tâche lourde à la fois, tout le réseau hors du thread UI ;
//! - polices et icônes embarquées dans le binaire, zéro fichier externe.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod core;
#[cfg(feature = "snapshot")]
mod snapshot;
mod theme;
mod ui;

fn main() -> iced::Result {
    // Rendu hors écran (développement seulement) : `--snapshot`.
    #[cfg(feature = "snapshot")]
    if std::env::args().skip(1).any(|arg| arg == "--snapshot") {
        return snapshot::run();
    }

    // Limite explicite du runtime Tokio : 2 workers pour 2 cœurs physiques.
    // (Tokio lit cette variable au démarrage du runtime.)
    if std::env::var_os("TOKIO_WORKER_THREADS").is_none() {
        std::env::set_var("TOKIO_WORKER_THREADS", "2");
    }

    app::run()
}

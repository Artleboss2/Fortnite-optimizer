//! Intégration des ressources natives.
//!
//! Windows : icône + métadonnées de version via `winres/fort_core.rc`.
//! Linux   : aucune ressource binaire à intégrer, le `.desktop` et l'icône
//!           sont posés par l'installeur (cargo-packager).
//!
//! `embed-resource` n'est compilé que pour une cible Windows, les builds Linux
//! ne paient donc aucun coût de compilation supplémentaire.

fn main() {
    println!("cargo:rerun-if-changed=assets/icons/app_icon.ico");
    println!("cargo:rerun-if-changed=winres/fort_core.rc");

    #[cfg(windows)]
    embed_resource::compile("winres/fort_core.rc", embed_resource::NONE);
}

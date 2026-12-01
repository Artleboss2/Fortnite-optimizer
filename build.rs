//! Intégration des ressources natives.
//!
//! Windows : icône + métadonnées de version, générées depuis la version de
//! `Cargo.toml` (`winres/fort_core.rc` sert de gabarit). Le numéro affiché
//! dans les propriétés du fichier ne peut donc plus rester figé sur une
//! ancienne version.
//! Linux   : aucune ressource binaire à intégrer, le `.desktop` et l'icône
//!           sont posés par l'installeur (cargo-packager).
//!
//! `embed-resource` n'est compilé que pour une cible Windows, les builds Linux
//! ne paient donc aucun coût de compilation supplémentaire.

fn main() {
    println!("cargo:rerun-if-changed=assets/icons/app_icon.ico");
    println!("cargo:rerun-if-changed=winres/fort_core.rc");
    println!("cargo:rerun-if-changed=build.rs");

    #[cfg(windows)]
    windows_resources();
}

/// Écrit le `.rc` final dans `OUT_DIR` avec la version du paquet, puis le
/// compile dans le binaire.
#[cfg(windows)]
fn windows_resources() {
    use std::env;
    use std::fs;
    use std::path::PathBuf;

    let version = env::var("CARGO_PKG_VERSION").unwrap_or_else(|_| "0.0.0".into());
    let parts: Vec<&str> = version.split(['.', '-', '+']).collect();
    let part = |index: usize| -> u32 {
        parts
            .get(index)
            .and_then(|value| value.parse::<u32>().ok())
            .unwrap_or(0)
    };
    let numeric = format!("{},{},{},0", part(0), part(1), part(2));
    let dotted = format!("{}.{}.{}.0", part(0), part(1), part(2));

    // Chemin absolu en barres obliques : rc.exe et windres l'acceptent, et un
    // antislash dans une chaîne .rc serait lu comme une séquence d'échappement.
    let icon = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap())
        .join("assets/icons/app_icon.ico")
        .display()
        .to_string()
        .replace('\\', "/");
    let template = fs::read_to_string("winres/fort_core.rc").expect("winres/fort_core.rc");
    let rc = template
        .replace("\"assets/icons/app_icon.ico\"", &format!("\"{icon}\""))
        .replace("@VERSION_NUMERIC@", &numeric)
        .replace("@VERSION_DOTTED@", &dotted);

    let out_dir = PathBuf::from(env::var("OUT_DIR").unwrap());
    let generated = out_dir.join("fort_core.rc");
    fs::write(&generated, rc).expect("écriture du rc généré");
    // Échec bruyant : une ressource non embarquée ne doit jamais passer inaperçue.
    if let Err(err) = embed_resource::compile(&generated, embed_resource::NONE).manifest_optional()
    {
        panic!("compilation des ressources Windows: {err}");
    }
}

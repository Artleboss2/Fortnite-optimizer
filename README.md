# FORT_CORE

Poste de commandement Fortnite pour Windows 10/11 et Linux : tracker, boutique,
statut des services Epic, gestion de `GameUserSettings.ini`, centre
d'entraînement et console système. Interface monochrome (noir absolu / blanc
pur), rendu strictement événementiel.

## Contraintes respectées

| Contrainte | Mise en œuvre |
| --- | --- |
| 0 % CPU au repos | Aucune animation, aucun `animation_frame`. Le rendu ne part que sur message (souris, clavier, réseau). |
| Souscriptions temporaires | Chronomètre de warm-up uniquement pendant le décompte ; échantillonnage mémoire uniquement sur la page Console. |
| RAM maîtrisée | Cache SQLite borné, journal en anneau (400 lignes), icônes redimensionnées en 128 px. |
| Séquençage réseau | Les appels du hub s'enchaînent : statut → composants → boutique → profil → actus → icônes (une par une). |
| Runtime limité | `TOKIO_WORKER_THREADS=2` imposé au démarrage. |
| Binaire minimal | `lto = "fat"`, `codegen-units = 1`, `strip = true`, `opt-level = "z"`, `panic = "abort"`. |
| Polices embarquées | Allo (400 + 600) et FontAwesome 6 Free Solid via `include_bytes!`. |

## Stack

- Rust 2021, iced 0.14 (backend `wgpu`), Tokio (2 workers), reqwest + rustls.
- Serde / serde_json / toml, SQLite `rusqlite` (bundled).
- Canvas iced pour le graphe de saison et la carte blueprint (aucun shader).

## Compilation

```bash
cargo build --release
cargo run --release
```

Prérequis Linux : pilotes Vulkan ou OpenGL, `libxkbcommon`, `libwayland`/X11.
Windows : MSVC Build Tools (ou toolchain GNU) ; aucune dépendance VC++ externe
n'est requise pour l'exécution.

## Installation depuis les releases

| Plateforme | Fichier | Commande |
| --- | --- | --- |
| Windows | `fort_core_<version>_x64-setup.exe` | double-clic (installeur NSIS) |
| Windows | `fort_core-windows-x86_64.exe` | portable, aucun installation |
| Debian / Ubuntu | `fort_core_<version>_amd64.deb` | `sudo apt install ./fort_core_<version>_amd64.deb` |
| Linux (AppImage) | `FORT_CORE-<version>-x86_64.AppImage` | `chmod +x` puis double-clic |

Une AppImage n'a jamais le droit d'exécution après un téléchargement : sans
`chmod +x`, le double-clic ne fait rien. Si FUSE n'est pas installé (Ubuntu
24.04 et suivantes), lancer l'AppImage avec `--appimage-extract-and-run`.

Le bouton PARAMETRES > MISES A JOUR > INSTALLER ET REDEMARRER utilise ces mêmes
fichiers : remplacement du binaire portable, installeur silencieux dans un
dossier protégé, AppImage relancée en mode extraction quand FUSE manque.

## Installeurs

```bash
# Linux : .deb + .AppImage
bash scripts/build.sh

# Windows : NSIS .exe + MSI
powershell -ExecutionPolicy Bypass -File scripts\build.ps1
```

- `packager.toml` : métadonnées, icônes, ressources, `before-packaging-command`.
- `winres/fort_core.rc` + `build.rs` : icône et version de l'exécutable Windows.
- `wix/main.wxs` : variante MSI via `cargo wix --nocapture` (raccourcis Bureau et
  Menu Démarrer, entrée Ajout/Suppression de programmes).

## Données locales

| Élément | Emplacement |
| --- | --- |
| Préférences | `%APPDATA%\fort_core\config.toml` / `~/.local/share/fort_core/config.toml` |
| Cache, journal, quêtes, notes | `fort_core.db` (SQLite) dans le même dossier |
| Backups INI (fichiers) | `fort_core/backups/*.ini` |

Aucune télémétrie. La clé API, si renseignée, reste dans `config.toml` et n'est
jamais journalisée.

## API

- Statut des services : `status.epicgames.com` (public, sans clé).
- Boutique, statistiques, actus : `fortnite-api.com`, clé personnelle requise
  (Paramètres → Compte). Sans clé, l'interface affiche un jeu de démonstration
  **marqué DEMO** ; aucune valeur n'est présentée comme réelle.

L'API publique expose des agrégats par mode, pas l'historique match par match :
l'onglet Historique affiche donc ces agrégats, sans inventer de lignes.

## Limites connues

- Le graphe de saison est une projection calculée depuis les stats de carrière
  (aucun endpoint public d'historique par saison).
- Les codes de maps créatives et les scores d'armes sont un référentiel local à
  vérifier en jeu.
- Le convertisseur de sensibilité utilise les constantes de yaw connues
  (approximation, à ajuster au ressenti).
- Compilation vérifiée par `cargo check` ; l'installeur doit être produit sur la
  plateforme cible (NSIS/MSI sous Windows, dpkg/AppImage sous Linux).

## Licences

Code : MIT. Police Allo : SIL Open Font License 1.1 (`assets/fonts/OFL-Allo.txt`).
FontAwesome Free : SIL OFL 1.1 / CC BY 4.0 / MIT.

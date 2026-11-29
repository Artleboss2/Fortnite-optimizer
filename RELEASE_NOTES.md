# FORT_CORE 1.0.0

Poste de commandement Fortnite, monochrome et strictement événementiel.

## Contenu

- **Hub central** : statut des services Epic, profil, boutique du jour, changelog.
- **Tracker** : recherche Epic, agrégats par mode, projection de saison (canvas), armes, comparateur 1v1, temps de jeu.
- **Entraînement** : timer de warm-up (souscription uniquement pendant le décompte), convertisseur de sensibilité (Valorant / CS2 / Apex → Fortnite), catalogue de maps, journal persistant.
- **Système & config** : lecture, diff, backup et restauration de `GameUserSettings.ini`, guide FPS.
- **Outils** : carte blueprint des spawns, checklist de quêtes, calculateur XP, notes locales.
- **Paramètres** : compte, clé API, thème inversé 0/1, chemins, raccourcis.
- **Console** : logs en direct, latence API, RAM du processus (échantillonnage uniquement sur la page).

## Technique

- Rust 2021, iced 0.14 (wgpu), Tokio limité à 2 workers, reqwest + rustls.
- SQLite local (rusqlite bundled), TOML pour les préférences.
- Polices Allo (400/600) et FontAwesome 6 Free Solid embarquées.
- `lto = "fat"`, `codegen-units = 1`, `strip = true`, `opt-level = "z"`, `panic = "abort"`.
- Rendu 100 % réactif : aucune animation, aucun flou. 0 % CPU au repos.

## Artefacts

| Fichier | Plateforme |
| --- | --- |
| `fort_core-linux-x86_64` | binaire Linux autonome |
| `*.deb`, `*.AppImage` | paquets Linux (si la génération aboutit) |
| `fort_core-windows-x86_64.exe` | binaire Windows autonome |
| `*-setup.exe` (NSIS) | installeur Windows (si la génération aboutit) |

## Notes

- Sans clé `fortnite-api.com` (Paramètres → Compte), la boutique, les stats et les actus affichent un jeu de démonstration **marqué DEMO**. Seul le statut Epic est public.
- L'API publique expose des agrégats par mode : l'historique n'invente aucune ligne.
- Codes de maps, scores d'armes et conversion de sensibilité = référentiel local à vérifier en jeu.
- Vérification effectuée en CI : `cargo build --release --locked`. Aucun test d'interface automatisé (fenêtre non exécutable sur runner headless).

## Licences

Code MIT · police Allo sous SIL OFL 1.1 · FontAwesome Free (OFL 1.1 / CC BY 4.0 / MIT).

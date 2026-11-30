# FORT_CORE 1.1.0

Mises à jour intégrées depuis GitHub Releases + nouvelle direction visuelle.

## Mises à jour automatiques

- **Vérification au démarrage** : `GET /repos/Artleboss2/Fortnite-optimizer/releases/latest`,
  comparaison semver tolérante (`v1.2.3` = `1.2.3`).
- **Téléchargement** de l'artefact adapté à la plateforme (AppImage ou binaire Linux,
  `.exe` portable Windows), avec contrôle de taille et d'en-tête exécutable (ELF / PE)
  avant toute écriture hors du dossier temporaire.
- **Installation** :
  - Linux : remplacement atomique du binaire courant (ou du fichier `$APPIMAGE`),
    permissions `0755`, relance immédiate du nouveau binaire.
  - Windows : remplacement différé puis relance automatique (l'exécutable en cours
    est verrouillé par le système) ; un installeur NSIS est lancé en `/S` si c'est
    l'artefact retenu.
- **Interface** : bouton `VERIFIER LES MISES A JOUR` et `INSTALLER ET REDEMARRER`
  dans PARAMETRES → MISES A JOUR, état détaillé (version disponible, artefact, taille,
  date de publication) et bannière au lancement.
- **Dépôt privé** : un jeton GitHub en lecture seule (PARAMETRES → COMPTE) débloque
  la lecture des releases. Un dépôt public n'en a pas besoin.

## Interface

- Thème arrondi : surfaces anthracite, rayons 10/12/16, contour 1px, accent vert
  réservé aux actions et aux états actifs.
- Typographie Poppins (400/500/600) à la place d'Allo, interligne constant.
- Jauges en aplats arrondis à la place des barres ASCII.

## Notes

- Sans clé `fortnite-api.com`, la boutique et les actus restent en démonstration
  marquée DEMO (le passage complet aux endpoints publics est en cours).
- Aucun test d'interface automatisé : la fenêtre n'est pas exécutable sur un runner
  headless. Vérification CI : `cargo build --release --locked` + `cargo test`.

## Licences

Code MIT · police Poppins sous SIL OFL 1.1 · FontAwesome Free (OFL 1.1 / CC BY 4.0 / MIT).

# FORT_CORE 1.2.1

Refonte visuelle « Warm Obsidian Glass », nouveau logo, APIs publiques et carte réelle.

Correctif de packaging : les artefacts portent désormais la version réelle (AppImage et
.deb en 1.2.1), et la licence embarquée est celle de Poppins.

## Identité

- **Nouveau logo** : bouclier traversé d'une flèche, blanc sur carré arrondi corail.
  Décliné en icônes 16/32/48/64/128/256, `.ico` Windows, icône de fenêtre et
  marque dans l'en-tête (`scripts/make-icons.py` régénère tout depuis
  `assets/icons/_logo_source.jpg`).

## Interface

- Palette « Warm Obsidian Glass » : fond `#161514`, surfaces chaudes superposées,
  accent corail `#FF5A2C`, texte `#F7F6F5`, bordures translucides, ombres statiques.
- Arrondis généreux : cartes 22 px, contrôles 12 px, boutons et champs en pilule.
- **Navigation en haut** (logo + pilules HUB / TRACKER / TRAIN / CONFIG / CARTE /
  PARAM / LOGS) à la place de la barre latérale : toute la largeur revient au contenu.
- Libellés de boutons centrés dans une hauteur fixe : la zone cliquable et le texte
  ne peuvent plus se décaler.
- Pastilles d'état colorées (vert / ambre / rouge), jauges arrondies.

## APIs

- **Boutique, actus, carte et statut Epic fonctionnent sans clé** (`fortnite-api.com`
  endpoints publics + `status.epicgames.com`).
- **Clé lue depuis le dépôt** : `assets/fortnite_api_key.txt` est embarqué dans le
  binaire et sert de clé par défaut. Une clé saisie dans PARAMETRES la remplace.
  La clé débloque les statistiques de joueur (`/v2/stats/br/v2`).
- **Carte officielle toujours affichée** : image `map.png` de fortnite-api chargée au
  démarrage, points d'intérêt projetés sur l'image (constantes calibrées sur l'image
  officielle) et légende numérotée. Présente dans le hub et dans la boîte à outils.

## Données honnêtes

- Suppression de la boutique de démonstration, du profil de démonstration et de la
  « projection de saison » : aucune valeur inventée n'est plus affichée.
- En cas d'échec réseau, le message d'erreur de l'API est affiché tel quel, avec un
  état vide explicite.
- Le graphique de saison est remplacé par les K/D réels par mode.

## Mises à jour

- Inchangées : vérification des releases GitHub, téléchargement de l'artefact adapté,
  installation et relance automatique (Linux AppImage/binaire, Windows portable/NSIS).

## Vérifications

- `cargo check` : 0 erreur, 0 warning.
- `cargo test` : test de comparaison de versions OK.
- Rendu graphique non vérifié ici : la machine de build n'a ni Vulkan ni serveur X,
  la fenêtre ne peut donc pas être ouverte en mode headless.

## Licences

Code MIT · police Poppins sous SIL OFL 1.1 · FontAwesome Free (OFL 1.1 / CC BY 4.0 / MIT).

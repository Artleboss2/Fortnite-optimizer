# FORT_CORE 1.2.2

Correction de la carte, de la boutique et de la page CONFIG : carte navigable,
boutique complète, pseudo enregistrable et résolution stretched.

## Carte

- **Navigation et zoom** : molette pour zoomer (ancré sous le curseur), glisser
  pour déplacer, boutons `−` / `+` / `RESET` dans le panneau.
- **Noms des lieux** affichés à côté des repères dès que la carte est assez
  grande, plus une légende à quatre colonnes qui ne déborde plus du panneau.
- **Dessin borné au cadre** (`with_clip`) : les repères ne peuvent plus déborder
  sur les autres panneaux de l'application.
- Repères proportionnels à la taille de la carte (plus de gros pâtés sur les
  vignettes du hub).
- Hauteurs des panneaux recalculées pour que la carte et sa légende tiennent
  exactement dans leur bloc.

## Boutique

- **Toute la boutique du jour** est affichée (plus de limite à 8 articles), avec
  la date et le nombre d'articles dans l'en-tête.
- Vignettes chargées une par une, redimensionnées à 256 px : mémoire contenue.

## Interface

- **Enregistrement du pseudo** : bouton « ENREGISTRER LE PSEUDO » directement à
  côté du champ dans PARAMETRES (écrit `config.toml` et relance la synchro).
- **Partie LOGS supprimée** (page, raccourci et code associés).
- **Champs clé API et jeton GitHub supprimés** : la clé est celle du dépôt
  public, les mises à jour lisent le dépôt public sans authentification.
- **Calculateur XP** : pavé numérique pleine largeur, chaque touche occupe sa
  part du panneau ; il n'y a plus de vide à droite.
- Largeurs fixes remplacées par des portions dans le diff et le guide de config :
  plus de lignes coupées sur les petites fenêtres.

## CONFIG / Stretched res

- Nouvelle section **RESOLUTION & STRETCH** : `NORMALE 1920×1080`, puis
  `STRETCH 1728×1080`, `1600×1080`, `1440×1080` et `1280×960`.
- Chaque choix écrit `ResolutionSizeX/Y` et
  `LastUserConfirmedResolutionSizeX/Y` dans `GameUserSettings.ini`, force le
  plein écran exclusif (`FullscreenMode=0`) et crée un backup avant modification.
- Relancer Fortnite pour appliquer.

## Vérifications

- `cargo check` : 0 erreur, 0 warning.
- `cargo test` : comparaison de versions + réécriture de résolution (clés
  remplacées, sections et autres lignes conservées).
- Rendu graphique non vérifié ici : la machine de build n'a ni Vulkan ni serveur
  X, la fenêtre ne peut pas être ouverte en mode headless.

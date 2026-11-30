## FORT_CORE 1.2.3 — carte et mise en page corrigées

Cette version s'attaque aux bugs d'affichage signalés : la carte qui débordait
sur les autres panneaux, le « décalage » général et les panneaux qui ne
remplissaient pas leur place.

### Carte

- **Plus aucun débordement** : le fond de carte est découpé à la taille exacte
  du cadre avant affichage. Il ne peut plus se dessiner par-dessus les autres
  panneaux, ni au-dessus, ni en dessous.
- **La carte remplit tout l'espace disponible** (hub, boîte à outils) au lieu
  d'être une vignette carrée entourée de vide.
- Navigation : glisser pour déplacer, molette pour zoomer sous le curseur,
  boutons `−` `+` `RESET`, zoom 1× à 8×.
- Noms des points d'intérêt sur la carte, sans chevauchement, avec bascule
  `NOMS ON / NOMS OFF` ; légende numérotée complète en quatre colonnes.

### Mise en page

- Hub : statut des serveurs lisible en entier (plus de pastilles coupées), la
  boutique du jour reste entièrement accessible.
- Boîte à outils : la carte occupe toute la hauteur ; quêtes, calculateur et
  notes passent dans une colonne défilante à droite ; pavé numérique pleine
  largeur.
- Tracker : en-têtes de tableau alignés sur les colonnes de valeurs.
- Config : guide des réglages aéré, lignes qui ne se chevauchent plus.

### Fiabilité

- Les images (fond de carte, vignettes de boutique, logo) sont décodées hors du
  thread d'interface et envoyées en textures RGBA : plus de vignette vide ni de
  première frame sans image.
- Nouvel outil de capture hors écran (`--features snapshot`, commande
  `--snapshot`) qui rend chaque page en PNG pour contrôler la mise en page sur
  une machine sans écran.

### Vérifications

- `cargo check` : aucune erreur, aucun avertissement.
- `cargo test` : 5 tests réussis (résolution INI, comparaison de versions,
  cadrage de la carte).
- Les six pages ont été rendues hors écran en 1280 × 800 (hub, tracker,
  entraînement, config, carte, paramètres) ainsi qu'une vue de carte zoomée.
  Le rendu final sur GPU n'a pas pu être observé dans l'environnement de
  compilation.

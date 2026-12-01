## FORT_CORE 1.2.4 — correctifs de stabilité et de réactivité

Cette version corrige les bugs de comportement signalés : réponses réseau
périmées, hub qui restait bloqué, clics perdus dans l'en-tête et saccades de
saisie.

### Affichage et interaction

- **En-tête** : seul l'espace vide déplace la fenêtre. Un clic sur la
  navigation ou sur réduire/agrandir/fermer ne peut plus lancer un déplacement
  de fenêtre et perdre le clic.
- Carte, boutique et vignettes restent découpées à la taille exacte de leur
  cadre (correctif 1.2.3 conservé) : aucun débordement, aucune image décalée.

### Réseau et état

- **Hub bloqué** : la synchronisation statut → composants → boutique → profil
  → actus ne peut plus s'arrêter en cours de route quand aucun pseudo Epic
  n'est renseigné. Profil et actus sont chargés en parallèle, l'état
  « SYNCHRONISATION… » se termine toujours.
- **Aucune réponse périmée** : hub (statut, boutique, vignettes), carte
  (points d'intérêt et fond) et tracker (recherche, comparateur) portent une
  génération. Une réponse d'un cycle précédent est ignorée au lieu d'écraser
  les données courantes (plus de fond de carte d'une carte précédente sous de
  nouveaux repères).
- **Pseudo accentué** : l'encodage UTF-8 de l'URL de statistiques est correct
  (`%C3%A9` et non `%E9`) ; les pseudos non ASCII ne sont plus rejetés.

### Réactivité

- Décodage des images (fond de carte, vignettes) hors du runtime réseau : plus
  de worker Tokio immobilisé, donc plus de gel de chargement.
- Notes et journal d'entraînement : une seule écriture SQLite 500 ms après la
  dernière frappe, au lieu d'une écriture par caractère.

### Vérifications

- `cargo check --all-targets` : aucune erreur, aucun avertissement.
- `cargo test` : 5 tests réussis (résolution INI, comparaison de versions,
  cadrage de la carte).
- Les six pages ont été rendues hors écran en 1280 × 800, plus une vue de carte
  zoomée ; l'en-tête et le cadrage de la carte ont été contrôlés sur capture.
- Binaires Linux (AppImage, `.deb`, exécutable) et Windows (portable, setup)
  contrôlés après compilation : format, version 1.2.4 et fonctionnalités
  attendues présentes.

## FORT_CORE 1.2.5 — clics réalignés sous Windows et installation réparée

Cette version corrige le décalage entre le dessin et les zones cliquables sous
Windows, et répare l'installation depuis les releases (paquet Debian, AppImage
et bouton d'installation intégré).

### Fenêtre et interaction (Windows)

- **Décalage corrigé** : la fenêtre sans décorations gardait une zone non
  cliente sous Windows, ce qui dessinait l'interface quelques pixels plus bas et
  à droite des zones de clic (il fallait viser au-dessus d'un bouton). Le
  réglage `undecorated_shadow` étend désormais la zone cliente à toute la
  fenêtre : le dessin et les clics coïncident. Seul effet de bord connu : un
  liseré de 1 px en haut de la fenêtre.
- Un test dédié vérifie ce réglage sur un vrai runner Windows (voir plus bas) :
  il ne peut plus être retiré par inadvertance.

### Installation depuis les releases

- **Paquet Debian** : le paquet ne déclarait aucune dépendance ; `dpkg -i`
  réussissait puis l'application ne démarrait pas faute de `libxkbcommon`,
  `libwayland`, X11 ou Vulkan. Les `Depends` et `Recommends` sont maintenant
  déclarés : `sudo apt install ./fort_core_1.2.5_amd64.deb` installe ce qu'il
  faut.
- **AppImage** : le fichier est livré exécutable, et le cas « pas de FUSE »
  (Ubuntu 24.04 et suivantes) est couvert : `--appimage-extract-and-run`
  documenté, et utilisé automatiquement par la mise à jour intégrée.
- **Bouton INSTALLER ET REDEMARRER** : il n'écrase plus le binaire système.
  - Linux : remplacement du fichier réellement exécuté s'il est inscriptible ;
    pour une installation `.deb` (donc `/usr/bin`, protégé), la nouvelle
    AppImage est posée dans `~/.local/share/fort_core/updates` et lancée, sans
    élévation de privilèges.
  - Windows : le remplacement différé passe par un script écrit sur disque
    (l'ancienne ligne de commande imbriquée ne s'exécutait pas). Dans un dossier
    protégé, l'installeur NSIS officiel est lancé en silencieux.

### Chaîne de release

- La release n'est créée qu'après les vérifications Linux **et** Windows : les
  deux jobs déposent leurs artefacts, un troisième job les retélécharge, les
  revalide, puis publie. Plus aucun brouillon n'est créé, donc plus de
  brouillon orphelin quand un contrôle échoue.
- Nouvelle CI (`ci.yml`) : compilation de toutes les cibles et tests sur Linux
  et sur un runner Windows natif, plus compilation release Windows. C'est la
  CI qui valide le correctif de décalage.

### Vérifications

- `cargo check --all-targets --locked` : aucune erreur, aucun avertissement.
- `cargo test` : 5 tests Linux réussis (le test Windows du réglage
  `undecorated_shadow` est compilé et exécuté par la CI Windows).
- Paquet Debian construit localement puis contrôlé : champs `Depends` et
  `Recommends` présents, binaire identique au binaire autonome.
- `scripts/verify-artifacts.sh` vérifie en plus que l'AppImage est exécutable.
- Le rendu Windows réel et les clics n'ont pas pu être observés dans
  l'environnement de développement (pas de bureau Windows) : le réglage est
  compilé, testé et embarqué, la vérification visuelle reste à faire au premier
  lancement.

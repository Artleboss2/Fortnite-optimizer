## FORT_CORE 1.2.6 — la mise à jour remplace enfin le bon binaire

Cette version corrige le bouton **INSTALLER ET REDÉMARRER** : après une mise à
jour, c'était toujours l'ancienne version qui se relançait, en particulier pour
une installation par paquet Debian.

### Cause

L'installateur déposait la nouvelle version dans
`~/.local/share/fort_core/updates/` au lieu de remplacer le binaire réellement
lancé. Rien ne relance ce fichier : au démarrage suivant, l'ancien binaire de
`/usr/bin` (ou l'AppImage d'origine) repartait, et la mise à jour semblait
n'avoir servi à rien. Le chemin Windows, jamais exécuté pour de vrai, empilait
en plus un script `.cmd` et une boucle `timeout` qui ne fonctionne pas sans
console.

### Nouvelle règle, unique

- **Une seule cible : le fichier depuis lequel on a été lancé.** Une copie
  ailleurs n'est jamais relancée, donc il n'y en a plus.
- **Linux, binaire inscriptible (AppImage ou portable)** : copie voisine puis
  `rename` atomique par-dessus l'exécutable en cours (autorisé sous Unix) ;
  l'AppImage est relancée avec `APPIMAGE_EXTRACT_AND_RUN=1`, ce qui couvre les
  systèmes sans FUSE. La sonde `/dev/fuse` et `fusermount` disparaissent.
- **Linux, paquet Debian** (`/usr/bin`, protégé) : le `.deb` téléchargé est
  installé par `pkexec dpkg -i`, c'est-à-dire par le propriétaire légitime du
  fichier, sans script intermédiaire. Sans polkit, le message d'erreur donne la
  commande exacte à lancer (`sudo apt install <chemin du .deb>`).
- **Windows** : l'exécutable en cours est renommé en `*.old.exe` (autorisé par
  Windows), le nouveau prend sa place, et l'ancien nom est restauré si la
  seconde étape échoue. L'installeur NSIS silencieux n'est utilisé que si le
  dossier est protégé. Le script `.cmd` et la boucle `timeout` sont supprimés.

### Vérifications

- `cargo check --all-targets --locked` et `cargo test --locked` sous Linux.
- Compilation et tests de la cible Windows (`x86_64-pc-windows-gnu`) : le
  chemin Windows compile, y compris ses tests.
- La chaîne de release refuse de publier avant que les contrôles Linux **et**
  Windows aient réussi : version du binaire et du paquet, contenu du `.deb`,
  AppImage exécutable et identique au binaire, ressources de version des
exécutables Windows.

### Important pour les installations Debian

L'installateur défectueux est celui de la 1.2.5 : une installation en 1.2.5 ne
peut pas se corriger elle-même. Installez cette 1.2.6 une dernière fois à la
main (`sudo apt install ./fort_core_1.2.6_amd64.deb`) ; ensuite, les mises à
jour suivantes se feront depuis l'application.

---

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

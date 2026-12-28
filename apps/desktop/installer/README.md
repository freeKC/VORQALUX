# Installateur Windows de VORQALUX

Ligne de backlog IND-I2-14. Windows se distribue par un installateur (`setup .exe`) publié dans
les Releases GitHub, pas par le Microsoft Store (décision du propriétaire du 2026-12-16).

Fichiers :

- `vorqalux.iss` : script Inno Setup (6.5 ou plus récent), qui ne se compile pas seul ;
- `LICENSE.txt` : texte officiel de la licence Apache 2.0, sans modification (SHA-256
  `cfc7749b96f63bd31c3c42b5c471bf756814053e847c10f3eb003417bc523d30`) ;
- `NOTICE.txt` : « Copyright 2026 APROGSYS » ;
- `tools/build-windows-setup.sh` : fabrication en deux temps.

## Fabriquer

Prérequis : l'outillage Rust du dépôt (`source tools/env.sh`), Python 3.11 et Inno Setup 6.5 ou
plus récent. Tout se fait hors ligne.

```sh
bash tools/build-windows-setup.sh --exe
```

construit `vorqalux.exe` (release, `-j 2` par défaut, commit noté dans le binaire) et remplit un
dossier de préparation hors du dépôt, par défaut `$CARGO_TARGET_DIR/windows-setup/preparation-<version>` :
`vorqalux.exe`, `LICENSE.txt`, `NOTICE.txt`, `THIRD_PARTY_NOTICES.txt` (régénéré par
`tools/third_party_notices.py` sur le `Cargo.lock` courant), `COPYRIGHT-library.html` (avis de la
bibliothèque standard de Rust, pris dans la chaîne qui construit), `vorqalux.ico` (icône de
l'installateur, produite par `apps/desktop/build.rs`) et `preparation.txt` (version, commit,
SHA-256 de l'exécutable avant signature). Le script s'arrête si l'exécutable contient un chemin du
poste de construction.
L'outil des notices traite aussi l'application pour Linux : sur un poste neuf, ou après un changement
du `Cargo.lock`, lancer d'abord `cargo fetch` (toutes cibles), sinon il s'arrête faute des crates.

```sh
bash tools/build-windows-setup.sh --setup <dossier de préparation>
```

lance ISCC sur ce dossier et écrit `vorqalux-<version>-windows-x64-setup.exe` à côté du dossier de
préparation (`--sortie DOSSIER` pour un autre endroit), puis affiche sa taille et son SHA-256. La
version est celle du paquet `vorqalux-desktop` (`cargo metadata`) ; `--setup` refuse un dossier
préparé pour une autre version. ISCC est cherché dans la variable `ISCC`, puis dans le `PATH`,
puis dans le dossier d'installation standard d'Inno Setup 6.

Si l'antivirus met en quarantaine un exécutable fraîchement construit (faux positif déjà vu avec
Avira), le script s'arrête sur un fichier manquant : relancer avec `--preparation` ou `--sortie`
vers un autre dossier, sans toucher à l'antivirus.

## Signer : quoi et quand

1. Entre `--exe` et `--setup` : signer `vorqalux.exe` dans le dossier de préparation. C'est le
   fichier installé ; l'installateur embarque l'exécutable tel qu'il est à ce moment-là.
2. Après `--setup` : signer `vorqalux-<version>-windows-x64-setup.exe`, puis recalculer son
   SHA-256 (celui qu'affiche `--setup` est celui d'avant la signature).

`--setup` dit si l'exécutable porte une signature et prévient sinon (installateur d'essai).
Le programme de désinstallation (`unins000.exe`) est écrit par l'installateur lui-même : il n'est
pas signé tant qu'Inno Setup ne signe pas à la compilation (directive `SignTool`, non employée
ici car la signature se fait à la main).

## Vérifier

Sur un poste quelconque, sans droits d'administrateur, dans un dossier d'essai (exemple sous Git
Bash ; garder `/LOG` à chaque essai). Sur un poste où l'application sert déjà, mettre d'abord de
côté `%LOCALAPPDATA%\VORQALUX` (renommer le dossier, le remettre après) avant d'essayer
`/SUPPRIMERDONNEES=1`.

```sh
setup=vorqalux-<version>-windows-x64-setup.exe
essai="$(cygpath -w "$TEMP/vorqalux-essai")"
MSYS2_ARG_CONV_EXCL='*' ./$setup /VERYSILENT /SUPPRESSMSGBOXES /CURRENTUSER /NORESTART \
  "/DIR=$essai" /TASKS=sendto "/LOG=$essai.install.log"
ls "$TEMP/vorqalux-essai"                         # vorqalux.exe, licences, unins000.exe/.dat
ls "$APPDATA/Microsoft/Windows/Start Menu/Programs/VORQALUX.lnk"
ls "$APPDATA/Microsoft/Windows/SendTo/VORQALUX.lnk"
"$TEMP/vorqalux-essai/vorqalux.exe" --version     # aucune fenêtre, rien d'émis
MSYS2_ARG_CONV_EXCL='*' "$TEMP/vorqalux-essai/unins000.exe" /VERYSILENT /SUPPRESSMSGBOXES /NORESTART \
  "/LOG=$essai.uninstall.log"
```

Après la désinstallation (quelques secondes : le programme de désinstallation se recopie et
se termine en arrière-plan), le dossier d'essai, les deux raccourcis et la clé
`HKCU\Software\Microsoft\Windows\CurrentVersion\Uninstall\{DF8606A8-2EEC-4B63-8997-5936297C0035}_is1`
ont disparu ; `%LOCALAPPDATA%\VORQALUX` est intact (ajouter `/SUPPRIMERDONNEES=1` à la
désinstallation pour vérifier la suppression des données). Le journal de désinstallation dit
« Données de l'application : gardées » ou « à supprimer ».

À vérifier à la main avant une publication : le clic droit « Envoyer vers > VORQALUX » dans
l'Explorateur, l'écran Envoyer qui s'ouvre sur le fichier, l'avertissement et le compte à rebours
avant toute émission, l'installateur signé face à SmartScreen sur un poste vierge.

## Ce que fait l'installateur

- Installe pour l'utilisateur courant, sans demander de droits d'administrateur, dans
  `%LOCALAPPDATA%\Programs\VORQALUX` : `vorqalux.exe`, `LICENSE.txt`, `NOTICE.txt`,
  `THIRD_PARTY_NOTICES.txt`, `COPYRIGHT-library.html` et le programme de désinstallation.
- Affiche la licence Apache 2.0 avant l'installation. Assistant en français ou en anglais selon
  la langue de Windows (choix proposé si aucune ne correspond).
- Crée le raccourci « VORQALUX » du menu Démarrer.
- Tâche facultative, cochée par défaut : l'entrée « Envoyer vers > VORQALUX » de l'Explorateur
  (raccourci dans le dossier `SendTo` de l'utilisateur). Elle lance `vorqalux.exe FICHIER`, qui
  ouvre l'écran Envoyer sur ce fichier, comme `vorqalux gui FICHIER`. L'émission suit le parcours
  habituel : avertissement de scintillement (une fois par poste), puis compte à rebours de 3 s
  annulable, fenêtre au premier plan. Si plusieurs fichiers sont choisis, seul le premier est
  pris ; un dossier n'est pas accepté.
- Une nouvelle version remplace l'ancienne (même `AppId`, à ne jamais changer) ; si
  l'application tourne, l'installateur propose de la fermer (gestionnaire de redémarrage de
  Windows) et ne la relance pas.
- La désinstallation retire les fichiers installés, les raccourcis et la clé de désinstallation.
  Si `vorqalux.exe` est encore verrouillé un instant, elle retente sa suppression pendant 5 s au
  plus, puis retire le dossier d'installation s'il est vide.
- Les données de l'application sous `%LOCALAPPDATA%\VORQALUX` sont GARDÉES par défaut. En mode
  graphique, une question les concerne : « Supprimer aussi les réglages et les réceptions
  interrompues de VORQALUX ? » (« Also delete VORQALUX settings and interrupted receptions? »),
  réponse « Non » par défaut. En mode silencieux (`/SILENT`, `/VERYSILENT`), rien n'est
  supprimé, sauf si la ligne de commande du programme de désinstallation porte
  `/SUPPRIMERDONNEES=1`. « Oui » ou ce paramètre suppriment exactement, par leurs noms :
  `accord-scintillement.txt` (accord à l'avertissement de scintillement),
  `reception\bilan-derniere-reception.json`, `reception\magasin` (réceptions interrompues, dont
  la reprise n'est plus possible ensuite), puis les dossiers `reception` et `VORQALUX` s'ils sont
  vides. Tout autre fichier de ce dossier reste.

## Ce qu'il ne fait pas

- Aucun accès réseau, aucune télémétrie, aucune vérification de mise à jour.
- Aucun lancement au démarrage de Windows, aucun service, aucune association de types de
  fichiers, aucune installation pour tous les utilisateurs (`/ALLUSERS` est sans effet).
- Ne supprime jamais les fichiers reçus (par défaut `Téléchargements\VORQALUX`, ou le dossier
  choisi dans l'application).
- Ne ferme pas l'application avant la désinstallation (elle ne pose pas de mutex que le
  programme de désinstallation pourrait attendre) : la fermer d'abord, sinon `vorqalux.exe` peut
  rester en place.

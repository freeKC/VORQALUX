# Paquet macOS de VORQALUX

Ligne de backlog IND-I2-48. Une image disque (`.dmg`) qui contient `VORQALUX.app` et un lien vers
`/Applications`, binaire universel : Intel (macOS 10.15 au moins) et Apple Silicon (macOS 11 au
moins). L'application envoie ; elle ne reçoit pas encore par la caméra sous macOS (IND-I2-47), et ses
écrans le disent.

Fichiers :

- `Info.plist` : modèle, rempli par le script (version lue dans `apps/desktop/Cargo.toml`) ;
- `vorqalux.entitlements` : droits demandés à la signature. Il est vide exprès (voir plus bas) ;
- `tools/build-macos-app.sh` : fabrication, sur un Mac, en étapes séparées par la signature ;
- les notices de la bibliothèque standard de Rust (`COPYRIGHT-library.html`) viennent de la chaîne Rust
  qui construit, à côté des avis des composants tiers ;
- la licence et `NOTICE.txt` sont ceux de `apps/desktop/installer/` ; l'icône vient de
  `assets/brand/app-icon-dark.png`.

## Fabriquer

Prérequis : les outils en ligne de commande d'Apple avec un SDK de macOS 11 ou plus récent (Xcode
n'est pas nécessaire), Rust avec les cibles `x86_64-apple-darwin` et `aarch64-apple-darwin`, et
`cargo fetch --locked` déjà fait. Le script n'ouvre ni réseau ni fenêtre.

```sh
bash tools/build-macos-app.sh app
```

construit les deux moitiés, les réunit et écrit `VORQALUX.app`, non signée, et son archive
`VORQALUX-<version>-macos-app-non-signee.tar` dans `target/macos-paquet` (`--sortie DOSSIER` pour un
autre endroit). Il s'arrête si l'arbre n'est pas commité, si les avis des composants tiers ne sont pas
ceux du `Cargo.lock` et de la chaîne Rust d'ici, si une moitié n'annonce pas la version de macOS prévue,
ou si l'exécutable contient un chemin de la machine.

```sh
bash tools/build-macos-app.sh essai CHEMIN/VORQALUX.app
```

fabrique une image d'essai, `VORQALUX-<version>-macos-essai.dmg`, d'une application non signée ou signée
ad hoc. Elle ne se publie pas.

## Signer, notariser, publier : l'ordre

Les commandes sont celles de `rcodesign` (projet apple-codesign, 0.29), qui n'a pas besoin d'un Mac. Suivies le
2026-12-27 pour la 0.3.4, sous WSL avec la version 0.29.0 : application et image acceptées par Apple, sans
remarque, puis par `controle`. Les clés restent hors du dépôt et du Mac.

**Tout ce qui touche à `VORQALUX.app` se fait sur un système de fichiers qui garde le droit d'exécution** :
Linux, ou WSL dans le dossier personnel de Linux, jamais sous `/mnt/c` ni depuis Windows. `rcodesign`
fabrique lui-même l'archive envoyée à Apple, avec les droits qu'il lit. Ne transporter l'application
qu'en archive `tar`.

0. Une fois : `rcodesign encode-app-store-connect-api-key -o cle.json ÉMETTEUR ID_DE_CLÉ AuthKey_ID.p8`.
   `--api-key-file` attend ce JSON, pas le fichier `.p8` d'Apple.
1. Extraire l'archive, puis vérifier le droit : `tar -xpf …tar` et
   `test -x VORQALUX.app/Contents/MacOS/vorqalux`.
2. Signer l'application : `rcodesign sign --pem-file CLÉ.pem --pem-file CERTIFICAT.pem --for-notarization
   --entitlements-xml-file apps/desktop/macos/vorqalux.entitlements VORQALUX.app` (un fichier `.p12` se
   donne par `--p12-file` et `--p12-password-file`). Revérifier le droit d'exécution, puis lire
   `rcodesign print-signature-info VORQALUX.app` : drapeau `RUNTIME` et horodatage sur les deux moitiés.
3. `rcodesign notary-submit --api-key-file cle.json --staple VORQALUX.app`. Attendu : « Accepted » et un
   fichier `Contents/CodeResources`. Lire aussi `rcodesign notary-log`, même en cas de succès.
4. `tar -cf` l'application, la porter sur le Mac, et :

   ```sh
   bash tools/build-macos-app.sh dmg CHEMIN/VORQALUX.app
   ```

   écrit `VORQALUX-<version>-macos.dmg`. Refusés, sur l'une ou l'autre moitié : une signature absente, ad
   hoc, fausse, sans « Developer ID Application », sans horodatage ou sans exécution renforcée ; et une
   application sans ticket ou sans droit d'exécution.
5. Signer l'image (mêmes clés, sans `--entitlements-xml-file`), puis `notary-submit --staple` sur l'image.
6. La reporter sur le Mac, et finir par :

   ```sh
   bash tools/build-macos-app.sh controle CHEMIN/VORQALUX-<version>-macos.dmg
   ```

   Seule cette étape écrit le `.sha256` à publier : signature et agrafage changent l'empreinte.

## Ce que prouve l'étape `controle`

Elle pose sur des copies de l'image et de l'application l'attribut `com.apple.quarantine` des fichiers
téléchargés, et demande à macOS (`spctl --assess`) s'il les accepterait. Rien n'est lancé.

- **Prouvé** : sur cette version de macOS, la signature et la notarisation des deux objets sont acceptées
  par la règle appliquée aux téléchargements.
- **Pas prouvé** : l'avertissement affiché au premier lancement, l'ouverture elle-même par le Finder, la
  moitié Apple Silicon à l'exécution, et le fonctionnement du ticket sans réseau (`spctl` peut interroger
  Apple). Cela demande un vrai téléchargement et une personne devant l'écran.

## Pourquoi aucun droit particulier

L'exécution renforcée interdit le code engendré en mémoire, le chargement de bibliothèques d'un autre
signataire et l'accès à la caméra, au micro ou aux données personnelles sans droit déclaré.
L'application n'en a pas l'usage : Metal compile ses programmes dans un service du système ;
l'exécutable ne lie que des cadres et des bibliothèques d'Apple ; il n'ouvre ni caméra ni micro.
`/usr/bin/open`, qu'il lance pour un lien ou un dossier, est un programme d'Apple. Le lot qui écrira la
réception (IND-I2-47) ajoutera `com.apple.security.device.camera` ici et `NSCameraUsageDescription`
dans `Info.plist`.

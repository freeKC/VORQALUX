# SDK Kotlin de VORQALUX (`com.vorqalux.sdk`), EXPÉRIMENTAL

Module Android `:sdk` (bibliothèque AAR) au-dessus des bibliothèques natives `vorqalux_rx`
(réception) et `vorqalux_tx` (émission), par JNI, ABI 3 expérimentale (`docs/adr/0018-abi-c-experimentale.md`,
même numéro d'ABI que l'interface C `vorqalux.h`) : le SDK demande la 3.4 au moins, celle des
bibliothèques du dépôt, et refuse une bibliothèque plus ancienne au premier emploi (`E_ABI_MISMATCH`).
L'application VORQALUX (`:app`) n'en dépend PAS encore : elle garde son JNI historique jusqu'à
la bascule (étape MIG-10f).

## Ce qu'une application peut en faire aujourd'hui

- Recevoir un fichier : `VorqaluxReceiver.open(dossier, VorqaluxReceiver.Config(budget))`, puis
  `submitFrame(planY, largeur, hauteur, pas)` depuis le fil de la caméra, `pendingOffer()` et
  `confirm(sessionId)` (rien n'est écrit sans accord ; une session interrompue revient comme offre
  `resumable` et ne reprend qu'avec l'accord), `progress()`, `complete()`, `finalFile()`,
  `close()`. Sessions persistées : `sessionsJson`, `deleteSession`.
- Savoir si le contenu reçu est un fichier, un texte ou un lien (ADR 0019) : après `complete()`,
  `deliveredContent()` rend `DeliveredContent.File`, `DeliveredContent.Text` (`text` à copier,
  `display` à montrer) ou `DeliveredContent.Link` (`url`, `host`), ou `null` si aucun fichier n'est
  publié ; `DeliveredContent.classify(nom, octets)` pour un contenu déjà lu. Règle du moteur, celle de
  `vqrx_classify_delivered` ; le SDK n'ouvre aucun lien : l'application l'ouvre sur un geste, avec
  l'adresse que rend `DeliveredContent.recheckLink(url)` dans ce geste.
- Recevoir avec plusieurs caméras qui filment le même écran : `declareSource(source, SourceSettings(...))`,
  `submitSourceFrame(source, planY, ...)` depuis le fil de chaque caméra (pose, sensibilité ISO, génération,
  images perdues, toutes facultatives : `null` si inconnues, jamais -1), `stopSource(source)`. La source 0 est
  celle de `submitFrame`. Une source qui ne voit pas l'écran est mise en veille, la 0 exceptée.
- Relever un diagnostic : `setDeviceState(DeviceState(...))`, `startTrace(fichier)` et `stopTrace()`, qui dit
  comment la trace a fini. L'état de l'appareil est recopié dans l'instantané et la trace, sans effet sur la
  réception ; la trace, bornée à 128 Mio par défaut, porte le nom, la taille, le SHA-256 et le chemin du fichier
  reçu, jamais son contenu.
- Émettre un fichier : `VorqaluxSender.create()`, `prepareFile` ou `prepareBytes`,
  `start(réglages, VorqaluxSender.Surface(...))` qui rend la `FrameLayout` à dessiner, puis à
  chaque rafraîchissement `stage(tampon)` (fil de travail), `commit()` et `onVsync(instant)` (fil
  d'affichage) ; `halt()` arrête tout de suite depuis n'importe quel fil et ne lève jamais ;
  `finishJson()`, `close()`.
- Lire les erreurs : `VorqaluxException.code` (table `VqStatus`, la même que les macros `VQ_*` de
  `vorqalux.h`, contrôlée contre la table Rust par `cargo test -p vorqalux-capi-rx`) ; un code
  inconnu (bibliothèque plus récente) est nommé `INCONNU`, une issue inconnue rend `UNKNOWN`.
- Fermer : chaque objet est `AutoCloseable` (`use { … }`) ; un objet oublié est fermé quand il est
  récupéré (référence fantôme, secours seulement : la fermeture explicite reste la règle).

Règle des fils : chaque objet est sûr entre fils ; les méthodes BLOQUANTES (préparation,
démarrage, pause, finalisation, bilan, fermeture) ne s'appellent jamais depuis le fil
d'interface ; le détail est dans la documentation de chaque classe.

## Construire l'AAR

```sh
bash tools/build-android-sdk-libs.sh     # depuis la racine du dépôt
cd apps/android
./gradlew --no-daemon :sdk:assembleRelease
```

- Le script construit `libvorqalux_rx.so` et `libvorqalux_tx.so` pour `arm64-v8a` et `x86_64`
  (API 26, release) et les livre dans `crates/capi/jniLibs/<abi>/`, non suivi par git. Il contrôle
  les symboles exportés (`RxNative.kt`, `TxNative.kt`, `crates/capi/rx/jni_rxnative.txt`,
  `vorqalux.h`), l'alignement sur 16 Kio, le RELRO complet, l'absence d'importation réseau et les
  dépendances dynamiques, puis écrit un relevé d'empreintes, `empreintes.txt`.
  `--controle <dossier>` refait ces contrôles seuls. Dossier de construction :
  `VQ_ANDROID_SDK_TARGET_DIR`.
- La tâche `syncVqSdkNativeLibs` copie ces bibliothèques dans l'AAR. Elle échoue si le relevé ou
  l'un des quatre fichiers manque, si un fichier diffère du relevé, ou si une source a changé depuis
  (crates liées, `Cargo.lock`, `vorqalux.h`, `RxNative.kt`, `TxNative.kt`, le script lui-même) : il
  faut alors relancer le script, ou ajouter `-Pvq.buildNative=true` à la commande Gradle.
- La tâche `check<Variante>AarContent` relit l'AAR final : les quatre bibliothèques du relevé, au
  même SHA-256, et aucune autre. Rapport : `build/reports/vq/aar-<variante>.txt`.

AAR : `sdk/build/outputs/aar/sdk-release.aar`. Les essais JVM, plus bas, ne demandent pas ces
bibliothèques.

## Ce qui manque

- Aucun essai sur appareil ni émulateur (les essais sont JVM, sur les bibliothèques de la machine
  hôte ; celles de l'AAR n'ont jamais été chargées) ;
  aucune publication (Maven) ; aucune caméra ni rendu fournis : l'hôte capture le plan Y et
  dessine le tampon lui-même.
- ABI expérimentale : noms et structures peuvent encore changer avant une ABI stable.

## Essais

```sh
source tools/env.sh
cargo build -p vorqalux-capi-rx -p vorqalux-capi-tx --offline
cargo run -p vorqalux-capi-rx --example corpus_n3 --offline -- $CARGO_TARGET_DIR/corpus_n3
cd apps/android
VQ_SDK_NATIVE_DIR=$CARGO_TARGET_DIR/debug VQ_SDK_CORPUS_DIR=$CARGO_TARGET_DIR/corpus_n3 \
  ./gradlew --offline --no-daemon :sdk:testDebugUnitTest
```

`MinimalExamplesTest` contient les exemples d'émission et de réception de moins de 30 lignes que cite
`docs/sdk/`, et les exécute l'un face à l'autre. `DeliveredContentTest` rejoue les 530 cas de la règle du
contenu livré (`contenu_livre.bin`, écrit par l'exemple `corpus_n3` à côté des images) et compare les
réponses, à l'octet, à celles du moteur ; `crates/capi/rx/tests/contenu_livre_c.rs` y compare la fonction C.

`SourcesJvmTest` reçoit un même fichier avec une source puis avec deux, sur des images rendues par
`VorqaluxSender` (jamais de vraies caméras), et essaie la veille, l'état de l'appareil et la trace.

`CorpusN3Test` reçoit le corpus commun du croisement des liaisons (`crates/capi/README.md`,
« Corpus commun ») et compare ses empreintes de décodage à la même référence que Rust et C.
Sans `VQ_SDK_NATIVE_DIR`, les essais sont ignorés (`skipped`), et sans `VQ_SDK_CORPUS_DIR` ceux du
corpus et des cas ; l'étape `sdk_jvm` de `tools/ci.sh` les lance et refuse un résultat ignoré. Règles R8
transmises aux applications : `consumer-rules.pro` (méthodes natives liées par leur nom).

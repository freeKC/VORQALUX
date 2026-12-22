# SDK Kotlin de VORQALUX (`com.vorqalux.sdk`), EXPÉRIMENTAL

Module Android `:sdk` (bibliothèque AAR) au-dessus des bibliothèques natives `vorqalux_rx`
(réception) et `vorqalux_tx` (émission), par JNI, ABI 3 expérimentale : le SDK demande la 3.0 au
moins, les bibliothèques du dépôt sont en 3.1 (`docs/adr/0018-abi-c-experimentale.md`, même
numéro d'ABI que l'interface C `vorqalux.h`).
L'application VORQALUX (`:app`) n'en dépend PAS encore : elle garde son JNI historique jusqu'à
la bascule (étape MIG-10f).

## Ce qu'une application peut en faire aujourd'hui

- Recevoir un fichier : `VorqaluxReceiver.open(dossier, VorqaluxReceiver.Config(budget))`, puis
  `submitFrame(planY, largeur, hauteur, pas)` depuis le fil de la caméra, `pendingOffer()` et
  `confirm(sessionId)` (rien n'est écrit sans accord ; une session interrompue revient comme offre
  `resumable` et ne reprend qu'avec l'accord), `progress()`, `complete()`, `finalFile()`,
  `close()`. Sessions persistées : `sessionsJson`, `deleteSession`.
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

## Ce qui manque

- Bibliothèques natives Android non empaquetées : l'emplacement prévu est
  `src/main/jniLibs/<abi>/libvorqalux_rx.so` et `libvorqalux_tx.so` (source par défaut d'AGP),
  à produire par `cargo ndk -t arm64-v8a --platform 26 -o <dossier> build --release
  -p vorqalux-capi-rx -p vorqalux-capi-tx` (même forme que `tools/build-android-libs.sh`), puis à
  copier avec le contrôle d'alignement 16 Kio et de symboles JNI que fait `:app` pour ses
  bibliothèques. Rien de tel
  n'est fait dans ce module aujourd'hui : un AAR construit tel quel ne contient pas de `.so`.
- Aucun essai sur appareil (les essais sont JVM, sur les bibliothèques de la machine hôte) ;
  aucune publication (Maven) ; aucune caméra ni rendu fournis : l'hôte capture le plan Y et
  dessine le tampon lui-même.
- ABI expérimentale : noms et structures peuvent encore changer avant une ABI stable.

## Essais

```sh
source tools/env.sh
cargo build -p vorqalux-capi-rx -p vorqalux-capi-tx --offline
cd apps/android
VQ_SDK_NATIVE_DIR=$CARGO_TARGET_DIR/debug ./gradlew --offline --no-daemon :sdk:testDebugUnitTest
```

Sans `VQ_SDK_NATIVE_DIR`, les essais sont ignorés (`skipped`) ; l'étape `sdk-jvm` de
`tools/ci.sh` les lance et refuse un résultat ignoré. Règles R8 transmises aux applications :
`consumer-rules.pro` (méthodes natives liées par leur nom).

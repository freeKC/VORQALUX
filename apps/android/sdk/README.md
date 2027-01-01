# SDK Kotlin de VORQALUX (`com.vorqalux.sdk`), EXPÉRIMENTAL

Module Android `:sdk` (bibliothèque AAR) au-dessus des bibliothèques natives `vorqalux_rx`
(réception) et `vorqalux_tx` (émission), par JNI, ABI 3 expérimentale (`docs/adr/0018-abi-c-experimentale.md`,
même numéro d'ABI que l'interface C `vorqalux.h`) : le SDK demande la 3.5 au moins, celle des
bibliothèques du dépôt, et refuse une bibliothèque plus ancienne au premier emploi (`E_ABI_MISMATCH`).
Depuis la révision `db0442a0` du dépôt (2026-12-31, étape MIG-10f), l'application VORQALUX construite depuis les sources
(`:app`) reçoit et émet par ce SDK ; la version publiée, 0.3.5, ne l'emploie pas. Cette bascule a été essayée le 2027-01-01
sur un seul téléphone, caméra comprise (« Essai avec une caméra », plus bas).

## Employer la version publiée

La 0.1.0 est sur Maven Central depuis le 2026-12-31. C'est une première version : son API peut encore changer.

```kotlin
// settings.gradle.kts
dependencyResolutionManagement {
    repositories {
        google()
        mavenCentral()
    }
}

// build.gradle.kts du module
dependencies {
    implementation("com.vorqalux:vorqalux-sdk:0.1.0")
}
```

L'application a un `minSdk` de 26 au moins et un `compileSdk` de 34 ou plus. L'AAR porte des métadonnées Kotlin 2.2 ;
il a été essayé avec le compilateur Kotlin 2.4.21 et AGP 9.5.3 seulement. D'après la
[règle de compatibilité de Kotlin](https://kotlinlang.org/docs/api-guidelines-backward-compatibility.html), il faut un
compilateur 2.1 ou plus (NOT RUN).

L'AAR porte les bibliothèques natives pour `arm64-v8a` et `x86_64`. Un projet Android neuf, hors du dépôt, avec ces deux dépôts seulement et `compileSdk` 34,
a compilé ainsi en ligne le 2026-12-31 (`assembleDebug`) : son APK contient les quatre bibliothèques, et l'AAR
téléchargé par Gradle a l'empreinte du lot, plus bas. Sa variante réduite par R8 n'a pas été construite (NOT RUN) ; elle
l'a été hors ligne contre le lot, par `maven_central.py essai`.

## Ce qu'une application peut en faire aujourd'hui

- Recevoir un fichier : `VorqaluxReceiver.open(dossier, VorqaluxReceiver.Config(budget))`, puis
  `submitFrame(planY, largeur, hauteur, pas)` depuis le fil de la caméra, `pendingOffer()` et
  `confirm(sessionId)` (rien n'est écrit sans accord ; un contenu déjà accepté puis interrompu reprend
  sans question, même après un redémarrage ; `Config(budget).apply { askBeforeResume = true }` le fait
  redemander ; dès qu'un autre contenu, même nouveau, a été offert ou reçu, il est offert et attend l'accord),
  `progress()`, `complete()`, `finalFile()`, `close()`. Plus d'accord après `complete()` : `E_INVALID_STATE`. Sessions persistées : `sessionsJson`, `deleteSession`.
- Savoir si le contenu reçu est un fichier, un texte ou un lien (ADR 0019) : après `complete()`,
  `deliveredContent()` rend `DeliveredContent.File`, `DeliveredContent.Text` (`text` à copier,
  `display` à montrer) ou `DeliveredContent.Link` (`url`, `host`), ou `null` si aucun fichier n'est
  publié (type ouvert : garder une branche `else`) ; `DeliveredContent.classify(nom, octets)` pour un contenu déjà lu. Règle du moteur, celle de
  `vqrx_classify_delivered` ; le SDK n'ouvre aucun lien : l'application l'ouvre sur un geste, avec
  l'adresse que rend `DeliveredContent.recheckLink(url)` dans ce geste.
- Recevoir avec plusieurs caméras qui filment le même écran : `declareSource(source, SourceSettings(...))`,
  `submitSourceFrame(source, planY, largeur, hauteur, pas, FrameInfo())` depuis le fil de chaque caméra
  (`FrameInfo` : horodatage, pose, sensibilité ISO, génération, images perdues, toutes facultatives : `null` si
  inconnues, jamais -1), `stopSource(source)`. La source 0 est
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
- L'AAR porte aussi, dans `licenses/`, la licence, les avis des composants tiers de chaque bibliothèque (dossier
  `licenses/` de ce module, écrit et contrôlé par `tools/third_party_notices.py`, avis du NDK pour `libunwind` et
  bionic compris) et les notices de la bibliothèque standard de Rust. Ils ne vont pas dans l'APK : à l'application
  de les reprendre dans ses propres mentions (`:app` les copie dans `assets/licenses/`).
- La tâche `check<Variante>AarContent` relit l'AAR final : les quatre bibliothèques du relevé, au
  même SHA-256, et aucune autre ; la licence et les avis, ceux du `Cargo.lock` du relevé. Rapport : `build/reports/vq/aar-<variante>.txt`.

AAR : `sdk/build/outputs/aar/sdk-release.aar`. Les essais JVM, plus bas, ne demandent pas ces
bibliothèques.

## Publication sur Maven Central

Coordonnée : `com.vorqalux:vorqalux-sdk`, version dans `build.gradle.kts` (`sdkVersion`, numérotation propre au SDK
Kotlin). **La 0.1.0 est publiée**, depuis le 2026-12-31. Elle vient du commit public
`baebc017bc4112e2836bfca64c768eb48f588e45`, inscrit au POM (`scm/tag`). Empreintes SHA-256, relues sur
`https://repo1.maven.org/maven2/com/vorqalux/vorqalux-sdk/0.1.0/` et identiques à celles du lot :

| Fichier | SHA-256 |
|---|---|
| AAR | `2927bacda41b9794df68683851fd0333c67d2d1a25df6e60b32f6b352f8b2088` |
| POM | `bac26996728006b9d473dcd2e5d403c368559e4212161968330e83697899929c` |
| métadonnées Gradle (`.module`) | `985cbe4140a3ca7145a5972fab55ee382cf0c901fb04794606fd7d4868c63706` |

L'AAR, le POM, les métadonnées Gradle, le jar de sources et le jar de javadoc sont signés (PGP) par la clé RSA 4096
`71573303930A85F42924E6E0814583408E596E80`, « VORQALUX (APROGSYS, https://vorqalux.com) », dont la partie publique est
sur `keyserver.ubuntu.com`.

Une version publiée ne se remplace pas et ne s'efface pas : un changement demande un nouveau numéro. Marche à suivre
pour une version suivante, une fois `sdkVersion` changée et après `tools/build-android-sdk-libs.sh` :

```sh
(cd apps/android && ./gradlew --offline --no-daemon :sdk:lotMavenCentral)   # le lot, non signé
python tools/maven_central.py verifier          # contenu du lot, et liste des cinq fichiers à signer
python tools/maven_central.py essai             # projet Android neuf, hors du dépôt, compilé hors ligne
# ici, la personne qui tient la clé PGP pose un NOM.asc à côté de chacun des cinq fichiers
python tools/maven_central.py archive SORTIE.zip --cle EMPREINTE   # signatures vérifiées, archive du portail
```

`verifier` compare le lot à une forme attendue entière : POM, métadonnées Gradle, manifeste et propriétés de l'AAR,
liste des classes (`api/classes.txt`). `archive` exige un `essai` réussi sur ces mêmes fichiers, relevé dans
`maven-central-essai.json` à côté du lot, et une seule clé, dont il affiche l'empreinte ; `--cle` donne celle qui
est attendue.

Le lot vient d'un commit : `lotMavenCentral` refuse un arbre git modifié et inscrit la révision au POM
(`scm/tag`), que `verifier` compare à `HEAD`. `archive` exige en plus un clone du dépôt PUBLIC et un commit de
`origin/main`, comme `publish-crates.sh`. La clé de signature doit être une clé principale, non expirée, sans
sous-clé de signature, et sa partie publique déposée sur un serveur de clés.

Le lot est dans `sdk/build/maven-central/com/vorqalux/vorqalux-sdk/VERSION/` : AAR, POM, métadonnées Gradle,
jar de sources, jar de javadoc et leurs sommes. Le refaire efface les signatures. Le jar de javadoc est minimal
(un renvoi vers la documentation) : le portail l'admet, et Dokka n'est pas disponible hors ligne. L'AAR admet une application en
`compileSdk` 34 ou plus : la plus ancienne plate-forme installée sur le poste, donc la plus petite essayée. Il vise
Kotlin 2.2 et `kotlin-stdlib` 2.2.10, pour qu'une application sous AGP 9.0 à 9.5 puisse l'employer sans changer
de compilateur (NOT RUN avec ce compilateur : l'essai emploie la 2.4.21, la seule en cache).

## Essai sur un appareil

```sh
python tools/maven_central.py appareil DOSSIER      # essai-sdk.apk, et essai-sdk-r8.apk, réduit par R8
adb install -r DOSSIER/essai-sdk.apk
adb logcat -c
adb shell am start -S -n com.vorqalux.sdk.essai/.Principale
adb logcat -d -s VQ-SDK-ESSAI > JOURNAL             # attendu : VERDICT PASS (complet)
python tools/maven_central.py verdict JOURNAL       # un départ, une fin et un PID par passage, AAR du lot
```

L'APK dépend du lot Maven, donc de l'AAR à publier. Il charge les deux bibliothèques, transfère 100 000 octets
de l'émetteur au récepteur dans le même processus, relit le SHA-256, puis interrompt et reprend une réception.
Ni caméra ni écran : une SIMULATION, qui prouve le chargement et le fonctionnement sur Android, rien d'optique.
Aucune autorisation demandée. Pour la reprise après un processus tué : `am start -S -n … --es phase tuer`, puis
`--es phase reprendre` (attendu : `VERDICT PASS (reprendre)`). `tuer` arrête le processus en pleine réception ;
`reprendre` exige les données reçues deux secondes avant l'arrêt, pas seulement l'accord : ce que le moteur garantit
(symboles écrits chaque seconde environ ; `VorqaluxReceiver.pause` écrit tout). Un seul essai par processus ; chaque ligne porte le numéro de passage, la variante de l'APK, le
début de l'empreinte de l'AAR et le PID. Le même code est joué sur la JVM (`DeviceCheckTest`).

Joué le 2026-12-30 sur un Galaxy S24+ (SM-S926B, arm64-v8a, Android 17, API 37, pages de 4 096 octets), avec les APK
des révisions `64600b7f` puis `7733d920` : `VERDICT PASS` pour l'APK de débogage et l'APK réduit par R8 (`complet`),
puis pour `tuer` et `reprendre` avec l'APK réduit. Sur `64600b7f`, un passage a écrit deux fois sa ligne de départ
(PID non relevé) ; sur `7733d920`, une seule ligne de départ et un seul verdict par passage. Ces essais ne
regardaient pas les données gardées. Avec les APK de `926d6503`, qui les exigeaient toutes, `complet` passe avec les
deux APK, et `reprendre` échoue après `tuer` : 234 symboles reçus en moins de 0,2 s, aucun relu, le processus étant
tué avant la première écriture due. L'essai attend maintenant cette écriture.

Joué sous cette forme le 2026-12-31, sur un Galaxy S24+ (même modèle, même Android), avec les APK d'essai du lot publié (AAR `2927bacda41b…`) :
`VERDICT PASS (complet)` avec l'APK de débogage et avec l'APK réduit par R8, puis, avec ce dernier, `tuer` (312 symboles
détenus à l'arrêt, dont 273 depuis plus de deux secondes) et `reprendre` dans un autre processus (les 273 symboles à
garder relus du stockage), `VERDICT PASS (reprendre)`. `verdict` rend le code 0 sur les quatre passages.

Dans tous ces essais, ni écran filmé ni caméra. NOT RUN : x86_64, pages de 16 Kio, autre appareil.

## Essai avec une caméra

Le 2027-01-01, sur un Galaxy S24+ (SM-S926B), une séance, avec l'application VORQALUX construite depuis les sources
(`:app`, APK de débogage `fa3307fc…`), qui dépend de ce module et non de l'AAR de Maven Central. Le code du module est celui de
la 0.1.0 : depuis le commit public `baebc017`, seuls des commentaires ont changé (`Vorqalux.kt`, `build.gradle.kts`), et les
quatre bibliothèques natives du SDK que contient l'APK ont le même SHA-256 que celles de l'AAR publié.

- Réception par la caméra, devant l'écran d'un PC qui émettait depuis la page Essayer du site : fichiers de 1, 2, 24 et
  30 Mio, SHA-256 relu identique ; ceux de 30 Mio en plusieurs fois, après une interruption. Un fichier neuf de 24 Mio en 37 s, de
  l'accord au fichier vérifié (MESURE, une prise, un seul jeu d'appareils).
- Reprise sans question après un processus tué ; reprise d'une réception commencée avec la version de l'application
  d'avant la bascule.
- Comportements de l'application, pas du SDK seul : un fichier déjà accepté, revu après l'offre d'un autre, repris sans question
  (elle appelle `confirm` ; le SDK l'offre et attend) ; un fichier livré puis émis de nouveau, redemandé (elle avait supprimé
  sa session par `deleteSession`).
- États perdus annoncés dans six des sept réceptions finies (de 1 à 91), aucun pour le fichier neuf de 24 Mio ; sans mesure
  comparable de l'ancienne version.
- Émission d'un fichier de 1 Mio par l'écran du téléphone, reçu dans un navigateur sur un PC avec sa webcam, d'après
  l'opérateur : aucun journal de cette réception, SHA-256 non relevé, enregistrement du fichier non vérifié.
- NOT RUN : texte et lien, rotation, arrière-plan, arrêt d'une émission en cours, partage depuis une autre application, fichier
  trop gros pour la place libre, deux émetteurs à la fois, réception longue.

## Ce qui manque

- Transfert optique : un seul téléphone, une seule séance (ci-dessus), jamais avec l'AAR pris sur Maven Central ; les autres
  essais sont simulés, sur ce modèle de téléphone ou sur la JVM avec les bibliothèques de la machine hôte.
- Aucune caméra ni rendu fournis : l'hôte capture le plan Y et dessine le tampon lui-même.
- NOT RUN : x86_64 sur un appareil ou un émulateur, pages de 16 Kio, un autre téléphone, une application construite
  avec un compilateur Kotlin 2.2.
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

`ResumeJvmTest` interrompt une réception, rouvre le magasin et vérifie qu'elle reprend sans question, qu'elle
est redemandée avec `askBeforeResume`, et qu'un contenu nouveau, modifié ou renommé l'est toujours,
comme un contenu accepté revu après un autre ou pendant une question. Il joue aussi deux fois l'exemple de la
documentation.

`PublicApiTest` compare l'API publique, lue dans les classes compilées, à `api/vorqalux-sdk.api`, et la liste des
classes à `api/classes.txt`. Un changement voulu : recopier les fichiers écrits dans `build/api/`, et le dire au
journal des versions.

`SourcesJvmTest` reçoit un même fichier avec une source puis avec deux, sur des images rendues par
`VorqaluxSender` (jamais de vraies caméras), et essaie la veille, l'état de l'appareil et la trace.

`CorpusN3Test` reçoit le corpus commun du croisement des liaisons (`crates/capi/README.md`,
« Corpus commun ») et compare ses empreintes de décodage à la même référence que Rust et C.
Sans `VQ_SDK_NATIVE_DIR`, les essais sont ignorés (`skipped`), et sans `VQ_SDK_CORPUS_DIR` ceux du
corpus et des cas ; l'étape `sdk_jvm` de `tools/ci.sh` les lance et refuse un résultat ignoré. Règles R8
transmises aux applications : `consumer-rules.pro` (méthodes natives liées par leur nom).

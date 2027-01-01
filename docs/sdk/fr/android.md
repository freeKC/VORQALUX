# Android

Le SDK Kotlin, `com.vorqalux.sdk`, est expérimental. Sa première version, la 0.1.0, est sur Maven Central
depuis le 2026-12-31, et son API peut encore changer. Il envoie et reçoit un fichier sur la JVM
d'un PC. Depuis le 2026-12-31, l'application VORQALUX construite depuis les sources l'emploie : le 2027-01-01, elle a
reçu des fichiers par la caméra d'un téléphone et en a émis un par son écran, en une séance, sur un seul téléphone
([détail](#essai-avec-une-caméra)). L'application publiée (0.3.5) ne l'emploie pas. Cette page montre
comment en dépendre, le code qui marche aujourd'hui, ce qui manque encore, et ce qu'emploie l'application elle-même.

[Vue d'ensemble](index.md) · [Rust](rust.md) · [C et C++](c-cpp.md) · Android · [Web](web.md) ·
[Autres plateformes](other-platforms.md) · [Protocole](protocol.md) · [Référence](reference.md)

## Statut

| | Émission | Réception |
|---|---|---|
| SDK Kotlin `com.vorqalux.sdk` (`apps/android/sdk`) | Expérimental : `VorqaluxSender`, essayé sur la JVM d'un PC ; transfert simulé sur un téléphone | Expérimental : `VorqaluxReceiver`, essayé sur la JVM d'un PC ; transfert simulé sur un téléphone |
| Application VORQALUX (version 0.3.5, sur Google Play depuis le 2026-12-23) | Pont JNI interne `libvq_ffi_tx.so`, classe `com.vorqalux.receiver.tx.TxNative` | Pont JNI interne `libvq_ffi.so`, classe `com.vorqalux.receiver.core.NativeCore` |
| Application VORQALUX construite depuis les sources (2026-12-31) | `VorqaluxSender` ; essayé sur un téléphone le 2027-01-01, un fichier | `VorqaluxReceiver` ; essayé avec la caméra d'un téléphone le 2027-01-01. L'ancien pont reste pour le profil P0 |

Le SDK appelle, par JNI, les mêmes bibliothèques que l'interface C, `vorqalux_rx` et
`vorqalux_tx`, avec la même ABI 3.5 expérimentale et les mêmes codes d'erreur
([c-cpp.md](c-cpp.md)). Les ponts propres à l'application publiée sont liés à ses noms de paquets ;
ses sources n'emploient plus celui d'émission.

Depuis le 2026-12-20, une partie de cette liaison appartient à l'ABI de `vorqalux_rx` : le nom de
la classe de réception `com.vorqalux.sdk.internal.RxNative` (donc les noms des symboles
`Java_com_vorqalux_sdk_internal_RxNative_*` qu'exporte la bibliothèque), la signature JNI de
chacune de ses fonctions, et le fait que ses poignées sont celles des fonctions `vqrx_` de la même
bibliothèque, si bien qu'un récepteur ouvert par l'une s'emploie par l'autre. Ils portent le même
numéro d'ABI majeur.mineur que les fonctions C et suivent la même règle. Aujourd'hui, tant que
`VQ_ABI_EXPERIMENTAL` vaut 1, une version mineure peut encore changer une signature, de
`RxNative` comme d'une fonction `vqrx_`, et tout changement est annoncé par le numéro d'ABI et
dans le journal des versions ; une fois le marqueur expérimental levé, une version mineure ne fera
qu'ajouter des fonctions, ici comme en C. Malgré le mot `internal` du paquet, une application peut
compiler `apps/android/sdk/src/main/java/com/vorqalux/sdk/internal/RxNative.kt` tel quel, pris à
une étiquette donnée, et s'appuyer sur `vqrx_check_abi` (ou `nativeCheckAbi`), qui refuse une
bibliothèque d'une autre version majeure ou d'une mineure plus ancienne. Un essai vérifie que les
déclarations Kotlin et les fonctions Rust ont les mêmes noms et les mêmes types JNI. Depuis l'ABI
3.1, il les compare aussi à une liste figée, `crates/capi/rx/jni_rxnative.txt` : le symbole et la
signature JNI de chacune des 26 fonctions de `RxNative`. Un changement de signature, même fait
des deux côtés à la fois, fait donc échouer l'essai tant que la liste n'a pas été modifiée à la
main, avec le numéro d'ABI et le journal des versions. `TxNative` n'a pas de liste figée. La 3.1
et la 3.2 n'ont changé aucune fonction de `RxNative` ; la 3.3 (2026-12-28) en ajoute une,
`nativeClassifyDelivered`, et la 3.4 (même jour) six : plusieurs caméras, état de l'appareil et trace.
La 3.5 (2026-12-30) n'en ajoute aucune : le consentement passé à `nativeOpen` admet une valeur de plus.
Le SDK demande la 3.5 : il refuse une bibliothèque plus ancienne au
premier emploi, par une `VorqaluxException` de code `E_ABI_MISMATCH`. Les poignées communes sont lues
dans le code ; `libvorqalux_rx.so` est construite pour Android depuis le 2026-12-27, et chargée sur un
téléphone par `RxNative` seulement.

## Ajouter le SDK à une application

```text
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

Votre application compile avec `compileSdk` 34 ou plus et a un `minSdk` de 26 au moins. L'AAR porte des métadonnées
Kotlin 2.2 ; il a été essayé avec le compilateur Kotlin 2.4.21 et AGP 9.5.3 seulement. D'après la
[règle de compatibilité de Kotlin](https://kotlinlang.org/docs/api-guidelines-backward-compatibility.html), il faut un
compilateur 2.1 ou plus, ce qui n'a pas été essayé.

L'AAR contient les bibliothèques natives pour `arm64-v8a` et `x86_64`. Le 2026-12-31, un projet Android neuf, hors du dépôt, avec ces deux
dépôts seulement et `compileSdk` 34, a compilé ainsi en variante de débogage, et son APK contient ces bibliothèques. La
variante réduite par R8 a été construite hors ligne, contre les mêmes fichiers avant leur envoi, pas depuis Maven Central.

La 0.1.0 vient du commit `baebc017bc4112e2836bfca64c768eb48f588e45` du dépôt public, inscrit dans son POM. Une version
publiée ne change plus : une correction porte un nouveau numéro. SHA-256 de l'AAR :
`2927bacda41b9794df68683851fd0333c67d2d1a25df6e60b32f6b352f8b2088`. Les fichiers sont signés (PGP) par la clé
`71573303930A85F42924E6E0814583408E596E80`, déposée sur `keyserver.ubuntu.com`.

## Ce qui marche aujourd'hui

Émettre un fichier. L'écran est à vous : `nextVsync` attend le rafraîchissement suivant, `draw`
copie l'image.

<!-- snippet: apps/android/sdk/src/test/java/com/vorqalux/sdk/MinimalExamplesTest.kt#kotlin_send -->
```kotlin
/**
 * Émet [file] jusqu'à ce que [nextVsync] rende `null` (arrêt voulu). [nextVsync] attend le
 * rafraîchissement suivant et rend son instant ; [draw] copie l'image à l'écran, sans mise à l'échelle.
 * Une application appelle `stage` sur un autre fil que celui de l'affichage.
 */
fun send(
    file: File,
    surface: VorqaluxSender.Surface,
    nextVsync: () -> Long?,
    draw: (ByteBuffer, VorqaluxSender.FrameLayout) -> Unit,
) {
    VorqaluxSender.create().use { tx ->
        tx.prepareFile(file)
        val frame = tx.start(null, surface) // null : réglages par défaut
        val image = ByteBuffer.allocateDirect(frame.frameWidth * frame.frameHeight) // un octet par pixel
        var ready = false
        while (true) {
            val vsync = nextVsync() ?: break
            if (!ready && tx.stage(image) == VorqaluxSender.StageOutcome.STAGED) ready = tx.commit()
            if (tx.onVsync(vsync) == VorqaluxSender.VsyncAction.SHOW) {
                draw(image, frame)
                ready = false
            }
        }
        tx.halt()
    }
}
```

Recevoir un fichier. La caméra est à vous : `nextImage` rend un plan Y, `accept` pose la question à
la personne.

<!-- snippet: apps/android/sdk/src/test/java/com/vorqalux/sdk/MinimalExamplesTest.kt#kotlin_receive -->
```kotlin
/**
 * Reçoit un fichier dans [store]. [nextImage] rend l'image suivante de la caméra, ou `null` pour
 * arrêter ; [accept] montre le nom et la taille et demande l'accord ; [receiving] montre la réception en
 * cours, seul signe d'une reprise : [accept] n'est pas appelé pour un contenu déjà accepté ; [received]
 * range ailleurs le fichier vérifié, dont le sens est fichier, texte ou lien.
 */
fun receive(
    store: File,
    nextImage: () -> CameraImage?,
    accept: (VorqaluxReceiver.Offer) -> Boolean,
    receiving: (VorqaluxReceiver.Progress) -> Unit,
    received: (File, DeliveredContent) -> Unit,
) {
    val done = VorqaluxReceiver.open(store, VorqaluxReceiver.Config(diskBudgetBytes = 1L shl 30)).use { rx ->
        while (true) {
            val progress = rx.progress()
            if (progress.hasSession) receiving(progress)
            if (progress.allVerified) break
            val image = nextImage() ?: return
            rx.submitFrame(image.luma, image.width, image.height, image.rowStride, image.timestampNs)
            val offer = if (progress.hasSession) null else rx.pendingOffer()
            if (offer != null) if (accept(offer)) rx.confirm(offer.sessionId) else return // rien n'est écrit avant
        }
        rx.complete().also { if (it.passed) received(rx.finalFile()!!, rx.deliveredContent()!!) }
    }
    // Rangé : sans cela, le même contenu revu serait aussitôt annoncé reçu, sans question.
    if (done.passed) VorqaluxReceiver.deleteSession(store, done.sessionId)
}
```

`CameraImage` est une petite classe de l'exemple : le plan Y dans un tampon direct, ses dimensions et
l'horodatage du capteur. Les essais du même fichier lancent ces deux fonctions l'une face à l'autre,
sur la JVM d'un PC, sans écran ni caméra ; l'étape `sdk_jvm` de `tools/ci.sh` les exécute.

Voici un essai plus complet : il envoie un fichier de 100 000 octets et le reçoit dans le même
processus, état par état, comme le ferait une caméra parfaite. Les assertions sont celles de
l'essai ; `settings` est un objet JSON de réglages d'émission défini dans la classe de l'essai.
La même étape le lance.

<!-- snippet: apps/android/sdk/src/test/java/com/vorqalux/sdk/SdkJvmTest.kt from="VorqaluxSender.setClockAnchor(System.nanoTime())" to="rx.close()" -->
```kotlin
        VorqaluxSender.setClockAnchor(System.nanoTime())
        val tx = VorqaluxSender.create()
        val prepared = tx.prepareBytes("source.bin", source)
        assertEquals(100_000L, prepared.fileSize)
        assertArrayEquals(sha256(source), prepared.fileSha256)
        val info = tx.start(settings, VorqaluxSender.Surface(1280, 800, 120.0).apply { label = "essai JVM" })
        assertEquals(1280, info.frameWidth)
        assertEquals(6, info.hold)
        assertTrue(tx.startJson().startsWith("{"))
        val rx = VorqaluxReceiver.open(
            store,
            VorqaluxReceiver.Config(1L shl 30).apply { advancedJson = """{"input_queue": 4096, "degrade": false}""" },
        )
        val size = info.frameWidth * info.frameHeight
        var pending = ByteBuffer.allocateDirect(size)
        var shown = ByteBuffer.allocateDirect(size)
        var staged = false
        var t = 1_000_000_000L
        var states = 0
        var offer: VorqaluxReceiver.Offer? = null
        while (states < 400) {
            if (!staged) {
                assertEquals(VorqaluxSender.StageOutcome.STAGED, tx.stage(pending, VorqaluxSender.BufferFormat.Y8, 60_000))
                staged = tx.commit()
            }
            if (tx.onVsync(t) == VorqaluxSender.VsyncAction.SHOW) {
                val x = shown
                shown = pending
                pending = x
                staged = false
                states++
                assertEquals(VorqaluxReceiver.SubmitOutcome.ACCEPTED, rx.submitFrame(shown, info.frameWidth, info.frameHeight, info.frameWidth, t, states.toLong()))
                // Cadence de l'essai : chaque image est traitée avant la suivante.
                var waits = 0
                while (waits++ < 30_000) {
                    val p = rx.progress()
                    if (p.framesProcessed >= p.framesAccepted) break
                    Thread.sleep(2)
                }
                if (offer == null) {
                    offer = rx.pendingOffer()?.also {
                        assertEquals("source.bin", it.name)
                        assertEquals(100_000L, it.fileSize)
                        assertArrayEquals(prepared.sessionId, it.sessionId)
                        rx.confirm(it.sessionId)
                        assertTrue(rx.snapshotJson().startsWith("{"))
                    }
                }
                val p = rx.progress()
                if (p.hasSession && p.verifiedBytes == p.fileSize && p.fileSize > 0) break
            }
            t += 8_333_333L
        }
        assertNotNull("offre vue", offer)
        tx.halt()
        assertEquals(VorqaluxSender.StageOutcome.STOPPED, tx.stage(pending))
        assertTrue(tx.finishJson("fin de l'essai").contains("\"states_shown\":$states"))
        tx.close()
        val r = rx.complete()
        assertTrue("statut ${r.status}", r.passed)
        assertArrayEquals(sha256(source), r.sha256)
        val file = rx.finalFile()
        assertNotNull(file)
        assertArrayEquals(source, file!!.readBytes())
        assertTrue(rx.resultJson().contains("\"status\":\"PASS\""))
        rx.close()
```

L'émission est tirée par votre boucle d'affichage : `stage` écrit l'état suivant dans un tampon
direct sur un fil de travail, `commit` le rend montrable, `onVsync` dit à chaque rafraîchissement
s'il faut l'afficher, et `halt` arrête tout de suite depuis n'importe quel fil sans jamais lever
d'exception. La réception : `submitFrame` depuis le fil de la caméra, `pendingOffer` puis `confirm`
(rien n'est écrit avant), `progress`, puis `complete` et `finalFile`. Les deux objets sont
`AutoCloseable`. Les erreurs arrivent en `VorqaluxException` dont le `code` est le code de statut
de l'interface C. Préparer, démarrer, mettre en pause, terminer et fermer bloquent : jamais sur le
fil principal.

Pour lancer ces essais sur un PC :

```sh
cargo build -p vorqalux-capi-rx -p vorqalux-capi-tx
cd apps/android
VQ_SDK_NATIVE_DIR=<répertoire cible de Cargo>/debug ./gradlew :sdk:testDebugUnitTest
```

## Reprendre une réception interrompue

Un contenu que la personne a déjà accepté reprend sans nouvelle question dès que la caméra revoit son
émission, même après un redémarrage de l'application, si vous rouvrez le même dossier. `pendingOffer`
ne rend alors rien : `progress` dit la réception en cours, et `snapshotJson` porte le nom du fichier
(`manifest`). Montrez-la à l'écran, puisque personne n'a été interrogé : c'est le rôle de `receiving` dans
l'exemple.

Cela vaut pour le premier contenu que voit une réception, de `open` à `complete`. Dès qu'un autre, même
nouveau, a été offert ou reçu, un contenu déjà accepté est offert (`resumable`) et attend `confirm` : rien ne
démarre pendant que votre question est à l'écran. Sans réponse, il n'est pas reçu, et `complete` rend toujours le
fichier qui vient de finir. Si la reprise est impossible, le contenu est offert aussi, et `confirm` en lève
l'erreur. Répondez avant `complete` : ensuite, `confirm` lève `E_INVALID_STATE`.

Appelez `pause` quand votre application passe à l'arrière-plan : tout ce qui est reçu est alors écrit. Android peut
tuer un processus sans prévenir. Sans `pause` ni `close`, les morceaux vérifiés (256 Kio chacun) sont gardés, mais
ce qui est arrivé pour les autres dans la dernière seconde environ peut manquer : l'émission le redonne. Rien n'est
gardé avant `confirm`. L'arrêt du téléphone sans extinction propre n'a pas été essayé.

Le même contenu veut dire la même taille, le même SHA-256 et le même nom : un fichier modifié ou renommé
est demandé, comme tout contenu nouveau. L'accord n'expire pas : il vaut tant que la session est dans le
dossier, à garder dans le stockage privé de l'application. Ne pas appeler `confirm` n'efface rien : à la
réception suivante, le contenu reprend. Pour oublier un contenu refusé, ou quand vous avez rangé le fichier,
fermez le récepteur et appelez `deleteSession`. Sinon le même contenu, revu, est aussitôt annoncé reçu, et si
vous avez déplacé le fichier publié, il ne se reçoit plus.

Pour redemander à chaque reprise, ouvrez avec `Config(budget).apply { askBeforeResume = true }`. Essayé sur
des images simulées, sur la JVM d'un PC (`ResumeJvmTest`).

## Reconnaître un texte ou un lien reçu

Après `complete`, `deliveredContent` dit si le fichier publié est un fichier ordinaire, un petit
texte ou un lien unique. La règle est celle de `vqrx_classify_delivered`
([c-cpp.md](c-cpp.md#reconnaître-un-texte-ou-un-lien-reçu)) : le SDK appelle le même code et n'a pas
de règle à lui. Pour un nom et des octets que vous avez déjà, appelez `DeliveredContent.classify`.
Gardez la branche `else` : une version suivante peut ajouter un genre, à traiter comme un fichier.

<!-- snippet: apps/android/sdk/src/test/java/com/vorqalux/sdk/MinimalExamplesTest.kt#kotlin_content -->
```kotlin
/** Ce qu'un écran montre : jamais le texte brut, l'hôte d'un lien avant son adresse. */
fun describe(content: DeliveredContent): String = when (content) {
    is DeliveredContent.Text -> "Texte reçu : ${content.display}" // « Copier » emploie content.text
    is DeliveredContent.Link -> "Lien reçu\n${content.host}\n${content.url}"
    else -> "Fichier reçu" // DeliveredContent.File, ou un genre ajouté par une version suivante
}

/** Dans le geste « Ouvrir le lien », et nulle part ailleurs : [open] ne reçoit qu'une adresse revalidée. */
fun onOpenLink(shown: DeliveredContent.Link, open: (String) -> Unit) {
    val link = DeliveredContent.recheckLink(shown.url)
    if (link != null && link.host == shown.host) open(link.url)
}
```

Montrez `display`, copiez `text` : dans `display`, les caractères de contrôle, invisibles et de sens
d'écriture sont remplacés par U+FFFD. Un texte peut compter 65 536 caractères, ou n'être fait que de
blancs : bornez ce que vous affichez.

Le SDK n'ouvre jamais un lien. Un `Link` est une adresse `http` ou `https` conforme à la grammaire
de la règle, pas un avis sur la sûreté du site, et rien ne dit qui l'a émise. Montrez l'hôte seul sur
sa ligne, puis l'adresse entière, et n'ouvrez que sur un geste, avec l'adresse que rend `recheckLink`
dans ce geste. Les autres schémas (`javascript:`, `file:`, `intent:`…) donnent un texte, jamais un
lien.

L'essai `DeliveredContentTest` rejoue les 530 cas de la règle du moteur et obtient, à l'octet, les
réponses auxquelles la fonction C est comparée elle aussi.

## Plusieurs caméras

Plusieurs caméras d'un appareil peuvent filmer le même écran et servir une seule réception : le fichier
est reconstruit de ce que toutes ont lu, sans qu'elles soient synchronisées. Déclarez chacune, puis dites
de laquelle vient chaque image. Il y a au plus 8 sources, et la source 0 existe dès l'ouverture.

<!-- snippet: apps/android/sdk/src/test/java/com/vorqalux/sdk/SourcesJvmTest.kt#kotlin_sources -->
```kotlin
/** Ajoute une caméra qui filme le même écran ; bloquante. La source 0 est celle de `submitFrame`. */
fun addCamera(rx: VorqaluxReceiver, source: Int) =
    rx.declareSource(source, SourceSettings().apply { frontThreads = 1; ldpcThreads = 1 })

/** Sur le fil de cette caméra ; pose et sensibilité inconnues : `null`. [generation] change à chaque réouverture. */
fun onImage(rx: VorqaluxReceiver, source: Int, image: CameraImage, exposureNs: Long?, iso: Int?, generation: Long): SubmitOutcome =
    rx.submitSourceFrame(
        source, image.luma, image.width, image.height, image.rowStride,
        FrameInfo().apply {
            timestampNs = image.timestampNs
            this.exposureNs = exposureNs
            this.iso = iso
            this.generation = generation
        },
    )
```

Une valeur que la caméra ne donne pas reste à `null` dans `FrameInfo`, jamais à -1 : une valeur négative lève
une exception, sur le fil de la caméra. La pose et la sensibilité ne changent rien à la réception : elles se
relisent dans `snapshotJson`. `droppedBefore` annonce les images que la caméra a perdues, si votre
application les compte.

`stopSource` arrête une caméra perdue sans rien perdre de ce qu'elle a apporté ; ses images suivantes
rendent `UNKNOWN_SOURCE`, sans exception. Gardez une branche `else` dans un `when` sur `SubmitOutcome` : une
version suivante peut y ajouter une valeur, comme celle-ci. Chaque source occupe des fils : augmentez
`max_pipeline_threads`, dans `advancedJson`, si `declareSource` refuse.

Dès que deux caméras tournent, celle qui ne voit pas l'écran est mise en veille : après 60 images analysées
sans signal, une seule sur 10 l'est encore, et `submitSourceFrame` rend `SKIPPED` pour les autres. Elle en sort
dès que le signal revient. La source 0 n'est jamais mise en veille, sauf si vous la déclarez avec
`standbyExempt = false` ; une autre source y échappe avec `standbyExempt = true`.

Essayé avec deux sources, sur des images simulées, sur la JVM d'un PC : même fichier, de même SHA-256,
qu'avec une seule. Jamais avec de vraies caméras.

## Diagnostic

`setDeviceState` recopie dans l'instantané ce que votre application sait de l'appareil (température,
batterie) ; le SDK ne lit aucun capteur et n'en déduit rien. `startTrace(file)` écrit cet instantané
chaque seconde, une ligne JSON à la fois, jusqu'à `stopTrace` ou `close`. Une ligne fait de 11 à 23 Kio pour
une ou deux caméras. Le fichier s'arrête à 128 Mio, ou à la taille que vous donnez ; `stopTrace` dit si la borne
a été atteinte, et lève `E_IO` si une écriture a échoué. La réception, elle, continue toujours.

Le fichier est remplacé s'il existe, et un lien symbolique est suivi : choisissez vous-même son chemin. Il ne
contient aucun octet du contenu reçu, mais son nom, sa taille, son SHA-256 et le chemin où il est publié : ne
l'envoyez pas sans l'accord de la personne. Le SHA-256 d'un très petit contenu, un code par exemple, suffit à le
retrouver par essais. Donnez un fichier différent à chaque récepteur.

## Construire l'AAR

Pour employer la version publiée, rien n'est à construire. Pour partir des sources du dépôt :

```sh
bash tools/build-android-sdk-libs.sh
cd apps/android
./gradlew :sdk:assembleRelease
```

Le script demande Rust avec les cibles `aarch64-linux-android` et `x86_64-linux-android`,
`cargo-ndk` et le NDK. Il construit `libvorqalux_rx.so` et `libvorqalux_tx.so` pour `arm64-v8a` et
`x86_64` (API 26), puis les contrôle : symboles exportés égaux à `RxNative`, `TxNative` et
`vorqalux.h`, segments alignés pour des pages de 16 Kio, RELRO complet, aucune importation de
fonction réseau, dépendances limitées au système Android. L'AAR,
`sdk-release.aar`, dans le dossier `build/outputs/aar` du module, contient les quatre fichiers.
Gradle refuse de le construire si l'un d'eux manque ou si les sources ont changé depuis leur
construction.

Ces contrôles lisent les fichiers. Un seul modèle de téléphone a chargé ces bibliothèques, le Galaxy S24+ (arm64-v8a,
Android 17, pages de 4 096 octets) : le 2026-12-30, puis le 2026-12-31 avec l'AAR publié. Une petite application
d'essai, normale puis réduite par R8, y a fait passer 100 000 octets de l'émetteur au récepteur dans un même processus,
avec le bon SHA-256, puis a repris une réception fermée. Le 2026-12-31, l'application réduite a aussi repris une
réception dont le processus avait été tué : les 273 symboles reçus plus de deux secondes avant l'arrêt étaient gardés.
Cette petite application ne fait qu'une simulation : aucun écran filmé, aucune caméra.

## Essai avec une caméra

Le 2027-01-01, l'application VORQALUX construite depuis les sources, en version de débogage, a reçu et émis par ce SDK
sur un Galaxy S24+ : une séance, un seul téléphone. Elle emploie le module `apps/android/sdk` du dépôt, pas l'AAR pris sur
Maven Central. Le code est celui de la 0.1.0 : seuls des commentaires ont changé dans les fichiers Kotlin, et les
quatre bibliothèques natives du SDK que contient l'application essayée sont, à l'octet, celles de l'AAR publié.

En réception, le téléphone filmait l'écran d'un PC qui émettait depuis la page Essayer de vorqalux.com :

- des fichiers de 1, 2, 24 et 30 Mio reçus, de SHA-256 relu identique ; ceux de 30 Mio l'ont été en plusieurs fois,
  après une interruption ;
- 24 Mio en 37 s, de l'accord au fichier vérifié (MESURE, une prise, un seul jeu d'appareils) ; c'est la seule des sept
  réceptions finies sans état perdu : l'application en a annoncé de 1 à 91 dans les six autres, sans mesure comparable de
  l'ancienne version ;
- une réception reprise sans question après un processus tué, et une autre, commencée avec la version de
  l'application qui n'employait pas encore le SDK, finie par celle qui l'emploie ;
- un fichier déjà accepté, revu après l'offre d'un autre, repris sans question : c'est l'application qui appelle
  `confirm`, le SDK l'offre et attend ;
- un fichier déjà livré, puis émis de nouveau, redemandé : l'application avait supprimé sa session (`deleteSession`).

En émission, l'écran du téléphone a montré un fichier de 1 Mio, reçu dans un navigateur sur un PC avec sa
webcam, d'après l'opérateur : aucun journal de cette réception, SHA-256 non relevé, enregistrement du fichier non vérifié.

## Ce qui manque encore

Avec une caméra, n'ont pas été essayés : un texte ou un lien, la rotation, le passage à l'arrière-plan, l'arrêt d'une émission
en cours, le partage depuis une autre application, un fichier trop gros pour la place libre, deux émetteurs à la fois, une
réception longue, et une application qui prend l'AAR sur Maven Central. x86_64 n'a été essayé ni sur un appareil ni sur un
émulateur ; les pages de 16 Kio, un autre modèle de téléphone et une application construite avec un compilateur Kotlin 2.2 (les
essais emploient la 2.4.21) n'ont pas été essayés non plus. Un projet Android neuf, hors du dépôt, compile les exemples
de cette page contre l'AAR construit depuis le dépôt (2026-12-30) ; il n'a pas été lancé.

L'AAR porte dans `licenses/` les avis des composants tiers, à reprendre dans les mentions de votre application. Le SDK
ne capture aucune image et ne dessine rien : votre application lui donne le plan Y et dessine le tampon.

## Ce que l'application a appris

Le fil de la caméra ne doit jamais attendre. Donnez le plan Y des images `YUV_420_888` d'un
`ImageReader`, et perdez des images plutôt que de les empiler sans limite. Une pose de 1/100 s ou
plus courte garde les états nets ; l'application la plafonne d'elle-même.

Côté émission, gardez l'écran allumé et lumineux, dessinez la trame sans mise à l'échelle et
tenez chaque état un temps fixe (dans l'application : 50 ms). L'application s'arrête sur un appui
sur le signal, sur son bouton d'arrêt, sur Retour et au passage en arrière-plan, et elle affiche
d'abord l'avertissement de scintillement.

La réception ne demande que l'autorisation de la caméra ; aucun réseau, aucune liaison radio et
aucun compte ne sont nécessaires au transfert. Laissez l'utilisateur choisir où ranger le fichier
reçu, par le Storage Access Framework, et n'écrasez jamais un fichier existant.

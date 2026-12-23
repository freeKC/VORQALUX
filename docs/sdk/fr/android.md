# Android

Le SDK Kotlin, `com.vorqalux.sdk`, est un premier jet : il envoie et reçoit un fichier sur la JVM
d'un PC, mais aucune application ne l'emploie encore et il n'embarque pas les bibliothèques
natives d'un téléphone. Cette page montre le code qui marche aujourd'hui, ce qui manque avant
qu'une application puisse en dépendre, et ce qu'emploie en attendant l'application VORQALUX
elle-même.

[Vue d'ensemble](index.md) · [Rust](rust.md) · [C et C++](c-cpp.md) · Android · [Web](web.md) ·
[Autres plateformes](other-platforms.md) · [Protocole](protocol.md) · [Référence](reference.md)

## Statut

| | Émission | Réception |
|---|---|---|
| SDK Kotlin `com.vorqalux.sdk` (`apps/android/sdk`) | En cours : `VorqaluxSender`, essayé sur la JVM d'un PC | En cours : `VorqaluxReceiver`, essayé sur la JVM d'un PC |
| Application VORQALUX (version 0.3.4, sur Google Play depuis le 2026-12-20) | Pont JNI interne `libvq_ffi_tx.so`, classe `com.vorqalux.receiver.tx.TxNative` | Pont JNI interne `libvq_ffi.so`, classe `com.vorqalux.receiver.core.NativeCore` |

Le SDK appelle, par JNI, les mêmes bibliothèques que l'interface C, `vorqalux_rx` et
`vorqalux_tx`, avec la même ABI 3.2 expérimentale et les mêmes codes d'erreur
([c-cpp.md](c-cpp.md)). Les ponts propres à l'application sont liés à ses noms de paquets et
partiront quand elle passera au SDK.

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
signature JNI de chacune des 19 fonctions de `RxNative`. Un changement de signature, même fait
des deux côtés à la fois, fait donc échouer l'essai tant que la liste n'a pas été modifiée à la
main, avec le numéro d'ABI et le journal des versions. `TxNative` n'a pas de liste figée. La 3.1
et la 3.2 n'ont changé aucune fonction de `RxNative`. Les poignées communes sont lues
dans le code ; ce projet n'a pas construit `libvorqalux_rx.so` pour Android et ne les a donc pas
essayées sur un appareil.

## Ce qui marche aujourd'hui

Voici l'essai JVM du SDK : il envoie un fichier de 100 000 octets et le reçoit dans le même
processus, état par état, comme le ferait une caméra parfaite. Les assertions sont celles de
l'essai ; `settings` est un objet JSON de réglages d'émission défini dans la classe de l'essai.
L'étape `sdk_jvm` de `tools/ci.sh` le lance.

<!-- snippet: apps/android/sdk/src/test/java/com/vorqalux/sdk/SdkJvmTest.kt from="VorqaluxSender.setClockAnchor(System.nanoTime())" to="rx.close()" -->
```kotlin
        VorqaluxSender.setClockAnchor(System.nanoTime())
        val tx = VorqaluxSender.create()
        val prepared = tx.prepareBytes("source.bin", source)
        assertEquals(100_000L, prepared.fileSize)
        assertArrayEquals(sha256(source), prepared.fileSha256)
        val info = tx.start(settings, VorqaluxSender.Surface(1280, 800, 120.0, label = "essai JVM"))
        assertEquals(1280, info.frameWidth)
        assertEquals(6, info.hold)
        assertTrue(tx.startJson().startsWith("{"))
        val rx = VorqaluxReceiver.open(
            store,
            VorqaluxReceiver.Config(diskBudgetBytes = 1L shl 30, advancedJson = """{"input_queue": 4096, "degrade": false}"""),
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

Pour le lancer sur un PC :

```sh
cargo build -p vorqalux-capi-rx -p vorqalux-capi-tx
cd apps/android
VQ_SDK_NATIVE_DIR=<répertoire cible de Cargo>/debug ./gradlew :sdk:testDebugUnitTest
```

## Ce qui manque avant qu'une application puisse l'employer

Le module n'empaquette pas `libvorqalux_rx.so` et `libvorqalux_tx.so` pour Android : un AAR
construit aujourd'hui ne contient aucun code natif. Rien n'a été essayé sur un appareil, rien n'est
publié dans un dépôt Maven. Le SDK ne capture aucune image et ne dessine rien : votre application
lui donne le plan Y et dessine le tampon. La version minimale d'Android déclarée par le module est
l'API 26.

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

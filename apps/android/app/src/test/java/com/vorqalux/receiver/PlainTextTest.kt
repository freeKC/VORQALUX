package com.vorqalux.receiver

import com.vorqalux.receiver.core.Format
import com.vorqalux.receiver.start.PlainText
import com.vorqalux.receiver.start.UiLanguage
import com.vorqalux.receiver.tx.SendTrouble
import com.vorqalux.receiver.tx.ShareFlow
import com.vorqalux.receiver.tx.SimpleSendBar
import com.vorqalux.receiver.tx.SimpleSendCover
import com.vorqalux.receiver.tx.TxFlow
import com.vorqalux.receiver.ui.DeliveredAction
import com.vorqalux.receiver.ui.ReceivedSave
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import java.io.File
import java.lang.reflect.Modifier
import java.security.MessageDigest
import java.util.Locale

/**
 * Parcours simple, en français et en anglais (IND-I2-26) : aucun terme technique dans les textes
 * montrés (hors « Détails » et « Outils experts »), aucune promesse interdite, chaque texte dans
 * les deux langues avec les mêmes substitutions, aucun français resté dans l'anglais ; libellés
 * communs avec l'application Windows (français) et l'application iOS (anglais) repris mot pour mot.
 */
class PlainTextTest {
    private val fr = UiLanguage.FR
    private val en = UiLanguage.EN

    /** Mots interdits en français (forme simple et pluriel, comparés mot à mot, sans casse). */
    private val forbiddenWordsFr = setOf(
        "ff1", "p0", "profil", "profils", "trame", "trames", "module", "modules", "programme", "programmes",
        "type", "types", "code", "codes", "tenue", "tenues", "état", "états", "bloc", "blocs", "symbole", "symboles",
        "chunk", "chunks", "manifeste", "manifestes", "pose", "poses", "iso", "fil", "fils", "trace", "traces",
        "net", "wqhd+", "fhd+", "habillage", "habillages", "expérimental", "expérimentale", "expérimentaux",
        "expérimentales",
    )

    /** Mots interdits en anglais : les mêmes notions techniques. */
    private val forbiddenWordsEn = setOf(
        "ff1", "p0", "profile", "profiles", "frame", "frames", "module", "modules", "program", "programs",
        "type", "types", "code", "codes", "state", "states", "block", "blocks", "symbol", "symbols",
        "chunk", "chunks", "manifest", "manifests", "exposure", "iso", "thread", "threads", "trace", "traces",
        "net", "wqhd+", "fhd+", "experimental",
    )

    /** Expressions interdites (suites de mots), dans les deux langues. */
    private val forbiddenPhrases = listOf(
        listOf("sha", "256"), listOf("débit", "brut"), listOf("débits", "bruts"), listOf("pixel", "exact"),
        listOf("pixels", "exacts"), listOf("ff1", "h"), listOf("raw", "rate"), listOf("exact", "pixels"),
    )

    /**
     * Promesses que le produit ne fait pas, dans les deux langues (débuts de mots) : rien n'est
     * chiffré, sécurisé, certifié ni confidentiel ; le SHA-256 n'atteste que l'intégrité ; aucun
     * « bientôt ».
     */
    private val bannedClaimPrefixes = listOf(
        "chiffr", "sécuris", "certifi", "confidenti", "bientôt",
        "encrypt", "secur", "certif", "confidential", "soon",
    )

    private fun tokens(text: String): List<String> =
        text.lowercase(Locale.ROOT).split(Regex("[^\\p{L}\\p{N}+]+")).filter { it.isNotEmpty() }

    /** Termes interdits trouvés dans [text] pour la langue [lang]. */
    private fun forbiddenIn(text: String, lang: UiLanguage = fr): List<String> {
        val t = tokens(text)
        val list = if (lang == en) forbiddenWordsEn else forbiddenWordsFr
        val words = t.filter { it in list }
        val phrases = forbiddenPhrases.filter { p -> t.windowed(p.size).any { it == p } }.map { it.joinToString(" ") }
        val claims = t.filter { w -> bannedClaimPrefixes.any { w.startsWith(it) } }
        return words + phrases + claims
    }

    /** Nom de fichier d'exemple sans langue. */
    private val sampleName = "IMG_20261221_103512.jpg"

    /**
     * Tous les textes du parcours simple dans la langue [lang], y compris la barre et la vue
     * sombre de l'émission, les conseils, les boutons du texte ou lien reçu et les échecs
     * d'enregistrement.
     */
    private fun simpleTexts(lang: UiLanguage): List<String> = PlainText.inLanguage(lang) {
        PlainText.all() +
            SendTrouble.entries.mapNotNull { it.advice() } +
            SimpleSendBar.lines(sampleName, 125, 185) +
            SimpleSendCover.preparing() +
            SimpleSendCover.stopping() +
            DeliveredAction.entries.map { it.label } +
            ReceivedSave.Failure.entries.map { ReceivedSave.failureText(it) }
    }

    /** Textes sans paramètre de [PlainText] (propriétés publiques), par nom, dans la langue [lang]. */
    private fun properties(lang: UiLanguage): Map<String, String> = PlainText.inLanguage(lang) {
        PlainText::class.java.declaredMethods
            .filter { Modifier.isPublic(it.modifiers) && it.parameterCount == 0 && it.returnType == String::class.java && it.name.startsWith("get") }
            .associate { it.name.removePrefix("get") to it.invoke(PlainText) as String }
    }

    // ------------------------------------------------------------------ vocabulaire

    @Test
    fun simplePathHasNoTechnicalWordInEitherLanguage() {
        for (lang in listOf(fr, en)) {
            val bad = simpleTexts(lang).associateWith { forbiddenIn(it, lang) }.filterValues { it.isNotEmpty() }
            assertTrue("termes interdits dans le parcours simple ($lang) : $bad", bad.isEmpty())
        }
    }

    @Test
    fun checkerFindsTechnicalWords() {
        // Garde-fou du contrôle lui-même : il doit voir les termes de l'écran technique.
        val samples = mapOf(
            "Trame prévue" to "trame",
            "États par seconde" to "états",
            "SHA-256 relu sur disque" to "sha 256",
            "pixels physiques exacts" to null,
            "pixels exacts IMPOSSIBLES" to "pixels exacts",
            "Profil rapide FF1-H, EXPÉRIMENTAL" to "profil",
            "écran WQHD+" to "wqhd+",
            "débit brut calculé" to "débit brut",
            "Fils de démodulation" to "fils",
            "Pose / ISO réels" to "pose",
            "Manifeste reçu" to "manifeste",
            "sous l'habillage" to "habillage",
            "Code (un type)" to "code",
            "Fichier chiffré et sécurisé" to "chiffré",
            "Bientôt disponible" to "bientôt",
        )
        for ((text, expected) in samples) {
            val found = forbiddenIn(text)
            if (expected == null) continue
            assertTrue("« $text » : $expected attendu dans $found", expected in found)
        }
        assertTrue(forbiddenIn("Profil rapide FF1-H, EXPÉRIMENTAL").containsAll(listOf("profil", "ff1", "expérimental", "ff1 h")))
        // Mots voisins autorisés : « prototype » n'est pas « type », « Posez » n'est pas « pose ».
        assertTrue(forbiddenIn("Prototype de recherche. Posez le téléphone, fichier, profilé").isEmpty())
        // Anglais.
        val samplesEn = mapOf(
            "Planned frame" to "frame",
            "States per second" to "states",
            "SHA-256 read back" to "sha 256",
            "Fast profile, experimental" to "profile",
            "Exposure and ISO" to "exposure",
            "Manifest received" to "manifest",
            "Encrypted transfer" to "encrypted",
            "A secure channel" to "secure",
            "Certified file" to "certified",
            "Confidential data" to "confidential",
            "Available soon" to "soon",
        )
        for ((text, expected) in samplesEn) {
            val found = forbiddenIn(text, en)
            assertTrue("« $text » : $expected attendu dans $found", expected in found)
        }
        assertTrue(forbiddenIn("Prototype, typed text, frameless", en).isEmpty())
    }

    // ------------------------------------------------------------------ deux langues

    @Test
    fun everyTextExistsInBothLanguages() {
        val f = properties(fr)
        val e = properties(en)
        // Au moins les textes d'avant l'anglais (une centaine) ; mêmes clés des deux côtés.
        assertTrue("trop peu de textes : ${f.size}", f.size >= 100)
        assertEquals(f.keys, e.keys)
        val allFr = PlainText.inLanguage(fr) { PlainText.all() }
        val allEn = PlainText.inLanguage(en) { PlainText.all() }
        assertEquals(allFr.size, allEn.size)
        for (k in f.keys) {
            val a = f.getValue(k)
            val b = e.getValue(k)
            assertTrue("$k vide en français", a.isNotBlank())
            assertTrue("$k vide en anglais", b.isNotBlank())
            // Seule exception : le nom du fichier d'un texte partagé, « partage.txt » dans les deux
            // langues (il voyage vers l'autre appareil, ADR 0019 ; décision du 2026-12-21).
            if (k != "SHARED_TEXT_FILE_NAME") assertNotEquals("$k non traduit", a, b)
            // Chaque texte est contrôlé (mots interdits, langue) : il figure dans all().
            assertTrue("$k absent de PlainText.all() (français)", a in allFr)
            assertTrue("$k absent de PlainText.all() (anglais)", b in allEn)
            // Mêmes nombres dans les deux langues (« 20 fois par seconde », « 20 times per second »).
            assertEquals("$k : nombres", numbers(a), numbers(b))
        }
    }

    private fun numbers(s: String): List<String> = Regex("\\d+").findAll(s).map { it.value }.toList()

    @Test
    fun formatParametersAreTheSameInBothLanguages() {
        // Même nombre et mêmes substitutions : chaque valeur passée apparaît, une fois, dans les deux langues.
        val withText: List<Pair<String, () -> String>> = listOf(
            "aboutVersion" to { PlainText.aboutVersion("§V") },
            "rxRenamed" to { PlainText.rxRenamed("§N") },
            "rxAskSpace" to { PlainText.rxAskSpace("§N", "§S", "§R", "§F") },
            "rxAskOther" to { PlainText.rxAskOther("§N", "§S") },
            "rxFile" to { PlainText.rxFile("§N", "§S") },
            "rxAlsoInDownloads" to { PlainText.rxAlsoInDownloads("§N") },
        )
        for ((name, f) in withText) {
            val a = PlainText.inLanguage(fr, f)
            val b = PlainText.inLanguage(en, f)
            val ma = Regex("§[A-Z]").findAll(a).map { it.value }.sorted().toList()
            val mb = Regex("§[A-Z]").findAll(b).map { it.value }.sorted().toList()
            assertTrue("$name : aucune substitution", ma.isNotEmpty())
            assertEquals("$name : substitutions ($a / $b)", ma, mb)
            assertEquals("$name : chaque valeur une fois", ma.distinct(), ma)
        }
        // Valeurs numériques : mêmes chiffres, dans le même ordre.
        val withNumbers: List<Pair<String, () -> String>> = listOf(
            "txCountdown" to { PlainText.txCountdown(7) },
            "percent" to { PlainText.percent(42) },
            "size" to { PlainText.size(1_992_294) },
            "size octets" to { PlainText.size(512) },
            "elapsedLine" to { PlainText.elapsedLine(3723) },
        ) + listOf(30L, 70L, 185L, 3900L).map { s -> "remaining($s)" to { PlainText.remaining(s) } } +
            listOf(40L, 185L, 3900L).map { s -> "estimatedDuration($s)" to { PlainText.estimatedDuration(s) } } +
            listOf(40L, 3900L).map { s -> "estimatedDurationShort($s)" to { PlainText.estimatedDurationShort(s).joinToString(" | ") } }
        for ((name, f) in withNumbers) {
            val a = PlainText.inLanguage(fr, f)
            val b = PlainText.inLanguage(en, f)
            assertEquals("$name : nombres ($a / $b)", numbers(a), numbers(b))
            assertNotEquals("$name non traduit", a, b)
        }
        assertEquals(2, PlainText.inLanguage(en) { PlainText.estimatedDurationShort(185) }.size)
    }

    @Test
    fun englishHasNoFrenchLeft() {
        val accents = Regex("[À-ÖØ-öø-ÿŒœ«»]")
        val frenchWords = setOf(
            "le", "la", "les", "des", "du", "de", "et", "est", "une", "pour", "avec", "sans", "dans", "sur",
            "vous", "votre", "vos", "ce", "cette", "ces", "qui", "que", "pas", "ne", "au", "aux", "puis",
            "il", "elle", "ou", "fichier", "écran", "téléphone", "appareil", "réessayez", "envoi", "mio", "kio", "octets",
        )
        val texts = simpleTexts(en)
        for (t in texts) {
            assertTrue("caractère français dans « $t »", !accents.containsMatchIn(t))
            val w = tokens(t).filter { it in frenchWords }
            assertTrue("mots français $w dans « $t »", w.isEmpty())
            // Typographie anglaise : pas d'espace avant : ; ? !, aucune espace insécable.
            assertTrue("espace avant une ponctuation dans « $t »", !Regex(" [:;?!]").containsMatchIn(t))
            assertTrue("espace insécable dans « $t »", !t.contains('\u00A0') && !t.contains('\u202F'))
        }
        // Le contrôle voit bien un texte français.
        assertTrue(tokens("Le fichier est complet").any { it in frenchWords })
        assertTrue(accents.containsMatchIn("Réception"))
    }

    @Test
    fun quotedLabelsAreRealButtons() {
        // Un libellé cité (« Enregistrer », “Save”) est celui d'un vrai bouton, dans sa langue, et
        // chaque texte en cite autant dans les deux langues.
        val f = properties(fr)
        val e = properties(en)
        for (k in f.keys) {
            val qf = Regex("« ([^»]+) »").findAll(f.getValue(k)).map { it.groupValues[1] }.toList()
            val qe = Regex("“([^”]+)”").findAll(e.getValue(k)).map { it.groupValues[1] }.toList()
            assertEquals("$k : libellés cités", qf.size, qe.size)
            for (q in qf) assertTrue("$k : « $q » n'est pas un libellé", q in f.values)
            for (q in qe) assertTrue("$k : “$q” n'est pas un libellé", q in e.values)
        }
    }

    @Test
    fun languageIsReadAtEachAccess() {
        // Rien n'est figé au premier accès : les textes, les boutons, les noms de secours suivent la langue.
        assertEquals(UiLanguage.FR, PlainText.language)
        assertEquals("Envoyer", PlainText.SEND)
        assertEquals("Send", PlainText.inLanguage(en) { PlainText.SEND })
        assertEquals("Envoyer", PlainText.SEND)
        assertEquals("Copy the address", PlainText.inLanguage(en) { DeliveredAction.COPY_LINK.label })
        assertEquals("Copier l'adresse", DeliveredAction.COPY_LINK.label)
        assertEquals("Stop", PlainText.inLanguage(en) { PlainText.STOP })
        assertEquals("Stop sending", PlainText.inLanguage(en) { PlainText.TX_STOP_DESCRIPTION })
        assertEquals("Arrêter l'émission", PlainText.TX_STOP_DESCRIPTION)
        // Noms de fichiers montrés à l'utilisateur.
        assertEquals("partage.txt", PlainText.SHARED_TEXT_FILE_NAME)
        assertEquals("partage.txt", PlainText.inLanguage(en) { PlainText.SHARED_TEXT_FILE_NAME })
        assertEquals("file", PlainText.inLanguage(en) { TxFlow.safeName(null) })
        assertEquals("fichier", TxFlow.safeName(null))
        assertEquals("received-file", PlainText.inLanguage(en) { ReceivedSave.displayName("  ") })
        assertEquals("fichier-recu", ReceivedSave.displayName("  "))
        // Langue d'avant rétablie, même après une exception.
        runCatching { PlainText.inLanguage(en) { error("essai") } }
        assertEquals(UiLanguage.FR, PlainText.language)
    }

    @Test
    fun sizesAndPercentInEnglish() {
        assertEquals("512 B", Format.bytesEnglish(512))
        assertEquals("1.50 KiB", Format.bytesEnglish(1536))
        assertEquals("1.90 MiB", Format.bytesEnglish(1_992_294))
        assertEquals("12.3 MiB", Format.bytesEnglish(12_897_485))
        assertEquals("120 MiB", Format.bytesEnglish(125_829_120))
        assertEquals("1.00 GiB", Format.bytesEnglish(1L shl 30))
        assertEquals(Format.UNKNOWN, Format.bytesEnglish(null))
        // Le français ne bouge pas.
        assertEquals("1,90 Mio", Format.bytes(1_992_294))
        assertEquals("512 o", Format.bytes(512))
        assertEquals("1,90 Mio", PlainText.size(1_992_294))
        assertEquals("1.90 MiB", PlainText.inLanguage(en) { PlainText.size(1_992_294) })
        assertEquals("42 %", PlainText.percent(42))
        assertEquals("42%", PlainText.inLanguage(en) { PlainText.percent(42) })
        assertEquals("photo.jpg, 1.90 MiB", PlainText.inLanguage(en) { PlainText.rxFile("photo.jpg", PlainText.size(1_992_294)) })
    }

    // ------------------------------------------------------------------ libellés communs

    @Test
    fun sharedWordsMatchWindowsApplication() {
        // Vocabulaire commun avec l'application Windows (lot parallèle) : mots exacts.
        assertEquals(
            listOf(
                "Envoyer", "Recevoir", "Choisir un fichier", "Préparation…", "Démarrer", "Arrêter", "Visez l'écran qui émet",
                "Recherche de l'écran…", "Réception…", "Fichier reçu", "Enregistrer", "Terminer", "Annuler", "Détails",
                "Réessayer", "À propos", "Outils experts",
            ),
            commonLabels(fr),
        )
    }

    @Test
    fun sharedWordsMatchIosAndWebInEnglish() {
        // Anglais : libellés de l'application iOS (apps/ios/VORQALUX/Resources/en.lproj) et de
        // l'émetteur Web (« Stop »), mot pour mot ; pas de vocabulaire parallèle.
        assertEquals(
            listOf(
                "Send", "Receive", "Choose a file", "Preparing…", "Start", "Stop", "Aim at the sending screen",
                "Looking for the screen…", "Receiving…", "File received", "Save", "Done", "Cancel", "Details",
                "Try again", "About", "Expert tools",
            ),
            commonLabels(en),
        )
        PlainText.inLanguage(en) {
            assertEquals("Back", PlainText.BACK)
            assertEquals("I understand", PlainText.I_UNDERSTAND)
            assertEquals("Signal lost: aim at the sending screen", PlainText.RX_SIGNAL_LOST)
            assertEquals("Warning: flashing screen", PlainText.TX_SAFETY_TITLE)
            assertEquals("Flashing screen", PlainText.ABOUT_FLICKER_TITLE)
            assertEquals("Withdraw my consent", PlainText.ABOUT_WITHDRAW)
            assertEquals("Sending stopped", PlainText.TX_STOPPED)
            assertEquals("Send again", PlainText.TX_SEND_AGAIN)
            assertEquals("Starting in 2 s", PlainText.txCountdown(2))
            assertEquals("Estimated time: at least 3 min", PlainText.estimatedDuration(185))
            assertEquals("About 3 min left", PlainText.remaining(185))
            assertEquals("About 1 h 05 min left", PlainText.remaining(3900))
            assertEquals("Less than a minute left", PlainText.remaining(30))
        }
    }

    private fun commonLabels(lang: UiLanguage): List<String> = PlainText.inLanguage(lang) {
        listOf(
            PlainText.SEND, PlainText.RECEIVE, PlainText.CHOOSE_FILE, PlainText.PREPARING, PlainText.START, PlainText.STOP,
            PlainText.AIM, PlainText.SEARCHING, PlainText.RECEIVING, PlainText.RECEIVED, PlainText.SAVE, PlainText.FINISH,
            PlainText.CANCEL, PlainText.DETAILS, PlainText.RETRY, PlainText.ABOUT, PlainText.EXPERT_TOOLS,
        )
    }

    @Test
    fun consentWordsMatchWindowsApplication() {
        // Consentement à la réception : mots communs avec l'application Windows, tels quels.
        assertEquals("Recevoir ce fichier ?", PlainText.RX_ASK_TITLE)
        assertEquals("Recevoir", PlainText.RECEIVE)
        assertEquals("Refuser", PlainText.REFUSE)
        // Anglais : ceux de l'application iOS.
        PlainText.inLanguage(en) {
            assertEquals("Receive this file?", PlainText.RX_ASK_TITLE)
            assertEquals("Receive", PlainText.RECEIVE)
            assertEquals("Decline", PlainText.REFUSE)
        }
        for (lang in listOf(fr, en)) {
            PlainText.inLanguage(lang) {
                // Une ligne, sans terme technique (vérifié aussi par simplePathHasNoTechnicalWordInEitherLanguage).
                for (t in listOf(PlainText.RX_ASK_TITLE, PlainText.REFUSE, PlainText.RX_ASK_LARGE_LINE, PlainText.RX_REFUSED_LINE)) {
                    assertTrue("« $t » absent de PlainText.all()", t in PlainText.all())
                    assertTrue(forbiddenIn(t, lang).isEmpty())
                    assertTrue(!t.contains('\n'))
                }
            }
        }
        // La question ne montre que le nom et la taille (rxFile) : aucune empreinte, aucun terme
        // technique ; l'empreinte reste sous « Détails ».
        assertEquals("photo.jpg, 1,90 Mio", PlainText.rxFile("photo.jpg", "1,90 Mio"))
        assertTrue(forbiddenIn(PlainText.RX_ASK_TITLE + " " + PlainText.rxFile("photo.jpg", "1,90 Mio")).isEmpty())
    }

    @Test
    fun senderNeverClaimsDelivery() {
        // L'émetteur est aveugle : la consigne renvoie à l'autre appareil, rien ne dit « reçu » ici.
        assertEquals(
            "Présentez cet écran à la caméra de l'autre appareil. Laissez tourner jusqu'à ce que l'autre appareil affiche Fichier reçu.",
            PlainText.TX_INSTRUCTION,
        )
        assertTrue(PlainText.TX_STOPPED_LINE.contains("ne peut pas savoir"))
        assertEquals("Émission arrêtée", PlainText.TX_STOPPED)
        PlainText.inLanguage(en) {
            assertEquals(
                "Hold this screen in front of the other device's camera. Keep it going until the other device shows File received.",
                PlainText.TX_INSTRUCTION,
            )
            assertTrue(PlainText.TX_INSTRUCTION.endsWith(PlainText.RECEIVED + "."))
            assertTrue(PlainText.TX_STOPPED_LINE.contains("cannot know"))
        }
    }

    @Test
    fun safetyWarningKeepsTheEssentials() {
        // L'avertissement de scintillement, complet dans les deux langues. Il est montré en entier
        // avant le premier envoi sur l'appareil (accord gardé, ZeroTap), puis chaque envoi a un
        // compte à rebours de 2 s ; il reste lisible dans À propos. Chaque élément de fond est
        // exigé : cadence, luminosité, crises, épilepsie photosensible, ne pas regarder, tourner
        // l'écran vers la caméra, et les moyens d'arrêter.
        val essentials = mapOf(
            fr to listOf(
                "20 fois par seconde", "luminosité maximale", "crises", "épilepsie photosensible", "Ne regardez pas l'écran",
                "tournez-le vers la caméra de l'autre appareil", "« Arrêter »", "touche retour", "mise en veille",
            ),
            en to listOf(
                "20 times per second", "maximum brightness", "seizures", "photosensitive epilepsy", "Do not look at the screen",
                "turn it towards the camera of the other device", "“Stop”", "back button", "screen off",
            ),
        )
        for ((lang, keys) in essentials) {
            PlainText.inLanguage(lang) {
                val t = PlainText.TX_SAFETY_TEXT + " " + PlainText.TX_SAFETY_HOW
                for (k in keys) assertTrue("« $k » absent de l'avertissement ($lang)", t.contains(k))
                assertTrue(PlainText.TX_SAFETY_TITLE.isNotBlank() && PlainText.I_UNDERSTAND.isNotBlank())
            }
        }
        // Mêmes mots que l'avertissement anglais déjà publié (fiche Google Play en-US, FLASHING
        // SCREEN ; iOS ; émetteur Web) : « may trigger seizures in people with photosensitive epilepsy ».
        PlainText.inLanguage(en) {
            assertTrue(PlainText.TX_SAFETY_TEXT.contains("This flashing may trigger seizures in people with photosensitive epilepsy"))
        }
    }

    @Test
    fun expertToolsWarningsExistInBothLanguages() {
        // Outils experts : le reste reste en français, mais leurs avertissements de scintillement
        // (écran technique d'émission, récepteur complet) sont traduits (constat M4 de la relecture).
        val essentials = mapOf(
            fr to listOf("20 fois par seconde", "luminosité maximale", "crises", "épilepsie photosensible", "Ne regardez pas", "tournez-le vers la caméra", "touche retour", "mise en veille"),
            en to listOf("20 times per second", "maximum brightness", "seizures", "photosensitive epilepsy", "Do not look", "turn it towards the camera", "back button", "screen off"),
        )
        for ((lang, keys) in essentials) {
            PlainText.inLanguage(lang) {
                for (full in listOf(true, false)) {
                    val t = TxFlow.flickerWarning(full)
                    assertEquals(PlainText.expertFlickerWarning(full), t)
                    for (k in keys) assertTrue("« $k » absent de l'avertissement expert ($lang, plein écran $full)", t.contains(k))
                    // Le bouton « Arrêter » de la barre n'est cité que s'il existe (pas en plein écran).
                    assertEquals(!full, t.contains(PlainText.STOP))
                }
                assertTrue(PlainText.RX_EXPERT_FLICKER_TEXT.contains(if (lang == fr) "épilepsie photosensible" else "photosensitive epilepsy"))
                assertTrue(PlainText.RX_EXPERT_FLICKER_TEXT.contains("20"))
            }
        }
        // Le français est celui d'avant IND-I2-26, mot pour mot.
        assertEquals(
            "Pendant l'émission, la zone d'émission (presque tout l'écran du téléphone) change d'image environ 20 fois " +
                "par seconde, à luminosité maximale. Ce scintillement peut provoquer des crises chez les personnes atteintes " +
                "d'épilepsie photosensible et gêner tout le monde. Ne regardez pas l'écran pendant l'émission ; tournez-le " +
                "vers la caméra. Le bouton « Arrêter » de la barre, un appui n'importe où sur l'écran, la touche retour ou " +
                "la mise en veille arrêtent l'émission immédiatement.",
            TxFlow.flickerWarning(false),
        )
        assertEquals("Avertissement : scintillement", PlainText.EXPERT_FLICKER_TITLE)
        assertEquals("J'ai compris, démarrer", PlainText.EXPERT_FLICKER_ACCEPT)
        // Les écrans branchent bien ces textes (plus aucun avertissement écrit en dur).
        val send = File("src/main/java/com/vorqalux/receiver/tx/SendScreens.kt").readText()
        assertTrue(send.contains("Text(PlainText.EXPERT_FLICKER_TITLE)") && send.contains("Text(PlainText.EXPERT_FLICKER_ACCEPT)"))
        assertFalse(send.contains("\"Avertissement : scintillement\""))
        val capture = File("src/main/java/com/vorqalux/receiver/ui/CaptureScreen.kt").readText()
        assertTrue(capture.contains("Text(PlainText.RX_EXPERT_FLICKER_TEXT)") && capture.contains("Text(PlainText.RX_EXPERT_FLICKER_TITLE)"))
        assertFalse(capture.contains("motifs gris"))
    }

    /**
     * Empreinte des textes FRANÇAIS publiés (propriétés triées « clé=valeur », puis tous les
     * textes de all() triés). Une retouche française involontaire fait tomber l'essai.
     * Mise à jour VOULUE : lancer l'essai, relire dans le message d'échec la liste française
     * (comparer avec l'ancienne), puis recopier ici la nouvelle empreinte qu'il donne.
     */
    private val frenchDigest = "6079f8712c0b4155a2c4f7210b680d6f4402a4f52cbe7f941a542d0b36e2dff2"

    private fun frenchSnapshot(): String {
        val props = properties(fr).toSortedMap().map { (k, v) -> "$k=$v" }
        val all = PlainText.inLanguage(fr) { PlainText.all() }.distinct().sorted().map { "all=$it" }
        return (props + all).joinToString("\n")
    }

    @Test
    fun frenchTextsAreFrozen() {
        val snapshot = frenchSnapshot()
        val digest = MessageDigest.getInstance("SHA-256").digest(snapshot.toByteArray(Charsets.UTF_8)).joinToString("") { "%02x".format(it) }
        assertEquals("textes français changés ; nouvelle empreinte $digest pour :\n$snapshot", frenchDigest, digest)
    }

    @Test
    fun sharedTextNameIsTheSameInBothLanguages() {
        // Sujet du partage vers nom du fichier texte : même résultat dans les deux langues, et le
        // même qu'avant IND-I2-26 en français (vide ou « fichier » : partage.txt ; « file » : file.txt).
        val cases = mapOf(
            null to "partage.txt", "" to "partage.txt", "   " to "partage.txt", " .. " to "partage.txt",
            "fichier" to "partage.txt", "file" to "file.txt", "Notes" to "Notes.txt", "a.txt" to "a.txt",
            "a/b:c" to "b_c.txt", "ligne 1\nligne 2" to "ligne 1 ligne 2.txt",
        )
        for (lang in listOf(fr, en)) {
            PlainText.inLanguage(lang) {
                for ((subject, expected) in cases) assertEquals("$lang « $subject »", expected, ShareFlow.textFileName(subject))
            }
        }
        // Le nom de secours d'un FICHIER sans nom reste traduit (TxFlow.safeName).
        assertEquals("fichier", TxFlow.safeName(" .. "))
        assertEquals("file", PlainText.inLanguage(en) { TxFlow.safeName(" .. ") })
        assertEquals(null, TxFlow.safeNameOrNull(" .. "))
    }

    @Test
    fun noLanguageSwitchInProduction() {
        // PlainText.inLanguage change la langue globale : essais seulement (constat M6).
        for (f in File("src/main/java").walkTopDown().filter { it.isFile && it.extension == "kt" }) {
            val n = Regex("""\binLanguage\(""").findAll(f.readText()).count()
            assertEquals("inLanguage( dans ${f.name}", if (f.name == "PlainText.kt") 1 else 0, n)
        }
    }

    @Test
    fun elapsedAndShortName() {
        assertEquals("0:00", PlainText.elapsed(0))
        assertEquals("1:23", PlainText.elapsed(83))
        assertEquals("1:02:03", PlainText.elapsed(3723))
        assertEquals("0:00", PlainText.elapsed(-5))
        assertEquals("court.pdf", PlainText.shortName("court.pdf"))
        val s = PlainText.shortName("un très long nom de fichier.pdf")
        assertEquals(13, s.length)
        assertEquals("un très ….pdf", s)
        assertEquals("presenta….pdf", PlainText.shortName("presentation.pdf"))
        assertEquals("un_nom_sans_…", PlainText.shortName("un_nom_sans_extension"))
        assertEquals(listOf("Envoi", "photo.jpg", "2:05"), SimpleSendBar.lines("photo.jpg", 125))
        assertEquals("Temps écoulé : 1:23", PlainText.elapsedLine(83))
        PlainText.inLanguage(en) {
            assertEquals(listOf("Sending", "photo.jpg", "2:05", "Estimated time", "at least 3 min"), SimpleSendBar.lines("photo.jpg", 125, 185))
            assertEquals("Elapsed time: 1:23", PlainText.elapsedLine(83))
        }
        assertEquals(listOf("Durée estimée", "au moins 3 min"), PlainText.estimatedDurationShort(185))
        assertEquals("Durée estimée : au moins 1 h 05 min", PlainText.estimatedDuration(3900))
    }

    @Test
    fun publishedApplicationIsNotPresentedAsAPrototype() {
        // Application publiée sur Google Play (0.3.3, IND-I2-23) : plus de « Prototype de
        // recherche. » à l'écran À propos, ni ailleurs dans le parcours simple, dans aucune langue.
        for (lang in listOf(fr, en)) {
            assertTrue(simpleTexts(lang).none { it.lowercase(Locale.ROOT).contains("prototype") })
            val about = PlainText.inLanguage(lang) {
                listOf(
                    PlainText.aboutVersion("0.3.3"), PlainText.ABOUT_OFFLINE, PlainText.ABOUT_FLICKER_TITLE,
                    PlainText.ABOUT_CONSENT_GIVEN, PlainText.ABOUT_CONSENT_NONE, PlainText.ABOUT_WITHDRAW,
                )
            }
            assertTrue(about.none { it.lowercase(Locale.ROOT).contains("recherche") || it.lowercase(Locale.ROOT).contains("research") })
        }
        assertEquals("Version 0.3.3", PlainText.aboutVersion("0.3.3"))
        assertEquals("Version 0.3.3", PlainText.inLanguage(en) { PlainText.aboutVersion("0.3.3") })
    }

    @Test
    fun receivedTextOrLinkNamesNoSender() {
        // ADR 0019 : n'importe quel écran visé par la caméra peut être la source d'un lien ;
        // l'écran s'intitule « Lien reçu » et ne nomme ni ne suggère aucun expéditeur.
        assertEquals("Lien reçu", PlainText.RX_LINK_TITLE)
        assertEquals("Texte reçu", PlainText.RX_TEXT_TITLE)
        assertEquals("Link received", PlainText.inLanguage(en) { PlainText.RX_LINK_TITLE })
        assertEquals("Text received", PlainText.inLanguage(en) { PlainText.RX_TEXT_TITLE })
        val banned = mapOf(
            fr to listOf("expéditeur", "envoyé par", "de la part", "votre contact", "ami", "sûr", "fiable"),
            en to listOf("sender", "sent by", "from your", "your contact", "friend", "safe", "trusted", "reliable"),
        )
        for ((lang, words) in banned) {
            PlainText.inLanguage(lang) {
                val texts = listOf(
                    PlainText.RX_TEXT_TITLE, PlainText.RX_LINK_TITLE, PlainText.COPY, PlainText.SHARE, PlainText.OPEN_LINK,
                    PlainText.COPIED, PlainText.RX_LINK_SITE, PlainText.RX_LINK_ADDRESS, PlainText.RX_LINK_CHECK,
                    PlainText.RX_LINK_OPEN_NONE, PlainText.RX_LINK_REFUSED, PlainText.RX_SHARE_NONE, PlainText.RX_KEEP_FILE_LINE,
                    PlainText.rxAlsoInDownloads("partage.txt"), PlainText.COPY_ADDRESS, PlainText.RX_COPY_FAILED, PlainText.RX_TEXT_LONG,
                )
                for (t in texts) {
                    val low = t.lowercase(Locale.ROOT)
                    for (w in words) {
                        assertTrue("« $w » dans « $t »", tokens(low).windowed(w.split(' ').size).none { it.joinToString(" ") == w })
                    }
                }
            }
        }
    }

    @Test
    fun noEmDashInSimpleTexts() {
        for (lang in listOf(fr, en)) assertTrue(simpleTexts(lang).none { it.contains('\u2014') })
    }
}

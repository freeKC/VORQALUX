package com.vorqalux.receiver

import com.vorqalux.receiver.start.PlainText
import com.vorqalux.receiver.tx.SendTrouble
import com.vorqalux.receiver.tx.SimpleSendBar
import com.vorqalux.receiver.tx.SimpleSendCover
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import java.util.Locale

/**
 * Parcours simple : aucun terme technique dans les textes montrés (hors « Détails » et « Outils
 * experts »), et libellés communs avec l'application Windows repris mot pour mot.
 */
class PlainTextTest {
    /** Mots interdits (forme simple et pluriel, comparés mot à mot, sans casse). */
    private val forbiddenWords = setOf(
        "ff1", "p0", "profil", "profils", "trame", "trames", "module", "modules", "programme", "programmes",
        "type", "types", "code", "codes", "tenue", "tenues", "état", "états", "bloc", "blocs", "symbole", "symboles",
        "chunk", "chunks", "manifeste", "manifestes", "pose", "poses", "iso", "fil", "fils", "trace", "traces",
        "net", "wqhd+", "fhd+", "habillage", "habillages", "expérimental", "expérimentale", "expérimentaux",
        "expérimentales",
    )

    /** Expressions interdites (suites de mots). */
    private val forbiddenPhrases = listOf(
        listOf("sha", "256"), listOf("débit", "brut"), listOf("débits", "bruts"), listOf("pixel", "exact"),
        listOf("pixels", "exacts"), listOf("ff1", "h"),
    )

    private fun tokens(text: String): List<String> =
        text.lowercase(Locale.ROOT).split(Regex("[^\\p{L}\\p{N}+]+")).filter { it.isNotEmpty() }

    /** Termes interdits trouvés dans [text]. */
    private fun forbiddenIn(text: String): List<String> {
        val t = tokens(text)
        val words = t.filter { it in forbiddenWords }
        val phrases = forbiddenPhrases.filter { p -> t.windowed(p.size).any { it == p } }.map { it.joinToString(" ") }
        return words + phrases
    }

    /** Tous les textes du parcours simple, y compris la barre et la vue sombre de l'émission et les conseils. */
    private fun simpleTexts(): List<String> =
        PlainText.all() +
            SendTrouble.entries.mapNotNull { it.advice() } +
            SimpleSendBar.lines("rapport annuel 2026 version finale.pdf", 125) +
            SimpleSendCover.preparing() +
            SimpleSendCover.stopping()

    @Test
    fun simplePathHasNoTechnicalWord() {
        val bad = simpleTexts().associateWith { forbiddenIn(it) }.filterValues { it.isNotEmpty() }
        assertTrue("termes techniques dans le parcours simple : $bad", bad.isEmpty())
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
        )
        for ((text, expected) in samples) {
            val found = forbiddenIn(text)
            if (expected == null) continue
            assertTrue("« $text » : $expected attendu dans $found", expected in found)
        }
        assertTrue(forbiddenIn("Profil rapide FF1-H, EXPÉRIMENTAL").containsAll(listOf("profil", "ff1", "expérimental", "ff1 h")))
        // Mots voisins autorisés : « prototype » n'est pas « type », « Posez » n'est pas « pose ».
        assertTrue(forbiddenIn("Prototype de recherche. Posez le téléphone, fichier, profilé").isEmpty())
    }

    @Test
    fun sharedWordsMatchWindowsApplication() {
        // Vocabulaire commun avec l'application Windows (lot parallèle) : mots exacts.
        assertEquals(
            listOf(
                "Envoyer", "Recevoir", "Choisir un fichier", "Préparation…", "Démarrer", "Arrêter", "Visez l'écran qui émet",
                "Recherche de l'écran…", "Réception…", "Fichier reçu", "Enregistrer", "Terminer", "Annuler", "Détails",
                "Réessayer", "À propos", "Outils experts",
            ),
            listOf(
                PlainText.SEND, PlainText.RECEIVE, PlainText.CHOOSE_FILE, PlainText.PREPARING, PlainText.START, PlainText.STOP,
                PlainText.AIM, PlainText.SEARCHING, PlainText.RECEIVING, PlainText.RECEIVED, PlainText.SAVE, PlainText.FINISH,
                PlainText.CANCEL, PlainText.DETAILS, PlainText.RETRY, PlainText.ABOUT, PlainText.EXPERT_TOOLS,
            ),
        )
    }

    @Test
    fun consentWordsMatchWindowsApplication() {
        // Consentement à la réception : mots communs avec l'application Windows, tels quels.
        assertEquals("Recevoir ce fichier ?", PlainText.RX_ASK_TITLE)
        assertEquals("Recevoir", PlainText.RECEIVE)
        assertEquals("Refuser", PlainText.REFUSE)
        // Une ligne, sans terme technique (vérifié aussi par simplePathHasNoTechnicalWord).
        for (t in listOf(PlainText.RX_ASK_TITLE, PlainText.REFUSE, PlainText.RX_ASK_LARGE_LINE, PlainText.RX_REFUSED_LINE)) {
            assertTrue("« $t » absent de PlainText.all()", t in PlainText.all())
            assertTrue(forbiddenIn(t).isEmpty())
            assertTrue(!t.contains('\n'))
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
    }

    @Test
    fun safetyWarningKeepsTheEssentials() {
        val t = PlainText.TX_SAFETY_TEXT + " " + PlainText.TX_SAFETY_HOW
        for (k in listOf("20 fois par seconde", "luminosité maximale", "épilepsie photosensible", "« Arrêter »", "touche retour", "mise en veille")) {
            assertTrue("« $k » absent de l'avertissement", t.contains(k))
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
    }

    @Test
    fun publishedApplicationIsNotPresentedAsAPrototype() {
        // Application publiée sur Google Play (0.3.3, IND-I2-23) : plus de « Prototype de
        // recherche. » à l'écran À propos, ni ailleurs dans le parcours simple.
        assertTrue(simpleTexts().none { it.lowercase(Locale.ROOT).contains("prototype") })
        val about = listOf(
            PlainText.aboutVersion("0.3.3"), PlainText.ABOUT_OFFLINE, PlainText.ABOUT_FLICKER_TITLE,
            PlainText.ABOUT_CONSENT_GIVEN, PlainText.ABOUT_CONSENT_NONE, PlainText.ABOUT_WITHDRAW,
        )
        assertTrue(about.none { it.lowercase(Locale.ROOT).contains("recherche") })
        assertEquals("Version 0.3.3", PlainText.aboutVersion("0.3.3"))
    }

    @Test
    fun receivedTextOrLinkNamesNoSender() {
        // ADR 0019 : n'importe quel écran visé par la caméra peut être la source d'un lien ;
        // l'écran s'intitule « Lien reçu » et ne nomme ni ne suggère aucun expéditeur.
        assertEquals("Lien reçu", PlainText.RX_LINK_TITLE)
        assertEquals("Texte reçu", PlainText.RX_TEXT_TITLE)
        val texts = listOf(
            PlainText.RX_TEXT_TITLE, PlainText.RX_LINK_TITLE, PlainText.COPY, PlainText.SHARE, PlainText.OPEN_LINK,
            PlainText.COPIED, PlainText.RX_LINK_SITE, PlainText.RX_LINK_ADDRESS, PlainText.RX_LINK_CHECK,
            PlainText.RX_LINK_OPEN_NONE, PlainText.RX_LINK_REFUSED, PlainText.RX_SHARE_NONE, PlainText.RX_KEEP_FILE_LINE,
            PlainText.rxAlsoInDownloads("partage.txt"),
        )
        for (t in texts) {
            assertTrue("« $t » absent de PlainText.all()", t in PlainText.all())
            val low = t.lowercase(Locale.ROOT)
            for (w in listOf("expéditeur", "envoyé par", "de la part", "votre contact", "ami", "sûr", "fiable")) {
                assertTrue("« $w » dans « $t »", tokens(low).windowed(w.split(' ').size).none { it.joinToString(" ") == w })
            }
        }
    }

    @Test
    fun noEmDashInSimpleTexts() {
        assertTrue(simpleTexts().none { it.contains('\u2014') })
    }
}

package com.vorqalux.receiver

import com.vorqalux.receiver.start.UiLanguage
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test
import org.w3c.dom.Element
import java.io.File
import java.util.Locale
import javax.xml.parsers.DocumentBuilderFactory

/**
 * Choix de la langue de l'interface (IND-I2-26) : français pour un téléphone en français, anglais
 * pour toute autre langue ; ressources du système (nom, feuille de partage) d'accord avec ce choix ;
 * chaque activité relit la langue du système à sa création.
 */
class UiLanguageTest {
    private fun pick(vararg tags: String): UiLanguage = UiLanguage.pick(tags.map { Locale.forLanguageTag(it) })

    @Test
    fun frenchOnlyForFrenchPhonesEnglishOtherwise() {
        for (t in listOf("fr", "fr-FR", "fr-CA", "fr-BE", "fr-CH", "fr-LU", "fr-SN")) assertEquals(t, UiLanguage.FR, pick(t))
        for (t in listOf("en", "en-US", "en-GB", "en-IN", "de-DE", "es-ES", "it-IT", "pt-BR", "ja-JP", "zh-CN", "ar-EG", "ru-RU", "nl-BE")) {
            assertEquals(t, UiLanguage.EN, pick(t))
        }
        // Liste vide ou langue indéterminée : anglais.
        assertEquals(UiLanguage.EN, pick())
        assertEquals(UiLanguage.EN, UiLanguage.pick(listOf(Locale.ROOT)))
        // Ordre de préférence : la première langue servie (français ou anglais) l'emporte.
        assertEquals(UiLanguage.FR, pick("de-DE", "fr-FR"))
        assertEquals(UiLanguage.EN, pick("de-DE", "en-US", "fr-FR"))
        assertEquals(UiLanguage.FR, pick("fr-CA", "en-CA"))
        assertEquals(UiLanguage.EN, pick("en-CA", "fr-CA"))
        assertEquals(UiLanguage.EN, pick("ja-JP", "ko-KR"))
    }

    /** Chaînes d'un fichier strings.xml : nom vers (valeur, traduisible). */
    private fun strings(path: String): Map<String, Pair<String, Boolean>> {
        val f = File(path)
        assertTrue("$path absent", f.isFile)
        val doc = DocumentBuilderFactory.newInstance().newDocumentBuilder().parse(f)
        val nodes = doc.getElementsByTagName("string")
        return (0 until nodes.length).associate { i ->
            val e = nodes.item(i) as Element
            // Apostrophe échappée dans le fichier (l\'écran), comme Android l'exige.
            e.getAttribute("name") to (e.textContent.replace("\\'", "'") to (e.getAttribute("translatable") != "false"))
        }
    }

    @Test
    fun systemTextsFollowTheSameRule() {
        for (set in listOf("main", "debug")) {
            val base = strings("src/$set/res/values/strings.xml")
            val en = strings("src/$set/res/values-en/strings.xml")
            val fr = strings("src/$set/res/values-fr/strings.xml")
            // Nom sur l'écran d'accueil : un seul, non traduit, dans values seulement.
            val name = base.getValue("app_name")
            assertFalse("app_name traduisible ($set)", name.second)
            assertTrue("app_name ($set)", name.first == "VORQALUX" || (set == "debug" && name.first == "VORQALUX debug"))
            assertFalse(en.containsKey("app_name") || fr.containsKey("app_name"))
            // Mêmes clés traduisibles partout ; values (repli) = values-en, en anglais.
            val keys = base.filterValues { it.second }.keys
            assertEquals(keys, en.keys)
            assertEquals(keys, fr.keys)
            for (k in keys) {
                assertEquals("$k : values et values-en ($set)", base.getValue(k).first, en.getValue(k).first)
                assertFalse("$k non traduit ($set)", base.getValue(k).first == fr.getValue(k).first)
                assertFalse("$k : français dans l'anglais ($set)", Regex("[À-ÖØ-öø-ÿŒœ«»]| [:;?!]").containsMatchIn(en.getValue(k).first))
            }
        }
        assertEquals("VORQALUX", strings("src/main/res/values/strings.xml").getValue("app_name").first)
        assertEquals("VORQALUX: send through the screen", strings("src/main/res/values/strings.xml").getValue("share_label").first)
        assertEquals("VORQALUX : envoyer par l'écran", strings("src/main/res/values-fr/strings.xml").getValue("share_label").first)
        // Le lanceur prend le nom de l'application (aucun libellé propre à l'activité d'accueil).
        val manifest = File("src/main/AndroidManifest.xml").readText()
        assertTrue(manifest.contains("android:label=\"@string/app_name\""))
        val home = Regex("""<activity\s+android:name="\.start\.HomeActivity"[^>]*>""").find(manifest)?.value
        assertTrue(home != null && !home.contains("android:label"))
    }

    @Test
    fun everyActivityReadsTheSystemLanguage() {
        // Chaque activité relit la langue du système au début de onCreate (le processus peut
        // démarrer par n'importe laquelle, et un changement de langue les recrée).
        val activities = File("src/main/java").walkTopDown()
            .filter { it.isFile && it.extension == "kt" }
            .filter { Regex("""class \w+ : (Component)?Activity\(\)""").containsMatchIn(it.readText()) }
            .toList()
        assertEquals(listOf("HomeActivity.kt", "MainActivity.kt", "SendActivity.kt", "ShareActivity.kt"), activities.map { it.name }.sorted())
        for (f in activities) {
            val t = f.readText()
            val create = t.indexOf("override fun onCreate(")
            assertTrue("onCreate absent de ${f.name}", create >= 0)
            val body = t.substring(create, t.indexOf("\n    }", create))
            assertTrue("PlainText.followSystem() absent de onCreate dans ${f.name}", body.contains("PlainText.followSystem()"))
        }
        // Aucune activité ne déclare la langue dans configChanges : un changement la recrée.
        val manifest = File("src/main/AndroidManifest.xml").readText()
        for (m in Regex("""android:configChanges="([^"]*)"""").findAll(manifest)) {
            assertFalse(m.value, m.groupValues[1].split('|').any { it == "locale" || it == "layoutDirection" })
        }
    }
}

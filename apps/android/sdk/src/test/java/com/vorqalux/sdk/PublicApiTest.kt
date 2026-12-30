package com.vorqalux.sdk

import java.io.File
import java.lang.reflect.Member
import java.lang.reflect.Modifier
import java.util.zip.ZipFile
import org.junit.Assert.assertEquals
import org.junit.Test

/**
 * API publique du SDK, telle qu'une application compilée la voit, figée dans `api/vorqalux-sdk.api` : une
 * version publiée ne se retire pas. Un membre retiré ou changé casse les applications déjà compilées ; un
 * membre ajouté ne les casse pas. Dans les deux cas l'essai échoue, et écrit la liste actuelle dans
 * `build/api/vorqalux-sdk.api` : la relire, puis la copier à la main si le changement est voulu.
 *
 * Même règle pour `api/classes.txt`, toutes les classes du jar, que relit `tools/maven_central.py`.
 *
 * Paquet `internal` et membres internes de Kotlin écartés (le nom des seconds porte celui du module, ou ils sont
 * synthétiques), sauf les constructeurs internes, que la JVM voit publics.
 */
class PublicApiTest {
    private val root = File(Vorqalux::class.java.protectionDomain.codeSource.location.toURI())

    /** Gradle donne aux essais un dossier de classes ou un jar. */
    private fun classNames(): List<String> {
        val all = if (root.isFile) {
            ZipFile(root).use { zip -> zip.entries().toList().map { it.name } }
        } else {
            root.walkTopDown().map { it.relativeTo(root).invariantSeparatorsPath }.toList()
        }
        return all.filter { it.endsWith(".class") }.sorted()
    }

    private fun visible(m: Member) = (Modifier.isPublic(m.modifiers) || Modifier.isProtected(m.modifiers)) &&
        !m.isSynthetic && "com_vorqalux_sdk" !in m.name

    private fun describe(c: Class<*>): List<String> {
        val parents = listOfNotNull(c.genericSuperclass?.typeName?.takeIf { it != "java.lang.Object" }) + c.genericInterfaces.map { it.typeName }
        val head = c.toGenericString() + if (parents.isEmpty()) "" else " : " + parents.joinToString()
        val members = c.declaredConstructors.filter(::visible).map { it.toGenericString() } +
            c.declaredFields.filter(::visible).map { it.toGenericString() } +
            c.declaredMethods.filter(::visible).map { it.toGenericString() }
        return listOf(head) + members.sorted().map { "  $it" }
    }

    private fun frozen(name: String, lines: List<String>) {
        val now = lines.joinToString("\n", postfix = "\n")
        File("build/api/$name").apply { parentFile.mkdirs() }.writeText(now)
        val kept = File("api/$name").takeIf { it.isFile }?.readText().orEmpty()
        assertEquals("api/$name : comparer à build/api/$name", kept, now)
    }

    @Test
    fun thePublicApiIsTheFrozenOne() {
        val loader = Vorqalux::class.java.classLoader
        frozen(
            "vorqalux-sdk.api",
            classNames().filter { "/internal/" !in it }
                .map { Class.forName(it.removeSuffix(".class").replace('/', '.'), false, loader) }
                .filter { !it.isSynthetic && !it.isAnonymousClass && Modifier.isPublic(it.modifiers) }
                .flatMap(::describe),
        )
    }

    @Test
    fun theClassesAreTheFrozenOnes() = frozen("classes.txt", classNames())
}

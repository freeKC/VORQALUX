// SDK Kotlin de VORQALUX (paquet com.vorqalux.sdk), squelette de l'étape MIG-10e, EXPÉRIMENTAL :
// classes publiques d'émission et de réception au-dessus des bibliothèques natives
// libvorqalux_tx.so et libvorqalux_rx.so (JNI, ABI 3.5, docs/adr/0018-abi-c-experimentale.md).
// Module séparé : l'application (:app) n'en dépend pas encore (bascule : étape MIG-10f).
// Bibliothèques natives Android (libvorqalux_rx.so et libvorqalux_tx.so, arm64-v8a et x86_64) :
// construites et contrôlées par tools/build-android-sdk-libs.sh dans crates/capi/jniLibs (non suivi
// par git), copiées ici par syncVqSdkNativeLibs, qui refuse un fichier absent ou périmé ; le contenu
// de l'AAR est relu par check<Variante>AarContent. Les essais JVM n'en ont pas besoin : ils chargent
// celles de la machine hôte (variable VQ_SDK_NATIVE_DIR).
// Publication sur Maven Central : lotMavenCentral fabrique le lot dans build/maven-central, hors ligne ;
// tools/maven_central.py le contrôle puis en fait l'archive du portail. Rien n'est signé ni envoyé ici.
import com.android.build.api.artifact.SingleArtifact
import java.io.ByteArrayOutputStream
import java.io.InputStream
import java.security.MessageDigest
import java.util.zip.ZipFile

plugins {
    id("com.android.library")
    `maven-publish`
}

/** Coordonnée publique : com.vorqalux:vorqalux-sdk. La numérotation est propre au SDK Kotlin (DEC-20). */
val sdkVersion = "0.1.0"

/** Racine du monorepo (apps/android/sdk -> ../../..). */
val monorepoRoot: File = rootProject.projectDir.resolve("../..").canonicalFile

/** Licence et avis de tiers joints à l'AAR : nom sous licenses/, puis fichier d'origine. */
val vqSdkLicenses = mapOf(
    "LICENSE.txt" to "apps/desktop/installer/LICENSE.txt",
    "NOTICE.txt" to "apps/desktop/installer/NOTICE.txt",
    "THIRD_PARTY_NOTICES_vorqalux_rx.txt" to
        "apps/android/sdk/licenses/THIRD_PARTY_NOTICES_vorqalux_rx.txt",
    "THIRD_PARTY_NOTICES_vorqalux_tx.txt" to
        "apps/android/sdk/licenses/THIRD_PARTY_NOTICES_vorqalux_tx.txt",
    "COPYRIGHT-library.html" to "crates/capi/jniLibs/COPYRIGHT-library.html",
).mapValues { monorepoRoot.resolve(it.value) }

/** Les quatre bibliothèques de l'AAR, relatives à crates/capi/jniLibs (et à jni/ dans l'AAR). */
val vqSdkLibs = listOf("arm64-v8a", "x86_64").flatMap { abi ->
    listOf("libvorqalux_rx.so", "libvorqalux_tx.so").map { "$abi/$it" }
}

android {
    namespace = "com.vorqalux.sdk"
    compileSdk = 36

    defaultConfig {
        minSdk = 26
        // Plus petit compileSdk admis chez l'application. Sans ce réglage, AGP 9 impose celui d'ici. 34 : la
        // plus ancienne plate-forme installée sur le poste, donc la plus petite essayée (maven_central.py essai).
        aarMetadata { minCompileSdk = 34 }
        // Méthodes natives liées par leur nom : gardées chez l'application qui réduit son code.
        consumerProguardFiles("consumer-rules.pro")
    }

    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }

    packaging {
        jniLibs {
            // Déjà réduites (llvm-strip) puis contrôlées par le script : AGP les empaquette telles
            // quelles, l'AAR porte donc exactement les fichiers du relevé d'empreintes.
            keepDebugSymbols += "**/*.so"
        }
    }

    publishing {
        singleVariant("release") { withSourcesJar() }
    }
}

// Un compilateur Kotlin ne lit les métadonnées d'une bibliothèque que jusqu'à une version mineure après la
// sienne (https://kotlinlang.org/docs/api-guidelines-backward-compatibility.html). L'AAR vise donc Kotlin 2.2,
// celui qu'AGP 9.0 à 9.5 emploie par défaut, et non celui de ce dépôt.
kotlin {
    compilerOptions {
        // Nom du module dans l'AAR (META-INF/….kotlin_module) : « sdk », le défaut, peut entrer en conflit.
        moduleName.set("com.vorqalux.sdk")
        languageVersion.set(org.jetbrains.kotlin.gradle.dsl.KotlinVersion.KOTLIN_2_2)
        apiVersion.set(org.jetbrains.kotlin.gradle.dsl.KotlinVersion.KOTLIN_2_2)
    }
    coreLibrariesVersion = "2.2.10"
}

dependencies {
    testImplementation(libs.junit)
}

// Essais JVM sur les vraies bibliothèques de la machine hôte (vorqalux_rx, vorqalux_tx construites
// par cargo pour Windows ou Linux) : dossier donné par VQ_SDK_NATIVE_DIR ; absent, essais ignorés.
tasks.withType<Test>().configureEach {
    systemProperty("vorqalux.sdk.native.dir", System.getenv("VQ_SDK_NATIVE_DIR") ?: "")
    // Corpus commun du croisement des liaisons (CorpusN3Test) : images écrites par l'exemple
    // corpus_n3 de vorqalux-capi-rx (dossier VQ_SDK_CORPUS_DIR ; absent, essai ignoré), référence du dépôt.
    // Même dossier : contenu_livre.bin, cas du contenu livré (DeliveredContentTest).
    val corpusReference = monorepoRoot.resolve("crates/capi/testsupport/corpus_n3.txt")
    systemProperty("vorqalux.sdk.corpus.dir", System.getenv("VQ_SDK_CORPUS_DIR") ?: "")
    systemProperty("vorqalux.sdk.corpus.reference", corpusReference.path)
    inputs.file(corpusReference).withPropertyName("corpusReference").withPathSensitivity(PathSensitivity.NONE)
}

// ---------------------------------------------------------------------------------------------
// Bibliothèques natives de l'AAR.
// ---------------------------------------------------------------------------------------------

/**
 * Empreintes SHA-256 en hexadécimal. Objet et non fonction du script : une classe de tâche qui
 * appelle une fonction du script lui serait liée, ce que Gradle refuse.
 */
object VqSha {
    fun hex(stream: InputStream): String = stream.use { input ->
        val md = MessageDigest.getInstance("SHA-256")
        val buf = ByteArray(1 shl 16)
        while (true) {
            val n = input.read(buf)
            if (n < 0) break
            md.update(buf, 0, n)
        }
        md.digest().joinToString("") { "%02x".format(it) }
    }
}

/** Relevé écrit par tools/build-android-sdk-libs.sh : SHA-256 par chemin, et dossiers relevés. */
class VqSdkRecord(file: File) {
    val libs = sortedMapOf<String, String>()
    val sources = sortedMapOf<String, String>()
    val notices = sortedMapOf<String, String>()
    val dirs = mutableListOf<String>()

    init {
        file.forEachLine { line ->
            val f = line.trim().split(" ", limit = 3)
            when (f[0]) {
                "biblio" -> libs[f[2]] = f[1]
                "source" -> sources[f[2]] = f[1]
                "avis" -> notices[f[2]] = f[1]
                "dossier" -> dirs += line.trim().removePrefix("dossier ")
            }
        }
    }
}

/**
 * Copie les bibliothèques du SDK vers un répertoire généré, après contrôle du relevé d'empreintes
 * du script de construction : relevé présent (le script ne l'écrit qu'après ses contrôles de
 * symboles, d'alignement, de RELRO, d'importations et de dépendances), quatre fichiers présents et
 * identiques au relevé, et sources inchangées depuis (crates liées, Cargo.lock, en-tête C,
 * RxNative.kt, TxNative.kt : un fichier modifié, ajouté ou retiré rend les bibliothèques périmées).
 */
abstract class SyncVqSdkNativeLibs : DefaultTask() {
    @get:Internal
    abstract val repoRoot: DirectoryProperty

    @get:Internal
    abstract val sourceDir: DirectoryProperty

    @get:Input
    abstract val libs: ListProperty<String>

    @get:OutputDirectory
    abstract val outputDir: DirectoryProperty

    init {
        // Les entrées sont listées par le relevé lui-même : contrôle refait à chaque construction.
        outputs.upToDateWhen { false }
    }

    @TaskAction
    fun run() {
        val out = outputDir.get().asFile
        out.deleteRecursively()
        val dir = sourceDir.get().asFile
        val root = repoRoot.get().asFile
        val redo = "Lancer tools/build-android-sdk-libs.sh (ou ajouter -Pvq.buildNative=true)."
        val recordFile = dir.resolve("empreintes.txt")
        if (!recordFile.isFile) {
            throw GradleException("bibliothèques natives du SDK absentes ou non contrôlées ($recordFile). $redo")
        }
        val record = VqSdkRecord(recordFile)
        val expected = libs.get().toSortedSet()
        if (record.libs.keys != expected || record.sources.isEmpty() || record.dirs.isEmpty()) {
            throw GradleException("$recordFile : relevé incomplet (bibliothèques ${record.libs.keys}). $redo")
        }
        for ((lib, sha) in record.libs) {
            val f = dir.resolve(lib)
            if (!f.isFile) throw GradleException("$f absente. $redo")
            if (VqSha.hex(f.inputStream()) != sha) throw GradleException("$f différente du relevé. $redo")
        }
        val stale = mutableListOf<String>()
        for ((path, sha) in record.sources) {
            val f = root.resolve(path)
            if (!f.isFile) stale += "$path (retiré)"
            else if (VqSha.hex(f.inputStream()) != sha) stale += "$path (modifié)"
        }
        for (d in record.dirs) {
            root.resolve(d).walkTopDown().filter { it.isFile }
                .map { it.relativeTo(root).invariantSeparatorsPath }
                .filterNot { it in record.sources }.forEach { stale += "$it (ajouté)" }
        }
        if (stale.isNotEmpty()) {
            throw GradleException(
                "bibliothèques natives du SDK périmées, ${stale.size} source(s) changée(s) depuis leur construction :\n" +
                    stale.take(10).joinToString("\n") { "  $it" } + "\n$redo",
            )
        }
        for (lib in expected) {
            val dst = out.resolve(lib)
            dst.parentFile.mkdirs()
            dir.resolve(lib).copyTo(dst, overwrite = true)
            logger.lifecycle("$lib : ${dst.length()} octets, SHA-256 ${record.libs[lib]}")
        }
        logger.lifecycle("Bibliothèques natives du SDK : à jour (${record.sources.size} sources relues)")
    }
}

/**
 * Relit l'AAR final : exactement les quatre bibliothèques attendues sous jni/, chacune identique
 * octet pour octet (SHA-256) à celle du relevé ; sous licenses/, exactement la licence et les avis de
 * tiers, identiques à leurs originaux. Les avis doivent être ceux du Cargo.lock du relevé, et les
 * notices de Rust celles de la chaîne qui a construit les bibliothèques.
 */
abstract class CheckVqSdkAar : DefaultTask() {
    @get:InputFile
    @get:PathSensitive(PathSensitivity.NONE)
    abstract val aar: RegularFileProperty

    @get:InputFile
    @get:PathSensitive(PathSensitivity.NONE)
    abstract val recordFile: RegularFileProperty

    /** Nom sous licenses/, puis chemin du fichier d'origine. */
    @get:Input
    abstract val licenses: MapProperty<String, String>

    @get:InputFiles
    @get:PathSensitive(PathSensitivity.NONE)
    abstract val licenseFiles: ConfigurableFileCollection

    @get:OutputFile
    abstract val report: RegularFileProperty

    @TaskAction
    fun run() {
        val file = aar.get().asFile
        val record = VqSdkRecord(recordFile.get().asFile)
        val lines = mutableListOf("AAR : $file (${file.length()} octets)")
        val errors = mutableListOf<String>()
        val texts = licenses.get().mapValues { File(it.value) }
        for ((name, sha) in record.notices) {
            if (texts[name]?.let { VqSha.hex(it.inputStream()) } != sha) errors += "$name différent du relevé"
        }
        if (record.notices.isEmpty()) errors += "relevé sans notices de Rust : relancer tools/build-android-sdk-libs.sh"
        val lock = "Cargo.lock (SHA-256) : ${record.sources["Cargo.lock"]}"
        for ((name, text) in texts) {
            if (name.startsWith("THIRD_PARTY") && lock !in text.readLines()) {
                errors += "$text : avis d'un autre Cargo.lock, relancer tools/third_party_notices.py"
            }
        }
        val expected = record.libs.mapKeys { "jni/${it.key}" } +
            texts.map { "licenses/${it.key}" to VqSha.hex(it.value.inputStream()) }
        ZipFile(file).use { zip ->
            val found = zip.entries().asSequence()
                .filter { !it.isDirectory && (it.name.startsWith("jni/") || it.name.startsWith("licenses/") || it.name.endsWith(".so")) }
                .associate { it.name to VqSha.hex(zip.getInputStream(it)) }
            for ((name, sha) in expected) {
                when (found[name]) {
                    null -> errors += "$name absente"
                    sha -> lines += "$name : SHA-256 $sha, identique à l'original"
                    else -> errors += "$name : SHA-256 ${found[name]}, attendu $sha"
                }
            }
            for (name in found.keys - expected.keys) errors += "$name inattendue"
        }
        val out = report.get().asFile
        out.parentFile.mkdirs()
        out.writeText((lines + errors.map { "ÉCHEC : $it" }).joinToString("\n") + "\n")
        lines.forEach { logger.lifecycle(it) }
        if (errors.isNotEmpty()) throw GradleException("AAR du SDK refusé :\n" + errors.joinToString("\n"))
    }
}

val buildVqSdkNativeLibs = tasks.register<Exec>("buildVqSdkNativeLibs") {
    group = "vorqalux"
    description = "Recompile libvorqalux_rx.so et libvorqalux_tx.so via tools/build-android-sdk-libs.sh."
    workingDir = monorepoRoot
    commandLine("bash", "tools/build-android-sdk-libs.sh")
}

val syncVqSdkNativeLibs = tasks.register<SyncVqSdkNativeLibs>("syncVqSdkNativeLibs") {
    group = "vorqalux"
    description = "Copie et contrôle les bibliothèques natives du SDK depuis crates/capi/jniLibs."
    repoRoot.set(monorepoRoot)
    sourceDir.set(monorepoRoot.resolve("crates/capi/jniLibs"))
    libs.set(vqSdkLibs)
    outputDir.set(layout.buildDirectory.dir("generated/vqSdkJniLibs"))
    if (providers.gradleProperty("vq.buildNative").orNull == "true") {
        dependsOn(buildVqSdkNativeLibs)
    }
}

androidComponents {
    onVariants { variant ->
        variant.sources.jniLibs?.addGeneratedSourceDirectory(syncVqSdkNativeLibs, SyncVqSdkNativeLibs::outputDir)

        val cap = variant.name.replaceFirstChar { it.uppercase() }
        val check = tasks.register<CheckVqSdkAar>("check${cap}AarContent") {
            group = "verification"
            description = "Vérifie les bibliothèques natives, la licence et les avis de tiers de l'AAR."
            licenses.set(vqSdkLicenses.mapValues { it.value.path })
            licenseFiles.from(vqSdkLicenses.values)
            aar.set(variant.artifacts.get(SingleArtifact.AAR))
            recordFile.set(monorepoRoot.resolve("crates/capi/jniLibs/empreintes.txt"))
            report.set(layout.buildDirectory.file("reports/vq/aar-${variant.name}.txt"))
        }
        tasks.matching { it.name == "bundle${cap}Aar" || it.name == "assemble$cap" }.configureEach { finalizedBy(check) }
        // Dossier licenses/ à la racine de l'AAR : lu par l'intégrateur, jamais versé dans son APK.
        tasks.withType<Zip>().matching { it.name == "bundle${cap}Aar" }.configureEach {
            dependsOn(syncVqSdkNativeLibs)
            for ((name, text) in vqSdkLicenses) from(text) { into("licenses"); rename { name } }
        }
        tasks.matching { it.name == "check" }.configureEach { dependsOn(check) }
    }
}

// ---------------------------------------------------------------------------------------------
// Lot pour Maven Central (dépôt Maven local, non signé).
// ---------------------------------------------------------------------------------------------

/**
 * Jar de javadoc minimal, que le portail exige et admet sans contenu
 * (https://central.sonatype.org/publish/requirements/) : Dokka n'est pas dans le cache hors ligne. Il
 * dit où lire la documentation, celle des sources (KDoc) comprise.
 */
val javadocText = tasks.register("javadocText") {
    val out = layout.buildDirectory.file("javadoc-minimal/README.txt")
    val text = """
        com.vorqalux:vorqalux-sdk:$sdkVersion

        This jar holds no generated API documentation. The public classes are documented, in French,
        in the sources jar (KDoc). Guide, in English and French:
        https://github.com/freeKC/VORQALUX/tree/main/docs/sdk
    """.trimIndent() + "\n"
    inputs.property("text", text)
    outputs.file(out)
    doLast { out.get().asFile.writeText(text) }
}

val minimalJavadocJar = tasks.register<Jar>("minimalJavadocJar") {
    archiveClassifier.set("javadoc")
    from(javadocText)
}

/** Révision git du dépôt, inscrite au POM (scm/tag). */
val sourceRevision = providers.exec {
    workingDir = monorepoRoot
    commandLine("git", "rev-parse", "HEAD")
}.standardOutput.asText.map { it.trim() }

/** Un lot vient d'un commit : fichier modifié ou non suivi, refus. */
val checkCleanTree = tasks.register<Exec>("checkCleanTree") {
    workingDir = monorepoRoot
    commandLine("git", "status", "--porcelain")
    val out = ByteArrayOutputStream()
    standardOutput = out
    outputs.upToDateWhen { false }
    doLast { if (out.size() > 0) throw GradleException("lot Maven : arbre git modifié, valider d'abord :\n$out") }
}

val mavenCentralDir = layout.buildDirectory.dir("maven-central")

publishing {
    repositories {
        maven {
            name = "lot"
            url = uri(mavenCentralDir)
        }
    }
    publications {
        register<MavenPublication>("release") {
            groupId = "com.vorqalux"
            artifactId = "vorqalux-sdk"
            version = sdkVersion
            afterEvaluate { from(components["release"]) }
            artifact(minimalJavadocJar)
            pom {
                name.set("VORQALUX SDK for Android")
                description.set(
                    "Experimental Android library that sends and receives files through the light of a screen " +
                        "and a camera, without any network. Kotlin API, native libraries for arm64-v8a and x86_64.",
                )
                url.set("https://vorqalux.com")
                licenses {
                    license {
                        name.set("Apache-2.0")
                        url.set("https://www.apache.org/licenses/LICENSE-2.0.txt")
                        distribution.set("repo")
                    }
                }
                developers {
                    developer {
                        id.set("freeKC")
                        name.set("APROGSYS")
                        organization.set("APROGSYS")
                        organizationUrl.set("https://vorqalux.com")
                    }
                }
                scm {
                    url.set("https://github.com/freeKC/VORQALUX")
                    connection.set("scm:git:https://github.com/freeKC/VORQALUX.git")
                    developerConnection.set("scm:git:https://github.com/freeKC/VORQALUX.git")
                    // Commit d'où vient le lot (dépôt public pour un lot à publier : tools/maven_central.py).
                    tag.set(sourceRevision)
                }
            }
        }
    }
}

// Un lot précédent est effacé d'abord, signatures comprises : elles ne vaudraient plus.
val cleanMavenCentral = tasks.register<Delete>("cleanMavenCentral") {
    dependsOn(checkCleanTree)
    delete(mavenCentralDir)
}
tasks.withType<PublishToMavenRepository>().configureEach { dependsOn(cleanMavenCentral) }

tasks.register("lotMavenCentral") {
    group = "publishing"
    description = "Fabrique le lot Maven Central (non signé) dans build/maven-central."
    dependsOn("publishReleasePublicationToLotRepository", "checkReleaseAarContent")
}

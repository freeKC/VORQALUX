// SDK Kotlin de VORQALUX (paquet com.vorqalux.sdk), squelette de l'étape MIG-10e, EXPÉRIMENTAL :
// classes publiques d'émission et de réception au-dessus des bibliothèques natives
// libvorqalux_tx.so et libvorqalux_rx.so (JNI, ABI 3.3, docs/adr/0018-abi-c-experimentale.md).
// Module séparé : l'application (:app) n'en dépend pas encore (bascule : étape MIG-10f).
// Bibliothèques natives Android (libvorqalux_rx.so et libvorqalux_tx.so, arm64-v8a et x86_64) :
// construites et contrôlées par tools/build-android-sdk-libs.sh dans crates/capi/jniLibs (non suivi
// par git), copiées ici par syncVqSdkNativeLibs, qui refuse un fichier absent ou périmé ; le contenu
// de l'AAR est relu par check<Variante>AarContent. Les essais JVM n'en ont pas besoin : ils chargent
// celles de la machine hôte (variable VQ_SDK_NATIVE_DIR).
import com.android.build.api.artifact.SingleArtifact
import java.io.InputStream
import java.security.MessageDigest
import java.util.zip.ZipFile

plugins {
    id("com.android.library")
}

/** Racine du monorepo (apps/android/sdk -> ../../..). */
val monorepoRoot: File = rootProject.projectDir.resolve("../..").canonicalFile

/** Les quatre bibliothèques de l'AAR, relatives à crates/capi/jniLibs (et à jni/ dans l'AAR). */
val vqSdkLibs = listOf("arm64-v8a", "x86_64").flatMap { abi ->
    listOf("libvorqalux_rx.so", "libvorqalux_tx.so").map { "$abi/$it" }
}

android {
    namespace = "com.vorqalux.sdk"
    compileSdk = 36

    defaultConfig {
        minSdk = 26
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
    val dirs = mutableListOf<String>()

    init {
        file.forEachLine { line ->
            val f = line.trim().split(" ", limit = 3)
            when (f[0]) {
                "biblio" -> libs[f[2]] = f[1]
                "source" -> sources[f[2]] = f[1]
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
 * octet pour octet (SHA-256) à celle du relevé.
 */
abstract class CheckVqSdkAar : DefaultTask() {
    @get:InputFile
    @get:PathSensitive(PathSensitivity.NONE)
    abstract val aar: RegularFileProperty

    @get:InputFile
    @get:PathSensitive(PathSensitivity.NONE)
    abstract val recordFile: RegularFileProperty

    @get:OutputFile
    abstract val report: RegularFileProperty

    @TaskAction
    fun run() {
        val file = aar.get().asFile
        val expected = VqSdkRecord(recordFile.get().asFile).libs.mapKeys { "jni/${it.key}" }
        val lines = mutableListOf("AAR : $file (${file.length()} octets)")
        val errors = mutableListOf<String>()
        ZipFile(file).use { zip ->
            val found = zip.entries().asSequence()
                .filter { !it.isDirectory && (it.name.startsWith("jni/") || it.name.endsWith(".so")) }
                .associate { it.name to VqSha.hex(zip.getInputStream(it)) }
            for ((name, sha) in expected) {
                when (found[name]) {
                    null -> errors += "$name absente"
                    sha -> lines += "$name : SHA-256 $sha, identique au relevé"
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
            description = "Vérifie que l'AAR contient les quatre bibliothèques natives contrôlées, et elles seules."
            aar.set(variant.artifacts.get(SingleArtifact.AAR))
            recordFile.set(monorepoRoot.resolve("crates/capi/jniLibs/empreintes.txt"))
            report.set(layout.buildDirectory.file("reports/vq/aar-${variant.name}.txt"))
        }
        tasks.matching { it.name == "bundle${cap}Aar" || it.name == "assemble$cap" }.configureEach { finalizedBy(check) }
        tasks.matching { it.name == "check" }.configureEach { dependsOn(check) }
    }
}

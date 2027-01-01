import com.android.build.api.artifact.SingleArtifact
import com.android.build.api.variant.BuiltArtifactsLoader
import java.io.ByteArrayOutputStream
import java.nio.ByteBuffer
import java.nio.ByteOrder
import java.util.zip.ZipEntry
import java.util.zip.ZipFile
import javax.xml.parsers.DocumentBuilderFactory

plugins {
    alias(libs.plugins.android.application)
    alias(libs.plugins.kotlin.compose)
    alias(libs.plugins.kotlin.serialization)
}

/** ABI livrées : téléphone (arm64-v8a) et émulateur (x86_64). */
val vqAbis = listOf("arm64-v8a", "x86_64")

/** Racine du monorepo (apps/android/app -> ../../..). */
val monorepoRoot: File = rootProject.projectDir.resolve("../..").canonicalFile

android {
    namespace = "com.vorqalux.receiver"
    compileSdk = 36

    defaultConfig {
        // Identifiant public de l'application (IND-I2-13, 2026-12-13 ; com.vorqalux.receiver avant).
        // Le namespace et les paquets Kotlin restent com.vorqalux.receiver : les symboles JNI
        // Java_com_vorqalux_receiver_* des bibliothèques natives en dépendent.
        applicationId = "com.vorqalux.app"
        minSdk = 26
        targetSdk = 36
        versionCode = 9
        versionName = "0.3.5"
        ndk {
            abiFilters += vqAbis
        }
    }

    buildTypes {
        getByName("debug") {
            // Signée avec la clé de débogage locale (~/.android/debug.keystore) : aucune signature
            // de production n'est inventée.
            isDebuggable = true
            // Installée À CÔTÉ de la version publiée (com.vorqalux.app), sans la désinstaller ni
            // toucher à ses données ; nom « VORQALUX debug » (src/debug/res/values/strings.xml).
            // Le namespace et les paquets Kotlin (com.vorqalux.receiver, symboles JNI) ne changent pas.
            applicationIdSuffix = ".debug"
        }
        getByName("release") {
            isMinifyEnabled = false
        }
    }

    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }

    buildFeatures {
        compose = true
        buildConfig = true
    }

    packaging {
        jniLibs {
            // .so non compressées et alignées sur 16 Kio dans l'APK (chargées directement depuis
            // l'APK, android:extractNativeLibs implicite à false). Vérifié par zipalign -P 16.
            useLegacyPackaging = false
        }
    }

    lint {
        abortOnError = true
        warningsAsErrors = false
        checkReleaseBuilds = true
        // Les versions sont épinglées volontairement (catalogue) : pas d'alerte « nouvelle version ».
        disable += listOf("GradleDependency", "NewerVersionAvailable", "AndroidGradlePluginVersion")
    }

    testOptions {
        unitTests.isReturnDefaultValues = false
    }
}

dependencies {
    // Réception et émission de l'application : le SDK public, avec ses bibliothèques natives
    // (libvorqalux_rx.so, libvorqalux_tx.so, copiées et contrôlées par :sdk:syncVqSdkNativeLibs).
    implementation(project(":sdk"))
    implementation(libs.androidx.core.ktx)
    implementation(libs.androidx.activity.compose)
    implementation(libs.androidx.lifecycle.runtime.compose)
    implementation(libs.androidx.lifecycle.viewmodel.compose)
    implementation(platform(libs.androidx.compose.bom))
    implementation(libs.androidx.compose.ui)
    implementation(libs.androidx.compose.ui.graphics)
    implementation(libs.androidx.compose.foundation)
    implementation(libs.androidx.compose.material3)
    implementation(libs.kotlinx.serialization.json)
    implementation(libs.kotlinx.coroutines.android)
    testImplementation(libs.junit)
}

// Essais JVM de l'application sur les vraies bibliothèques du SDK de la machine hôte (SdkLoopbackTest) :
// dossier donné par VQ_SDK_NATIVE_DIR, comme pour :sdk ; absent, ces essais-là sont ignorés.
tasks.withType<Test>().configureEach {
    systemProperty("vorqalux.sdk.native.dir", System.getenv("VQ_SDK_NATIVE_DIR") ?: "")
}

// ---------------------------------------------------------------------------------------------
// Ancien pont de réception vq-ffi (crates/ffi/jniLibs/<abi>/libvq_ffi.so), gardé pour le profil P0 et
// pour les outils de débogage (banc de rejeu, essais à plusieurs caméras).
// ---------------------------------------------------------------------------------------------

/**
 * Copie la bibliothèque [libName] de chaque ABI vers un répertoire généré, après contrôle :
 * fichier ELF64 de la bonne architecture, chaque segment PT_LOAD aligné sur au moins 16 Kio, et
 * symboles JNI exportés (.dynsym) de préfixe [jniPrefix] identiques aux `external fun` déclarées
 * dans le fichier Kotlin du contrat (NativeCore.kt ; même contrôle que le nombre attendu du script
 * tools/build-android-libs.sh, mais par nom).
 */
abstract class SyncVqNativeLibs : DefaultTask() {
    @get:InputDirectory
    @get:PathSensitive(PathSensitivity.RELATIVE)
    abstract val sourceDir: DirectoryProperty

    @get:InputFile
    @get:PathSensitive(PathSensitivity.NONE)
    abstract val nativeCoreKt: RegularFileProperty

    @get:Input
    abstract val abis: ListProperty<String>

    /** Nom du fichier (libvq_ffi.so). */
    @get:Input
    abstract val libName: Property<String>

    /** Préfixe des symboles JNI de la classe Kotlin du contrat. */
    @get:Input
    abstract val jniPrefix: Property<String>

    /** Script de construction cité dans les messages d'erreur. */
    @get:Input
    abstract val buildScript: Property<String>

    @get:OutputDirectory
    abstract val outputDir: DirectoryProperty

    @TaskAction
    fun run() {
        val out = outputDir.get().asFile
        out.deleteRecursively()
        val prefix = jniPrefix.get()
        val lib = libName.get()
        val declared = Regex("""external\s+fun\s+(\w+)\s*\(""").findAll(nativeCoreKt.get().asFile.readText())
            .map { prefix + it.groupValues[1] }.toSortedSet()
        if (declared.isEmpty()) throw GradleException("aucune external fun dans ${nativeCoreKt.get().asFile}")
        for (abi in abis.get()) {
            val src = sourceDir.get().asFile.resolve("$abi/$lib")
            if (!src.isFile) {
                throw GradleException(
                    "$lib absente pour $abi ($src). Lancer ${buildScript.get()} " +
                        "ou ./gradlew assembleDebug -Pvq.buildNative=true",
                )
            }
            checkElf(src, abi)
            val exported = jniSymbols(src, prefix)
            if (exported != declared) {
                throw GradleException(
                    "$src : symboles JNI exportés ≠ ${nativeCoreKt.get().asFile.name}\n" +
                        "  absents de la .so : ${(declared - exported).sorted()}\n" +
                        "  non déclarés en Kotlin : ${(exported - declared).sorted()}\n" +
                        "Recompiler avec ${buildScript.get()}.",
                )
            }
            val dst = out.resolve("$abi/$lib")
            dst.parentFile.mkdirs()
            src.copyTo(dst, overwrite = true)
            logger.lifecycle(
                "$lib $abi : ${src.length()} octets, segments LOAD alignés ≥ 16 Kio, " +
                    "${exported.size} symboles JNI = ${nativeCoreKt.get().asFile.name}",
            )
        }
    }

    /** Symboles définis de .dynsym commençant par [prefix] (ELF64 petit-boutiste). */
    private fun jniSymbols(f: File, prefix: String): Set<String> {
        val b = ByteBuffer.wrap(f.readBytes()).order(ByteOrder.LITTLE_ENDIAN)
        val shoff = b.getLong(0x28).toInt()
        val shentsize = b.getShort(0x3A).toInt() and 0xffff
        val shnum = b.getShort(0x3C).toInt() and 0xffff
        fun sh(i: Int) = shoff + i * shentsize
        val dynsym = (0 until shnum).firstOrNull { b.getInt(sh(it) + 4) == 11 } // SHT_DYNSYM
            ?: throw GradleException("$f : aucune section .dynsym")
        val symOff = b.getLong(sh(dynsym) + 0x18).toInt()
        val symSize = b.getLong(sh(dynsym) + 0x20).toInt()
        val strtab = b.getInt(sh(dynsym) + 0x28)
        val strOff = b.getLong(sh(strtab) + 0x18).toInt()
        val out = sortedSetOf<String>()
        var p = symOff
        while (p + 24 <= symOff + symSize) {
            val nameOff = b.getInt(p)
            val shndx = b.getShort(p + 6).toInt() and 0xffff
            if (shndx != 0) {
                var e = strOff + nameOff
                val sb = StringBuilder()
                while (b.get(e).toInt() != 0) sb.append(b.get(e++).toInt().toChar())
                val name = sb.toString()
                if (name.startsWith(prefix)) out += name
            }
            p += 24
        }
        return out
    }

    private fun checkElf(f: File, abi: String) {
        val b = ByteBuffer.wrap(f.readBytes()).order(ByteOrder.LITTLE_ENDIAN)
        val magic = byteArrayOf(0x7f, 'E'.code.toByte(), 'L'.code.toByte(), 'F'.code.toByte())
        for (i in 0 until 4) if (b.get(i) != magic[i]) throw GradleException("$f : pas un fichier ELF")
        if (b.get(4).toInt() != 2) throw GradleException("$f : ELF 32 bits inattendu")
        val machine = b.getShort(0x12).toInt() and 0xffff
        val expected = when (abi) {
            "arm64-v8a" -> 183 // EM_AARCH64
            "x86_64" -> 62 // EM_X86_64
            else -> throw GradleException("ABI non prévue : $abi")
        }
        if (machine != expected) throw GradleException("$f : e_machine $machine, attendu $expected ($abi)")
        val phoff = b.getLong(0x20).toInt()
        val phentsize = b.getShort(0x36).toInt() and 0xffff
        val phnum = b.getShort(0x38).toInt() and 0xffff
        var loads = 0
        for (k in 0 until phnum) {
            val base = phoff + k * phentsize
            if (b.getInt(base) == 1) { // PT_LOAD
                loads++
                val align = b.getLong(base + 0x30)
                if (align < 16384) throw GradleException("$f : segment LOAD aligné sur $align octets (< 16 Kio)")
            }
        }
        if (loads == 0) throw GradleException("$f : aucun segment LOAD")
    }
}

val buildVqNativeLibs = tasks.register<Exec>("buildVqNativeLibs") {
    group = "vorqalux"
    description = "Recompile libvq_ffi.so (arm64-v8a, x86_64) via tools/build-android-libs.sh."
    workingDir = monorepoRoot
    commandLine("bash", "tools/build-android-libs.sh")
}

val syncVqNativeLibs = tasks.register<SyncVqNativeLibs>("syncVqNativeLibs") {
    group = "vorqalux"
    description = "Copie et contrôle libvq_ffi.so depuis crates/ffi/jniLibs."
    sourceDir.set(monorepoRoot.resolve("crates/ffi/jniLibs"))
    nativeCoreKt.set(layout.projectDirectory.file("src/main/java/com/vorqalux/receiver/core/NativeCore.kt"))
    abis.set(vqAbis)
    libName.set("libvq_ffi.so")
    jniPrefix.set("Java_com_vorqalux_receiver_core_NativeCore_")
    buildScript.set("tools/build-android-libs.sh")
    outputDir.set(layout.buildDirectory.dir("generated/vqJniLibs"))
    if (providers.gradleProperty("vq.buildNative").orNull == "true") {
        dependsOn(buildVqNativeLibs)
    }
}

// ---------------------------------------------------------------------------------------------
// Avis de licence des bibliothèques natives du SDK. L'AAR les porte à côté de son code, sans les verser
// dans l'application : ils sont repris ici, tels quels, dans assets/licenses/ de l'APK.
// ---------------------------------------------------------------------------------------------

/** Nom sous assets/licenses/, puis fichier d'origine : la même liste que l'AAR (sdk/build.gradle.kts). */
val vqSdkLicenses = mapOf(
    "LICENSE.txt" to "apps/desktop/installer/LICENSE.txt",
    "NOTICE.txt" to "apps/desktop/installer/NOTICE.txt",
    "THIRD_PARTY_NOTICES_vorqalux_rx.txt" to "apps/android/sdk/licenses/THIRD_PARTY_NOTICES_vorqalux_rx.txt",
    "THIRD_PARTY_NOTICES_vorqalux_tx.txt" to "apps/android/sdk/licenses/THIRD_PARTY_NOTICES_vorqalux_tx.txt",
    "COPYRIGHT-library.html" to "crates/capi/jniLibs/COPYRIGHT-library.html",
)

/** Copie les avis de licence vers un répertoire d'assets généré ; échoue s'il en manque un. */
abstract class SyncVqLicenses : DefaultTask() {
    /** Nom sous licenses/, puis chemin du fichier d'origine. */
    @get:Input
    abstract val licenses: MapProperty<String, String>

    @get:InputFiles
    @get:PathSensitive(PathSensitivity.NONE)
    abstract val files: ConfigurableFileCollection

    @get:OutputDirectory
    abstract val outputDir: DirectoryProperty

    @TaskAction
    fun run() {
        val out = outputDir.get().asFile
        out.deleteRecursively()
        for ((name, path) in licenses.get()) {
            val src = File(path)
            if (!src.isFile) throw GradleException("avis de licence absent : $src (tools/build-android-sdk-libs.sh)")
            src.copyTo(out.resolve("licenses/$name"))
        }
    }
}

val syncVqLicenses = tasks.register<SyncVqLicenses>("syncVqLicenses") {
    group = "vorqalux"
    description = "Copie les avis de licence des bibliothèques du SDK dans les assets de l'application."
    val sources = vqSdkLicenses.mapValues { monorepoRoot.resolve(it.value) }
    licenses.set(sources.mapValues { it.value.path })
    files.from(sources.values)
    outputDir.set(layout.buildDirectory.dir("generated/vqLicenses"))
}

// ---------------------------------------------------------------------------------------------
// Contrôle « zéro réseau » du manifeste FUSIONNÉ et de l'APK final (DOSSIER §1.1, Q33, T06).
// ---------------------------------------------------------------------------------------------

/**
 * Échoue si le manifeste fusionné ou l'APK déclarent une permission hors liste blanche (en
 * particulier INTERNET / ACCESS_NETWORK_STATE, qu'une dépendance pourrait ajouter par fusion),
 * si allowBackup n'est pas false, si une bibliothèque attendue manque ou est compressée, si un avis de
 * licence manque, ou si l'APK n'est pas aligné pour des pages de 16 Kio (zipalign -c -P 16).
 */
abstract class CheckVqApkPolicy : DefaultTask() {
    @get:InputFile
    @get:PathSensitive(PathSensitivity.NONE)
    abstract val mergedManifest: RegularFileProperty

    @get:InputFiles
    @get:PathSensitive(PathSensitivity.NONE)
    abstract val apkFolder: DirectoryProperty

    @get:Internal
    abstract val artifactsLoader: Property<BuiltArtifactsLoader>

    @get:Input
    abstract val buildToolsDir: Property<String>

    @get:Input
    abstract val allowedPermissions: ListProperty<String>

    @get:Input
    abstract val abis: ListProperty<String>

    /** Bibliothèques natives attendues dans l'APK, non compressées. */
    @get:Input
    abstract val nativeLibs: ListProperty<String>

    /** Avis de licence attendus dans l'APK, sous assets/licenses/. */
    @get:Input
    abstract val licenses: ListProperty<String>

    @get:OutputFile
    abstract val report: RegularFileProperty

    @TaskAction
    fun run() {
        val forbidden = setOf(
            "android.permission.INTERNET",
            "android.permission.ACCESS_NETWORK_STATE",
            "android.permission.ACCESS_WIFI_STATE",
            "android.permission.CHANGE_NETWORK_STATE",
            "android.permission.CHANGE_WIFI_STATE",
            "android.permission.BLUETOOTH",
            "android.permission.BLUETOOTH_CONNECT",
            "android.permission.BLUETOOTH_SCAN",
            "android.permission.BLUETOOTH_ADVERTISE",
            "android.permission.NEARBY_WIFI_DEVICES",
            "android.permission.RECORD_AUDIO",
        )
        val allowed = allowedPermissions.get().toSet()
        val lines = mutableListOf<String>()
        val errors = mutableListOf<String>()

        // 1. Manifeste fusionné.
        val manifestFile = mergedManifest.get().asFile
        val doc = DocumentBuilderFactory.newInstance().apply { isNamespaceAware = true }
            .newDocumentBuilder().parse(manifestFile)
        val ns = "http://schemas.android.com/apk/res/android"
        val manifestPerms = mutableListOf<String>()
        for (tag in listOf("uses-permission", "uses-permission-sdk-23", "permission")) {
            val nodes = doc.getElementsByTagName(tag)
            for (i in 0 until nodes.length) {
                val e = nodes.item(i) as org.w3c.dom.Element
                val name = e.getAttributeNS(ns, "name")
                if (tag == "permission") {
                    lines += "manifeste fusionné : <permission> déclarée $name"
                    continue
                }
                manifestPerms += name
            }
        }
        lines += "manifeste fusionné ($manifestFile) : ${manifestPerms.sorted()}"
        for (p in manifestPerms) {
            if (p in forbidden) errors += "manifeste fusionné : permission interdite $p"
            else if (p !in allowed) errors += "manifeste fusionné : permission hors liste blanche $p"
        }
        val app = doc.getElementsByTagName("application").item(0) as org.w3c.dom.Element
        val allowBackup = app.getAttributeNS(ns, "allowBackup")
        lines += "application android:allowBackup=$allowBackup"
        if (allowBackup != "false") errors += "android:allowBackup doit valoir false (vu « $allowBackup »)"
        for (tag in listOf("activity", "service", "receiver", "provider")) {
            val nodes = doc.getElementsByTagName(tag)
            for (i in 0 until nodes.length) {
                val e = nodes.item(i) as org.w3c.dom.Element
                lines += "composant $tag : ${e.getAttributeNS(ns, "name")} exported=${e.getAttributeNS(ns, "exported")}"
            }
        }

        // 2. APK final.
        val built = artifactsLoader.get().load(apkFolder.get())
            ?: throw GradleException("APK introuvable dans ${apkFolder.get()}")
        val exe = if (System.getProperty("os.name").lowercase().contains("windows")) ".exe" else ""
        val aapt2 = File(buildToolsDir.get(), "aapt2$exe")
        val zipalign = File(buildToolsDir.get(), "zipalign$exe")
        for (element in built.elements) {
            val apk = File(element.outputFile)
            lines += "APK : $apk (${apk.length()} octets)"
            val dump = runTool(listOf(aapt2.path, "dump", "permissions", apk.path))
            if (dump.first != 0) errors += "aapt2 dump permissions a échoué (${dump.first}) : ${dump.second}"
            val apkPerms = Regex("uses-permission(?:-sdk-23)?: name='([^']+)'").findAll(dump.second)
                .map { it.groupValues[1] }.toList()
            lines += "aapt2 dump permissions : ${apkPerms.sorted()}"
            if (dump.second.contains("android.permission.INTERNET")) {
                errors += "APK : la permission INTERNET apparaît dans aapt2 dump permissions"
            }
            for (p in apkPerms) {
                if (p in forbidden) errors += "APK : permission interdite $p"
                else if (p !in allowed) errors += "APK : permission hors liste blanche $p"
            }
            ZipFile(apk).use { zip ->
                for (abi in abis.get()) for (lib in nativeLibs.get()) {
                    val entry = zip.getEntry("lib/$abi/$lib")
                    if (entry == null) {
                        errors += "APK : lib/$abi/$lib absente"
                    } else {
                        lines += "lib/$abi/$lib : ${entry.size} octets, " +
                            if (entry.method == ZipEntry.STORED) "non compressée" else "COMPRESSÉE"
                        if (entry.method != ZipEntry.STORED) errors += "APK : lib/$abi/$lib compressée"
                    }
                }
                for (name in licenses.get()) {
                    if (zip.getEntry("assets/licenses/$name") == null) errors += "APK : assets/licenses/$name absent"
                    else lines += "assets/licenses/$name : présent"
                }
            }
            val align = runTool(listOf(zipalign.path, "-c", "-P", "16", "-v", "4", apk.path))
            val verdict = align.second.lines().lastOrNull { it.isNotBlank() } ?: ""
            lines += "zipalign -c -P 16 -v 4 : code ${align.first}, $verdict"
            if (align.first != 0) errors += "zipalign -P 16 : APK non aligné pour des pages de 16 Kio"
        }

        val out = report.get().asFile
        out.parentFile.mkdirs()
        out.writeText((lines + errors.map { "ÉCHEC : $it" }).joinToString("\n") + "\n")
        lines.forEach { logger.lifecycle(it) }
        if (errors.isNotEmpty()) {
            throw GradleException("Politique APK VORQALUX non respectée :\n" + errors.joinToString("\n"))
        }
        logger.lifecycle("Politique APK : OK (aucune permission réseau, allowBackup=false, .so alignées 16 Kio)")
    }

    private fun runTool(cmd: List<String>): Pair<Int, String> {
        val p = ProcessBuilder(cmd).redirectErrorStream(true).start()
        val buf = ByteArrayOutputStream()
        p.inputStream.copyTo(buf)
        val code = p.waitFor()
        return code to buf.toString(Charsets.UTF_8)
    }
}

androidComponents {
    onVariants { variant ->
        variant.sources.jniLibs?.addGeneratedSourceDirectory(syncVqNativeLibs, SyncVqNativeLibs::outputDir)
        variant.sources.assets?.addGeneratedSourceDirectory(syncVqLicenses, SyncVqLicenses::outputDir)

        val cap = variant.name.replaceFirstChar { it.uppercase() }
        val check = tasks.register<CheckVqApkPolicy>("check${cap}ApkPolicy") {
            group = "verification"
            description = "Vérifie permissions (manifeste fusionné + APK), allowBackup et alignement 16 Kio."
            mergedManifest.set(variant.artifacts.get(SingleArtifact.MERGED_MANIFEST))
            apkFolder.set(variant.artifacts.get(SingleArtifact.APK))
            artifactsLoader.set(variant.artifacts.getBuiltArtifactsLoader())
            buildToolsDir.set(
                androidComponents.sdkComponents.sdkDirectory.map {
                    it.dir("build-tools/${android.buildToolsVersion}").asFile.path
                },
            )
            allowedPermissions.add("android.permission.CAMERA")
            // Ajoutée par androidx.core (récepteurs dynamiques non exportés) : niveau signature,
            // propre à l'application, sans accès réseau.
            allowedPermissions.add(variant.applicationId.map { "$it.DYNAMIC_RECEIVER_NOT_EXPORTED_PERMISSION" })
            abis.set(vqAbis)
            nativeLibs.set(listOf("libvq_ffi.so", "libvorqalux_rx.so", "libvorqalux_tx.so"))
            licenses.set(vqSdkLicenses.keys.toList())
            report.set(layout.buildDirectory.file("reports/vq/apk-policy-${variant.name}.txt"))
        }
        tasks.matching { it.name == "assemble$cap" }.configureEach { finalizedBy(check) }
        tasks.matching { it.name == "check" }.configureEach { dependsOn(check) }
    }
}

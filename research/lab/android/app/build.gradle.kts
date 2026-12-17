import com.android.build.api.artifact.SingleArtifact
import com.android.build.api.variant.BuiltArtifactsLoader
import java.io.ByteArrayOutputStream
import java.util.zip.ZipFile
import javax.xml.parsers.DocumentBuilderFactory

plugins {
    alias(libs.plugins.android.application)
}

android {
    namespace = "com.vorqalux.lab"
    compileSdk = 36

    defaultConfig {
        applicationId = "com.vorqalux.lab"
        // API 29 : statut thermique (PowerManager) ; API 30 : marge thermique, ratio de zoom.
        minSdk = 29
        targetSdk = 36
        versionCode = 1
        versionName = "0.1.0"
    }

    buildTypes {
        getByName("debug") {
            // Signée avec la clé de débogage locale ; débogable pour `run-as` (rapatriement).
            isDebuggable = true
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
        buildConfig = true
    }

    lint {
        abortOnError = true
        warningsAsErrors = false
        checkReleaseBuilds = true
        // Versions épinglées volontairement (catalogue) : pas d'alerte « nouvelle version ».
        disable += listOf("GradleDependency", "NewerVersionAvailable", "AndroidGradlePluginVersion")
    }

    testOptions {
        unitTests.isReturnDefaultValues = false
    }
}

dependencies {
    // Aucune dépendance d'exécution hors bibliothèque standard Kotlin (ajoutée par AGP).
    testImplementation(libs.junit)
}

// ---------------------------------------------------------------------------------------------
// Contrôle de politique du manifeste FUSIONNÉ et de l'APK final (même règle que apps/android).
// ---------------------------------------------------------------------------------------------

/**
 * Échoue si le manifeste fusionné ou l'APK déclarent une permission hors liste blanche (seule
 * CAMERA est admise ; en particulier aucune permission réseau), si allowBackup n'est pas false,
 * si l'APK contient une bibliothèque native (aucune n'est prévue) ou s'il n'est pas aligné pour
 * des pages de 16 Kio (zipalign -c -P 16).
 */
abstract class CheckLabApkPolicy : DefaultTask() {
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
            "android.permission.WRITE_EXTERNAL_STORAGE",
            "android.permission.READ_EXTERNAL_STORAGE",
            "android.permission.MANAGE_EXTERNAL_STORAGE",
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
                val natives = zip.entries().asSequence().map { it.name }.filter { it.startsWith("lib/") }.toList()
                lines += "bibliothèques natives : ${if (natives.isEmpty()) "aucune" else natives.joinToString()}"
                if (natives.isNotEmpty()) errors += "APK : bibliothèque native inattendue ${natives.joinToString()}"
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
            throw GradleException("Politique APK VORQALUX Lab non respectée :\n" + errors.joinToString("\n"))
        }
        logger.lifecycle("Politique APK : OK (CAMERA seule, aucune permission réseau, allowBackup=false)")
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
        val cap = variant.name.replaceFirstChar { it.uppercase() }
        val check = tasks.register<CheckLabApkPolicy>("check${cap}ApkPolicy") {
            group = "verification"
            description = "Vérifie permissions (manifeste fusionné + APK), allowBackup, absence de .so, alignement 16 Kio."
            mergedManifest.set(variant.artifacts.get(SingleArtifact.MERGED_MANIFEST))
            apkFolder.set(variant.artifacts.get(SingleArtifact.APK))
            artifactsLoader.set(variant.artifacts.getBuiltArtifactsLoader())
            buildToolsDir.set(
                androidComponents.sdkComponents.sdkDirectory.map {
                    it.dir("build-tools/${android.buildToolsVersion}").asFile.path
                },
            )
            allowedPermissions.add("android.permission.CAMERA")
            report.set(layout.buildDirectory.file("reports/vq/apk-policy-${variant.name}.txt"))
        }
        tasks.matching { it.name == "assemble$cap" }.configureEach { finalizedBy(check) }
        tasks.matching { it.name == "check" }.configureEach { dependsOn(check) }
    }
}

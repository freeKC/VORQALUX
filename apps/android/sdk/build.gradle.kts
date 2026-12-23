// SDK Kotlin de VORQALUX (paquet com.vorqalux.sdk), squelette de l'étape MIG-10e, EXPÉRIMENTAL :
// classes publiques d'émission et de réception au-dessus des bibliothèques natives
// libvorqalux_tx.so et libvorqalux_rx.so (JNI, ABI 3.2, docs/adr/0018-abi-c-experimentale.md).
// Module séparé : l'application (:app) n'en dépend pas encore (bascule : étape MIG-10f).
// Bibliothèques natives Android : emplacement prévu src/main/jniLibs/<abi>/libvorqalux_rx.so et
// libvorqalux_tx.so (source par défaut d'AGP), PAS encore construites ni copiées (voir README.md) ;
// les essais JVM chargent celles de la machine hôte (variable VQ_SDK_NATIVE_DIR).
plugins {
    id("com.android.library")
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
}

dependencies {
    testImplementation(libs.junit)
}

// Essais JVM sur les vraies bibliothèques de la machine hôte (vorqalux_rx, vorqalux_tx construites
// par cargo pour Windows ou Linux) : dossier donné par VQ_SDK_NATIVE_DIR ; absent, essais ignorés.
tasks.withType<Test>().configureEach {
    systemProperty("vorqalux.sdk.native.dir", System.getenv("VQ_SDK_NATIVE_DIR") ?: "")
}

// Fichier racine : déclare les plugins (versions dans gradle/libs.versions.toml).
// AGP 9 compile Kotlin lui-même (« built-in Kotlin ») : le plugin org.jetbrains.kotlin.android
// n'est pas appliqué. Les plugins Compose et serialization alignent le KGP sur `kotlin`.
plugins {
    alias(libs.plugins.android.application) apply false
    alias(libs.plugins.kotlin.compose) apply false
    alias(libs.plugins.kotlin.serialization) apply false
}

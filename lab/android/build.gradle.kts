// Fichier racine. AGP 9 compile Kotlin lui-même (« built-in Kotlin ») : le plugin
// org.jetbrains.kotlin.android n'est pas appliqué. La version du compilateur Kotlin (KGP) est
// épinglée par le classpath du script de build, comme le prévoit AGP 9 : kotlin = 2.4.21
// (gradle/libs.versions.toml), identique à apps/android.
buildscript {
    repositories {
        mavenCentral()
    }
    dependencies {
        classpath(libs.kotlin.gradle.plugin)
    }
}

plugins {
    alias(libs.plugins.android.application) apply false
}

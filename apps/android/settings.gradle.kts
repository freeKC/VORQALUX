// VORQALUX Receiver : projet Gradle de l'application Android.
// Le réseau ne sert qu'au build, pour les dépôts Maven google() et mavenCentral().
pluginManagement {
    repositories {
        google {
            content {
                includeGroupByRegex("com\\.android.*")
                includeGroupByRegex("com\\.google.*")
                includeGroupByRegex("androidx.*")
            }
        }
        mavenCentral()
    }
}

dependencyResolutionManagement {
    repositoriesMode.set(RepositoriesMode.FAIL_ON_PROJECT_REPOS)
    repositories {
        google()
        mavenCentral()
    }
}

rootProject.name = "vorqalux-receiver"
include(":app")
// SDK Kotlin neutre (com.vorqalux.sdk, MIG-10e) : module séparé, dont l'application ne dépend pas
// encore (bascule : MIG-10f).
include(":sdk")

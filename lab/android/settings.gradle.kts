// VORQALUX Lab Capture : projet Gradle autonome (indépendant de apps/android).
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

rootProject.name = "vorqalux-lab-capture"
include(":app")

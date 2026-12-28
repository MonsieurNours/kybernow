// L'écran d'essai du bloc sur Android, hors de l'app livrée (tools/bloc/android/essai.sh).
pluginManagement { repositories { google(); mavenCentral(); gradlePluginPortal() } }
dependencyResolutionManagement {
    repositoriesMode.set(RepositoriesMode.FAIL_ON_PROJECT_REPOS)
    repositories { google(); mavenCentral() }
    versionCatalogs { create("libs") { from(files("../../../apps/android/gradle/libs.versions.toml")) } }
}
rootProject.name = "EssaiBloc"
include(":app")

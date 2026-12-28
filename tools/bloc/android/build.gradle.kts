plugins {
    alias(libs.plugins.android.application) apply false
    alias(libs.plugins.kotlin.android) apply false
    alias(libs.plugins.kotlin.compose) apply false
}
// Tout ce qui est produit va dans le dossier donné, jamais dans le dépôt.
val sortie = file(providers.gradleProperty("sortie").get())
subprojects { layout.buildDirectory.set(sortie.resolve(name)) }

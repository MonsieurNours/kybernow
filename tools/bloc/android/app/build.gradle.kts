plugins {
    alias(libs.plugins.android.application)
    alias(libs.plugins.kotlin.android)
    alias(libs.plugins.kotlin.compose)
}
val depot = rootDir.resolve("../../..")
val sortie = file(providers.gradleProperty("sortie").get())
android {
    namespace = "fr.leslignesclaires.essaibloc"
    compileSdk = 36
    defaultConfig { applicationId = "fr.leslignesclaires.essaibloc"; minSdk = 29; targetSdk = 36; versionCode = 1; versionName = "essai" }
    compileOptions { sourceCompatibility = JavaVersion.VERSION_17; targetCompatibility = JavaVersion.VERSION_17 }
    buildFeatures { compose = true }
    sourceSets["main"].apply {
        // Les vrais fichiers de l'app, et les images des produits réunies par essai.sh.
        java.srcDir(depot.resolve("apps/android/app/src/main/java/fr/leslignesclaires/kybernow/block"))
        java.srcDir(depot.resolve("brand/v3/produits/kotlin"))
        assets.srcDir(sortie.resolve("assets"))
        jniLibs.srcDir(sortie.resolve("jniLibs"))
    }
}
kotlin { compilerOptions { jvmTarget.set(org.jetbrains.kotlin.gradle.dsl.JvmTarget.JVM_17) } }
dependencies {
    implementation(platform(libs.compose.bom))
    implementation(libs.compose.ui)
    implementation(libs.compose.foundation)
    implementation(libs.androidx.activity.compose)
}

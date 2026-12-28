// L'app KyberNow Link : une seule app pour le téléphone, la tablette, le
// téléviseur et la console portable. La bibliothèque native (libkybernow.so,
// cœur Rust et pont JNI) vient de scripts/build-native.sh, dans
// src/main/jniLibs/<abi>/.

plugins {
    alias(libs.plugins.android.application)
    alias(libs.plugins.kotlin.android)
    alias(libs.plugins.kotlin.compose)
    // Captures des écrans sans appareil (Robolectric, rendu natif) : ./gradlew recordRoborazziDebug.
    alias(libs.plugins.roborazzi)
}

// Même numéro de version que tout KyberNow (apps/Cargo.toml).
val kyberNowVersion: String = rootDir.resolve("../Cargo.toml").readLines()
    .first { it.trim().startsWith("version = ") }
    .substringAfter('"').substringBefore('"')
val versionParts = kyberNowVersion.split('.').map { it.toIntOrNull() ?: 0 }

android {
    namespace = "fr.leslignesclaires.kybernow"
    compileSdk = 36

    defaultConfig {
        applicationId = "fr.leslignesclaires.kybernow"
        // Android 10 : la Freebox Player Pop. Ce qui demande Android 11 est protégé (`Build.VERSION_CODES.R`).
        minSdk = 29
        targetSdk = 36
        versionCode = versionParts[0] * 10000 + versionParts[1] * 100 + versionParts[2]
        versionName = kyberNowVersion
        ndk { abiFilters += listOf("arm64-v8a", "armeabi-v7a", "x86_64") }
        // Mises à jour par GitHub (update/Updates.kt) : oui partout, sauf la version Google Play.
        buildConfigField("boolean", "SELF_UPDATE", "true")
        // APK d'essai (scripts/release-apk.sh --essai) : son nom dans « À propos » et au journal ; vide partout ailleurs.
        val trial = System.getenv("KYBERNOW_ESSAI").orEmpty().filter { it.isLetterOrDigit() || it in " .-_" }
        buildConfigField("String", "TRIAL", "\"$trial\"")
    }

    // Signature de publication : keystore donné par l'environnement
    // (scripts/release-apk.sh) ; sans lui, l'APK de publication n'est pas signé.
    val keystore = System.getenv("KYBERNOW_ANDROID_KEYSTORE")
    if (keystore != null) {
        signingConfigs.create("release") {
            storeFile = file(keystore)
            storePassword = System.getenv("KYBERNOW_ANDROID_KEYSTORE_PASSWORD")
            keyAlias = System.getenv("KYBERNOW_ANDROID_KEY_ALIAS") ?: "kybernow"
            keyPassword = System.getenv("KYBERNOW_ANDROID_KEY_PASSWORD") ?: System.getenv("KYBERNOW_ANDROID_KEYSTORE_PASSWORD")
        }
    }

    buildTypes {
        release {
            isMinifyEnabled = true
            isShrinkResources = true
            proguardFiles(getDefaultProguardFile("proguard-android-optimize.txt"), "proguard-rules.pro")
            if (keystore != null) signingConfig = signingConfigs.getByName("release")
        }
        // Version Google Play (./gradlew :app:bundlePlay, scripts/release-play.sh) : comme la
        // publication, mais sans mise à jour par GitHub ni autorisation d'installer des apps
        // (règlement Play : une app ne se met à jour que par Play). Manifeste : src/play/.
        create("play") {
            initWith(getByName("release"))
            matchingFallbacks += "release"
            buildConfigField("boolean", "SELF_UPDATE", "false")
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
    // Les couleurs et les tracés de la 0.90 (KnTokens), lus là où ils sont produits.
    sourceSets["main"].java.srcDir(rootDir.resolve("../../brand/v3/produits/kotlin"))
    packaging {
        jniLibs.useLegacyPackaging = false
    }
    testOptions {
        unitTests.isIncludeAndroidResources = true
    }
}

kotlin {
    compilerOptions { jvmTarget.set(org.jetbrains.kotlin.gradle.dsl.JvmTarget.JVM_17) }
}

dependencies {
    implementation(libs.androidx.core.ktx)
    implementation(libs.androidx.appcompat)
    implementation(libs.androidx.activity.compose)
    implementation(libs.androidx.lifecycle.runtime.compose)
    implementation(platform(libs.compose.bom))
    implementation(libs.compose.ui)
    implementation(libs.compose.foundation)
    implementation(libs.compose.material3)
    implementation(libs.tvprovider)
    implementation(libs.camera.camera2)
    implementation(libs.camera.lifecycle)
    implementation(libs.camera.view)
    implementation(libs.zxing.core)
    implementation(libs.jmdns)

    testImplementation(libs.junit)
    testImplementation(libs.robolectric)
    testImplementation(libs.roborazzi)
    testImplementation(libs.roborazzi.compose)
    testImplementation(platform(libs.compose.bom))
    testImplementation(libs.compose.ui.test.junit4)
    debugImplementation(libs.compose.ui.test.manifest)
}

// Sans libkybernow.so l'app s'installe mais meurt au lancement
// (UnsatisfiedLinkError) : on refuse de construire.
val checkNativeLibrary by tasks.registering {
    val jniLibs = layout.projectDirectory.dir("src/main/jniLibs")
    doLast {
        val found = jniLibs.asFile.listFiles()?.filter { it.resolve("libkybernow.so").isFile }?.map { it.name } ?: emptyList()
        if (found.isEmpty()) {
            throw GradleException(
                "libkybernow.so absente de app/src/main/jniLibs : lancez d'abord apps/android/scripts/build-native.sh " +
                    "(voir apps/android/README.md, « Compiler »).",
            )
        }
        logger.lifecycle("libkybernow.so : ${found.sorted().joinToString(", ")}")
    }
}
tasks.named("preBuild") { dependsOn(checkNativeLibrary) }

roborazzi {
    outputDir.set(file("screenshots"))
}

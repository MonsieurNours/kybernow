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

val repository: File = rootDir.resolve("../..").canonicalFile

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
        // Seulement les processeurs dont libkybernow.so est là : avec les seules bibliothèques d'Android, l'app s'installerait sur un
        // appareil Intel et tomberait au lancement. Aucune (essais JVM, CI) : la liste entière, rien n'est assemblé.
        val abis = listOf("arm64-v8a", "armeabi-v7a", "x86_64")
        ndk { abiFilters += abis.filter { file("src/main/jniLibs/$it/libkybernow.so").exists() }.ifEmpty { abis } }
        // Mises à jour par GitHub (update/Updates.kt) : oui partout, sauf la version Google Play.
        buildConfigField("boolean", "SELF_UPDATE", "true")
        // Les liens que l'app ouvre (« kybernow://… ») : à part pour l'APK d'essai, sinon Android demanderait laquelle ouvrir.
        buildConfigField("String", "LINK", "\"kybernow\"")
        manifestPlaceholders["link"] = "kybernow"
        // APK d'essai (scripts/release-apk.sh --essai) : son nom dans « À propos » et au journal ; vide partout ailleurs.
        val trial = System.getenv("KYBERNOW_ESSAI").orEmpty().filter { it.isLetterOrDigit() || it in " .-_" }
        buildConfigField("String", "TRIAL", "\"$trial\"")
        // Aperçu d'une grande version (scripts/release-apk.sh --apercu « 0.90 essai 4 ») : l'app elle-même, sous son identifiant et sa
        // clé, posée par-dessus la version publiée. Son numéro (8000 et plus) passe après 0.13.x (13xx) et avant 0.90.0 (9000), qui
        // s'installera donc par-dessus. Elle ne se met pas à jour seule : elle proposerait de revenir à la version publiée.
        val preview = System.getenv("KYBERNOW_APERCU").orEmpty().filter { it.isLetterOrDigit() || it in " .-_" }
        buildConfigField("String", "BASE_VERSION", "\"$kyberNowVersion\"")
        if (preview.isNotBlank()) {
            versionName = preview
            versionCode = 8000 + (preview.takeLastWhile(Char::isDigit).toIntOrNull()?.takeIf { it in 1..899 } ?: error("--apercu : le nom finit par un numéro de 1 à 899"))
            buildConfigField("boolean", "SELF_UPDATE", "false")
        }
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
        // APK d'essai de la 0.90 (./gradlew :app:assembleEssai) : la publication, sous un autre identifiant et un autre nom
        // (src/essai/), pour s'installer à côté de l'app. Jamais publié ; signé par la clé de débogage.
        create("essai") {
            initWith(getByName("release"))
            matchingFallbacks += "release"
            applicationIdSuffix = ".essai"
            versionNameSuffix = "-essai-0.90"
            buildConfigField("String", "LINK", "\"kybernow-essai\"")
            manifestPlaceholders["link"] = "kybernow-essai"
            signingConfig = signingConfigs.getByName("debug")
            buildConfigField("boolean", "SELF_UPDATE", "false")
        }
    }

    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }
    // Les sons s'ouvrent sur place, sans copie.
    androidResources { noCompress += "flac" }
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

// L'APK d'essai sans x86_64 : la bibliothèque de l'app n'y est pas, il s'y installerait pour planter. (Les filtres d'un type de
// construction s'ajoutent à ceux de defaultConfig, ils ne les remplacent pas.)
androidComponents {
    onVariants(selector().withBuildType("essai")) {
        it.packaging.jniLibs.excludes.add("lib/x86_64/**")
        // Un numéro de plus à chaque APK d'essai (-PnumeroEssai=4) : sans lui, un lanceur de télé peut garder l'ancienne bannière.
        providers.gradleProperty("numeroEssai").orNull?.toIntOrNull()?.let { n -> it.outputs.forEach { o -> o.versionCode.set((o.versionCode.get() ?: 0) * 100 + n) } }
    }
}

/** Rassemble des fichiers du dépôt dans un dossier de l'app : textes, bloc, symboles. */
abstract class Gather : DefaultTask() {
    @get:InputFiles @get:PathSensitive(PathSensitivity.NAME_ONLY) abstract val from: ConfigurableFileCollection
    /** « dossier de l'app » → fichiers, par leur nom. */
    @get:Internal abstract val plan: MapProperty<String, List<File>>
    @get:OutputDirectory abstract val outputDir: DirectoryProperty

    @TaskAction fun gather() {
        val out = outputDir.get().asFile
        out.deleteRecursively()
        for ((dir, files) in plan.get()) for (f in files) f.copyTo(out.resolve(dir).resolve(f.name), overwrite = true)
    }
}

fun webp(dir: String) = repository.resolve("brand/v3/produits/$dir").listFiles { f -> f.extension == "webp" }.orEmpty().sorted()
val screens = repository.resolve("apps/core/src/i18n/ecrans")
val knAssets by tasks.registering(Gather::class) {
    plan.set(mapOf(
        "ecrans" to listOf("link", "session", "settings", "games", "linkos").flatMap { d -> listOf("fr", "en").map { screens.resolve("$d.$it.json") } },
        // Le bloc : textures de 960 pixels, et de 480 sur un téléviseur ; les images fixes servent aux deux.
        "bloc" to webp("plongee/textures/960") + webp("plongee/images") + webp("stele"),
        "bloc480" to webp("plongee/textures/480"),
        "sons" to repository.resolve("brand/v3/produits/sons").listFiles { f -> f.extension == "flac" }.orEmpty().sorted(),
    ))
    from.from(plan.map { it.values.flatten() })
}
val knResources by tasks.registering(Gather::class) {
    val brand = repository.resolve("brand/v3/produits/android/res")
    val splash = repository.resolve("brand/v3/produits/demarrage/android/res")
    fun files(dir: File) = dir.listFiles { f -> f.isFile && !f.name.startsWith(".") }.orEmpty().sorted()
    val marks = listOf("kn_mark_link_", "kn_mark_kybernow_", "kn_logo_", "ic_launcher_")
    // Symboles, logos, icône et bannière de la 0.90 ; l'image fixe du démarrage, claire, sombre et pour la télé.
    plan.set(
        splash.listFiles { f -> f.isDirectory }.orEmpty().sorted().associate { it.name to files(it) } + mapOf(
            "drawable" to files(brand.resolve("drawable")).filter { f -> marks.any(f.name::startsWith) },
            "drawable-xhdpi" to files(brand.resolve("drawable-xhdpi")) + files(splash.resolve("drawable-xhdpi")),
            "mipmap-anydpi-v26" to files(brand.resolve("mipmap-anydpi-v26")),
        ),
    )
    from.from(plan.map { it.values.flatten() })
}
androidComponents.onVariants { v ->
    v.sources.assets?.addGeneratedSourceDirectory(knAssets, Gather::outputDir)
    v.sources.res?.addGeneratedSourceDirectory(knResources, Gather::outputDir)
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
// (UnsatisfiedLinkError) : on refuse d'assembler un APK. Compiler et lancer les essais JVM (la CI) n'en a pas besoin.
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
tasks.matching { it.name.startsWith("merge") && it.name.endsWith("NativeLibs") && "Test" !in it.name }.configureEach { dependsOn(checkNativeLibrary) }

roborazzi {
    outputDir.set(file("screenshots"))
}

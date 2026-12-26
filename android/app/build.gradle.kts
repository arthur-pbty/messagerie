plugins {
    alias(libs.plugins.android)
    alias(libs.plugins.kotlin.compose)
}

/** Ce que `make` prépare : le moteur en Rust, et de quoi lui parler. */
val engine = rootDir.resolve("../target/android")

/** Le nombre de changements enregistrés : chaque version publiée a un numéro plus grand que l'autre. */
val revision = providers.exec { commandLine("git", "rev-list", "--count", "HEAD") }
    .standardOutput.asText.get().trim().toInt()

android {
    namespace = "fr.arthurp.messagerie"
    compileSdk {
        version = release(37) { minorApiLevel = 2 }
    }
    buildToolsVersion = "37.0.0"
    ndkVersion = "30.0.16248370"

    defaultConfig {
        applicationId = "fr.arthurp.messagerie"
        minSdk = 26
        // À 37, Android 17 bloque le réseau de la maison : deux personnes sous le même toit,
        // ou un serveur chez soi, ne se joignent plus sans une autorisation de plus.
        targetSdk = 36
        versionCode = revision
        versionName = "1.$revision"
        testInstrumentationRunner = "androidx.test.runner.AndroidJUnitRunner"
        buildConfigField("String", "SERVER", "\"https://messagerie.arthurp.fr\"")
        manifestPlaceholders["host"] = "messagerie.arthurp.fr"
    }

    buildFeatures.buildConfig = true

    buildTypes {
        release {
            isMinifyEnabled = true
            isShrinkResources = true
            proguardFiles(getDefaultProguardFile("proguard-android-optimize.txt"), "proguard-rules.pro")
            // Tous les téléphones. `x86_64`, c'est le téléphone virtuel.
            ndk.abiFilters += listOf("arm64-v8a", "armeabi-v7a")
        }
        debug {
            ndk.abiFilters += listOf("arm64-v8a", "armeabi-v7a", "x86_64")
        }
        // L'app finale, à l'essai : la même, pour le téléphone virtuel et avec un serveur d'essai.
        create("trial") {
            initWith(getByName("release"))
            applicationIdSuffix = ".trial"
            signingConfig = signingConfigs["debug"]
            ndk.abiFilters.clear()
            ndk.abiFilters += "x86_64"
            // `adb reverse` y met le serveur de l'essai.
            buildConfigField("String", "SERVER", "\"http://127.0.0.1:8490\"")
        }
    }

    sourceSets["main"].apply {
        kotlin.directories.add(engine.resolve("kotlin").path)
        jniLibs.directories.add(engine.resolve("jni").path)
    }

    // L'app ne parle que français.
    androidResources.localeFilters += "fr"

    lint {
        warningsAsErrors = true
        // Les versions se changent quand on le décide, pas quand une nouvelle sort.
        disable += listOf("GradleDependency", "NewerVersionAvailable", "AndroidGradlePluginVersion")
        // Voir `targetSdk`.
        disable += "OldTargetApi"
        // Le tiret des ID est un vrai trait d'union : on le recopie.
        disable += "TypographyDashes"
        // Un Chromebook a le site.
        disable += "ChromeOsAbiSupport"
    }
}

// L'app se télécharge depuis notre site : compressée, elle est deux fois moins lourde.
androidComponents.onVariants(androidComponents.selector().all()) {
    if (it.buildType != "debug") it.packaging.jniLibs.useLegacyPackaging = true
}

kotlin.compilerOptions.allWarningsAsErrors = true

dependencies {
    implementation(platform(libs.compose.bom))
    implementation(libs.compose.foundation)
    implementation(libs.activity.compose)
    implementation(libs.navigation3.ui)
    implementation(libs.coroutines.android)
    implementation(libs.jna) { artifact { type = "aar" } }
    implementation(libs.exifinterface)
    implementation(libs.webrtc)

    testImplementation(libs.junit)

    androidTestImplementation(platform(libs.compose.bom))
    androidTestImplementation(libs.compose.ui.test)
    androidTestImplementation(libs.test.runner)
    androidTestImplementation(libs.test.junit)
    debugImplementation(libs.compose.ui.test.manifest)
}

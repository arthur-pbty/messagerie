plugins {
    alias(libs.plugins.android.test)
}

/** L'app finale, essayée de l'extérieur : raccourcie, elle n'a plus rien que d'autres essais puissent appeler. */
android {
    namespace = "fr.arthurp.messagerie.trial.test"
    compileSdk {
        version = release(37) { minorApiLevel = 2 }
    }
    buildToolsVersion = "37.0.0"
    targetProjectPath = ":app"
    // Dans son propre programme, comme une autre app.
    experimentalProperties["android.experimental.self-instrumenting"] = true

    defaultConfig {
        minSdk = 26
        targetSdk = 36
        testInstrumentationRunner = "androidx.test.runner.AndroidJUnitRunner"
    }

    buildTypes {
        create("trial") {
            signingConfig = signingConfigs["debug"]
        }
    }
}

androidComponents.beforeVariants { it.enable = it.buildType == "trial" }

kotlin.compilerOptions.allWarningsAsErrors = true

dependencies {
    implementation(libs.junit)
    implementation(libs.test.runner)
    implementation(libs.test.junit)
    implementation(libs.test.uiautomator)
}

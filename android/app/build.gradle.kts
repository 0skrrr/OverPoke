plugins {
    id("com.android.application")
    id("org.jetbrains.kotlin.plugin.compose")
}

android {
    namespace = "app.overpoke"
    compileSdk = 36

    defaultConfig {
        manifestPlaceholders["appLabel"] = "OverPoke"
        applicationId = "app.overpoke"
        minSdk = 29
        targetSdk = 36
        versionCode = 1
        versionName = "0.1.0"
        ndk { abiFilters += listOf("arm64-v8a") }
    }

    buildFeatures { compose = true }

    buildTypes {
        release {
            isMinifyEnabled = true
            isShrinkResources = true
            proguardFiles(getDefaultProguardFile("proguard-android-optimize.txt"), "proguard-rules.pro")
            // Personal sideload build: sign with the debug key so `installRelease` works.
            signingConfig = signingConfigs.getByName("debug")
        }
        // Release-identical (R8, shrinking) plus the debug-only scan harness, so OCR and the
        // parsers can be tested exactly as they run on the phone.
        create("qa") {
            initWith(getByName("release"))
            matchingFallbacks += listOf("release")
            applicationIdSuffix = ".qa"
            manifestPlaceholders["appLabel"] = "OverPoke QA" // test copy with its own database
            isDebuggable = true // only so test files can be copied in (run-as); R8 still runs
        }
    }
    sourceSets {
        getByName("qa") {
            kotlin.directories.add("src/debug/kotlin")
            manifest.srcFile("src/debug/AndroidManifest.xml")
        }
    }
}

dependencies {
    // Compose is used only by the viewer Activity; the always-on capture service stays plain Views.
    val bom = platform("androidx.compose:compose-bom:2025.10.01")
    implementation(bom)
    implementation("androidx.activity:activity-compose:1.11.0")
    implementation("androidx.compose.material3:material3")
    implementation("androidx.compose.ui:ui")
    implementation("androidx.compose.foundation:foundation")
    // On-device text recognition with the model bundled in the APK (no Play Services download).
    implementation("com.google.mlkit:text-recognition:16.0.1")
}

// Build the Rust core before every Android build.
val buildNative by tasks.registering(Exec::class) {
    workingDir = rootProject.file("..")
    commandLine("sh", "scripts/build-native.sh")
}
// Fail the build if the app could ever interact with Pokémon GO (docs/tos-compliance.md).
val tosCheck by tasks.registering(Exec::class) {
    workingDir = rootProject.file("..")
    commandLine("sh", "scripts/tos-check.sh")
}
tasks.named("preBuild") { dependsOn(tosCheck, buildNative) }

// Re-check the *final* APK: libraries can merge in permissions the source manifest doesn't have.
val tosCheckApk by tasks.registering(Exec::class) {
    workingDir = rootProject.file("..")
    commandLine("sh", "scripts/tos-check.sh", "android/app/build/outputs/apk/release/app-release.apk")
}
afterEvaluate { tasks.named("assembleRelease") { finalizedBy(tosCheckApk) } }

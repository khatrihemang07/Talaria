import java.util.Properties

plugins {
    id("com.android.application")
    id("org.jetbrains.kotlin.android")
    id("rust")
}

val tauriProperties = Properties().apply {
    val propFile = file("tauri.properties")
    if (propFile.exists()) {
        propFile.inputStream().use { load(it) }
    }
}

// The Sandbox is a separate app (own id, label, icon and data) that installs beside the real one.
// The Makefile sets this together with the Cargo `sandbox` feature; the app refuses to start if
// they disagree.
val isSandbox = System.getenv("TALARIA_ANDROID_SANDBOX") == "1"

// Release signing: path, alias and password come from the environment (scripts/signing-env.sh).
val keystorePath: String? = System.getenv("TALARIA_KEYSTORE_PATH")
val keystorePassword: String? = System.getenv("TALARIA_KEYSTORE_PASSWORD")
val isReleaseBuild = gradle.startParameter.taskNames.any { it.contains("release", ignoreCase = true) }

android {
    compileSdk = 36
    namespace = "com.hemang.talaria"
    defaultConfig {
        manifestPlaceholders["usesCleartextTraffic"] = "false"
        applicationId = "com.hemang.talaria"
        if (isSandbox) applicationIdSuffix = ".sandbox"
        manifestPlaceholders["appLabel"] = if (isSandbox) "Talaria Sandbox" else "Talaria"
        manifestPlaceholders["appIcon"] =
            if (isSandbox) "@mipmap/ic_launcher_sandbox" else "@mipmap/ic_launcher"
        ndk { abiFilters += listOf("arm64-v8a") }
        minSdk = 26
        targetSdk = 36
        versionCode = tauriProperties.getProperty("tauri.android.versionCode", "1").toInt()
        versionName = tauriProperties.getProperty("tauri.android.versionName", "1.0")
    }
    if (isReleaseBuild && (keystorePath == null || keystorePassword == null)) {
        throw GradleException("Release signing is not set up: run `make setup-signing`, then `make android`.")
    }
    signingConfigs {
        if (keystorePath != null && keystorePassword != null) {
            create("release") {
                storeFile = file(keystorePath)
                storePassword = keystorePassword
                keyAlias = System.getenv("TALARIA_KEY_ALIAS") ?: "talaria"
                keyPassword = keystorePassword
            }
        }
    }
    buildTypes {
        getByName("debug") {
            manifestPlaceholders["usesCleartextTraffic"] = "true"
            isDebuggable = true
            isJniDebuggable = true
            isMinifyEnabled = false
            packaging {
                jniLibs.keepDebugSymbols.add("*/arm64-v8a/*.so")
            }
        }
        getByName("release") {
            signingConfig = signingConfigs.findByName("release")
            // R8 off: it is the heaviest Gradle step and the app code is almost all Rust.
            isMinifyEnabled = false
        }
    }
    kotlinOptions {
        jvmTarget = "1.8"
    }
    buildFeatures {
        buildConfig = true
    }
    // The hook that pairs from an intent exists only in the Sandbox; the real app gets an empty one.
    sourceSets.getByName("main").java.srcDir(
        if (isSandbox) "src/sandbox/java" else "src/production/java"
    )
}

rust {
    rootDirRel = "../../../"
}

// Tauri's library lists Material and uses none of it; the themes are AppCompat's.
configurations.all {
    exclude(group = "com.google.android.material", module = "material")
}

dependencies {
    implementation("androidx.webkit:webkit:1.14.0")
    implementation("androidx.appcompat:appcompat:1.7.1")
    implementation("androidx.activity:activity-ktx:1.10.1")
    implementation("androidx.lifecycle:lifecycle-process:2.10.0")
    implementation("com.google.android.gms:play-services-code-scanner:16.1.0")
    testImplementation("junit:junit:4.13.2")
    androidTestImplementation("androidx.test.ext:junit:1.1.4")
    androidTestImplementation("androidx.test.espresso:espresso-core:3.5.0")
}

apply(from = "tauri.build.gradle.kts")

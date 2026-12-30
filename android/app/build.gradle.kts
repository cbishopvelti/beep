// The app is Rust: a NativeActivity loads libbeep_android.so, which
// `cargo ndk` builds into src/main/jniLibs before every build. The Java in
// src/main/java only forwards what Android delivers by class name (the
// watch's broadcasts, the Bluetooth callbacks) to Rust.

plugins {
    id("com.android.application")
}

// The version people see: Cargo.toml's major.minor and the build number, how many commits changed
// the app (tools/build-number), e.g. 0.1.185. It goes up by itself with every such commit; a tree
// with changes not committed yet gets the number their commit will. 0 where git can't say.
val baseVersion: String = Regex("(?m)^version = \"(\\d+\\.\\d+)\\.")
    .find(rootProject.file("Cargo.toml").readText())!!.groupValues[1]
val buildNumber: Int = try {
    providers.exec {
        commandLine("sh", rootProject.file("tools/build-number").path)
    }.standardOutput.asText.get().trim().toInt()
} catch (e: Exception) {
    0
}

// A fingerprint of the code this builds (tools/code-id), which says whether two builds are the same
// where the version can't. It goes into the Rust side (BEEP_CODE, below) and into the APK as
// assets/beep-code, where the server reads it (Beep.Apps). Empty where git can't say.
val codeId: String = try {
    providers.exec {
        commandLine("sh", rootProject.file("tools/code-id").path)
    }.standardOutput.asText.get().trim()
} catch (e: Exception) {
    ""
}
val codeAssets = layout.buildDirectory.dir("generated/beep-code")
val writeCodeId by tasks.registering {
    val id = codeId
    val dir = codeAssets
    inputs.property("id", id)
    outputs.dir(dir)
    doLast { dir.get().file("beep-code").asFile.writeText(id) }
}

// Android won't install an APK over one with a higher versionCode, and builds of different
// branches go back and forth in build number, so the code is when it was built instead (minutes
// since 2026): any newer build installs over an older one, whichever branch it's from.
val buildMinute: Int = ((System.currentTimeMillis() / 1000 - 1_767_225_600L) / 60).toInt()

android {
    namespace = "com.cbishopvelti.beep"
    compileSdk = 36
    ndkVersion = "27.2.12479018"

    defaultConfig {
        applicationId = "com.cbishopvelti.beep"
        minSdk = 26
        targetSdk = 36
        versionCode = buildMinute
        versionName = "$baseVersion.$buildNumber"
    }

    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }

    signingConfigs {
        // The repo's own debug key, so an APK built on any machine installs over one built on
        // another (Android refuses an update signed with a different key, and uninstalling loses
        // the phone's results). It's a debug key, not a secret.
        getByName("debug") {
            storeFile = file("debug.keystore")
            storePassword = "android"
            keyAlias = "androiddebugkey"
            keyPassword = "android"
        }
    }

    sourceSets.getByName("main").assets.srcDir(codeAssets)

    buildTypes {
        debug {
            signingConfig = signingConfigs.getByName("debug")
        }
        release {
            isMinifyEnabled = false
            signingConfig = signingConfigs.getByName("debug")
        }
    }

    // The Rust library goes into the APK uncompressed, aligned to 16 KB pages, so Android maps it
    // straight from the APK (.cargo/config.toml lays the library itself out for 16 KB pages).
    packaging {
        jniLibs {
            useLegacyPackaging = false
        }
    }
}

dependencies {
    // FileProvider, which hands the share sheet a content:// uri for an export (Share TCX, Share
    // CSV), called from Rust over JNI.
    implementation("androidx.core:core:1.13.1")
    // Google's QR code scanner (its own camera screen, no camera permission), for signing in to a
    // Beep server from its Phones page's QR code (Technical settings' Server).
    implementation("com.google.android.gms:play-services-code-scanner:16.1.0")
    // The scanner pulls in kotlin-stdlib-jdk7/jdk8 1.6.21, whose classes clash with kotlin-stdlib
    // 1.8.22 (checkDebugDuplicateClasses): the BOM keeps them all at one version.
    implementation(platform("org.jetbrains.kotlin:kotlin-bom:1.8.22"))
}

// Rust ABIs to build; override with -PrustTargets=arm64-v8a for a faster loop.
val rustTargets = (findProperty("rustTargets") as String? ?: "arm64-v8a,x86_64").split(",")

val cargoBuild by tasks.registering(Exec::class) {
    group = "build"
    description = "Builds the Rust library for Android with cargo-ndk."
    workingDir = rootProject.projectDir
    // The NDK Gradle uses (ndkVersion above, from the SDK), unless set already.
    if (System.getenv("ANDROID_NDK_HOME") == null) {
        environment("ANDROID_NDK_HOME", android.ndkDirectory.absolutePath)
    }
    // The Rust side shows the same version (build.rs).
    environment("BEEP_BUILD", buildNumber.toString())
    environment("BEEP_CODE", codeId)
    val args = mutableListOf("cargo", "ndk", "-P", "26", "-o", "app/src/main/jniLibs")
    rustTargets.forEach { args += listOf("-t", it) }
    args += listOf("build", "--release", "--lib")
    commandLine(args)
}

tasks.named("preBuild") { dependsOn(cargoBuild, writeCodeId) }

// Minimal Android host for seed-native. AGP 9 compiles Kotlin itself (built-in Kotlin).
plugins { id("com.android.application") }

android {
    namespace = "boo.arcana.seednative.demo"
    compileSdk = 36
    defaultConfig {
        applicationId = "boo.arcana.seednative.demo"
        minSdk = 26
        targetSdk = 36
        versionCode = 1
        versionName = "0.1"
        ndk { abiFilters += "arm64-v8a" }
    }
    // UniFFI Kotlin bindings live in the crate; jniLibs come from `cargo ndk`.
    sourceSets["main"].kotlin.directories += "../../../bindings/uniffi"
    packaging { jniLibs { useLegacyPackaging = false } }
}

dependencies {
    implementation("net.java.dev.jna:jna:5.18.1@aar")
}

plugins {
    id("com.android.application")
    id("org.jetbrains.kotlin.android")
    id("org.jetbrains.kotlin.plugin.compose")
}

val repoRoot = rootDir.resolve("../..")
val appVersion = repoRoot.resolve("VERSION").readLines().first().trim() // line 1: version, line 2: build
val buildNumber = Regex("<key>CFBundleVersion</key>\\s*<string>(\\d+)</string>")
    .find(repoRoot.resolve("macos-app/Info.plist").readText())?.groupValues?.get(1)?.toInt() ?: 1

// Fonts and locales are shared with the macOS app: copy them from the repo instead of duplicating.
val sharedRes = layout.buildDirectory.dir("generated/shared/res")
val sharedAssets = layout.buildDirectory.dir("generated/shared/assets")
val syncSharedFonts by tasks.registering(Copy::class) {
    from(repoRoot.resolve("assets/fonts")) { include("Inter-*.ttf", "Vazir-*.ttf") }
    into(sharedRes.map { it.dir("font") })
    rename { it.lowercase().replace('-', '_') }
}
// The Mac's app icons (Settings → Appearance → App icon): default.png → ic_launcher, lime.png → ic_launcher_lime, …
val syncSharedIcon by tasks.registering(Copy::class) {
    from(repoRoot.resolve("macos-app/Resources/AppIcons")) { include("default.png", "lime.png", "violet.png") }
    into(sharedRes.map { it.dir("mipmap-xxxhdpi") })
    rename { if (it == "default.png") "ic_launcher.png" else "ic_launcher_$it" }
}
val syncSharedLocales by tasks.registering(Copy::class) {
    from(repoRoot.resolve("macos-app/Resources/Locales")) { include("*.json") }
    into(sharedAssets.map { it.dir("Locales") })
}

// The Speed tab's gauge is the Mac's ECharts page; Inter goes next to it for the WebView.
val syncSharedSpeedometer by tasks.registering(Copy::class) {
    from(repoRoot.resolve("macos-app/Resources/speedometer"))
    from(repoRoot.resolve("assets/fonts")) { include("Inter-SemiBold.ttf", "Inter-Bold.ttf") }
    into(sharedAssets.map { it.dir("speedometer") })
}

// The Mac's bundled geoip.dat / geosite.dat: xray's routing (geoip:private, geosite:…) needs them, and the
// app seeds them into V2Open/geo on first start like the Mac's `seed_geo_files`.
val syncSharedGeo by tasks.registering(Copy::class) {
    from(repoRoot.resolve("binaries/macos")) { include("geoip.dat", "geosite.dat") }
    into(sharedAssets.map { it.dir("geo") })
}

// The ABIs every build-*.sh script builds (armeabi-v7a: older and low-end 32-bit phones).
val abis = listOf("arm64-v8a", "armeabi-v7a", "x86_64")
// -PabiSplits (the release workflow): one APK per ABI plus a universal one, instead of one APK.
val abiSplits = providers.gradleProperty("abiSplits").isPresent
// Release signing key from the environment (the release workflow sets these from repository
// secrets; docs/release.md). Without them a local release build is signed with the debug key.
val releaseKeystore = System.getenv("V2OPEN_ANDROID_KEYSTORE")?.takeIf { it.isNotBlank() }

android {
    namespace = "app.v2open"
    compileSdk = 36

    defaultConfig {
        applicationId = "app.v2open"
        minSdk = 26
        targetSdk = 36
        versionCode = buildNumber
        versionName = appVersion
        // abiFilters and ABI splits cannot be set together; the splits below list the same ABIs.
        if (!abiSplits) ndk { abiFilters += abis }
    }

    splits {
        abi {
            isEnable = abiSplits
            reset()
            include(*abis.toTypedArray())
            isUniversalApk = true
        }
    }

    signingConfigs {
        if (releaseKeystore != null) create("release") {
            storeFile = file(releaseKeystore)
            storePassword = System.getenv("V2OPEN_ANDROID_KEYSTORE_PASSWORD")
            keyAlias = System.getenv("V2OPEN_ANDROID_KEY_ALIAS")
            keyPassword = System.getenv("V2OPEN_ANDROID_KEY_PASSWORD")
        }
    }

    buildTypes {
        debug {
            // Installs next to the released app (like the Mac's V2Open-Dev), so a test build never
            // needs the signed one uninstalled (and its configs wiped) first.
            applicationIdSuffix = ".dev"
            versionNameSuffix = "-dev"
        }
        release {
            // R8: much faster Compose (optimized bytecode) and a smaller APK. Resources are not shrunk
            // (locales, icons and widget layouts are looked up by name). Rules: proguard-rules.pro.
            isMinifyEnabled = true
            proguardFiles(getDefaultProguardFile("proguard-android-optimize.txt"), "proguard-rules.pro")
            // Without the release keystore a release build is left unsigned (it cannot be installed),
            // unless V2OPEN_ANDROID_ALLOW_DEBUG=1 (CI test builds): a debug-signed "release" would
            // accept updates signed by any machine's debug key in the in-app updater's signer check.
            signingConfig = when {
                releaseKeystore != null -> signingConfigs.getByName("release")
                System.getenv("V2OPEN_ANDROID_ALLOW_DEBUG") == "1" -> signingConfigs.getByName("debug")
                else -> null
            }
        }
    }

    sourceSets["main"].res.srcDir(sharedRes)
    sourceSets["main"].assets.srcDir(sharedAssets)

    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }
    kotlinOptions { jvmTarget = "17" }
    buildFeatures { compose = true }
    packaging { jniLibs { useLegacyPackaging = true } }
}

tasks.named("preBuild") { dependsOn(syncSharedFonts, syncSharedIcon, syncSharedLocales, syncSharedSpeedometer, syncSharedGeo) }

dependencies {
    val composeBom = platform("androidx.compose:compose-bom:2025.05.00")
    implementation(composeBom)
    // sing-box as a library; built by ./build-libbox.sh (not committed).
    implementation(files("libs/libbox.aar"))
    implementation("androidx.core:core-ktx:1.16.0")
    implementation("androidx.activity:activity-compose:1.10.1")
    implementation("androidx.compose.ui:ui")
    implementation("androidx.compose.foundation:foundation")
    implementation("androidx.compose.material3:material3")
    implementation("androidx.compose.material:material-icons-extended")
    // QR scanning (camera) and drawing; ZXing keeps the app free of Play Services.
    implementation("androidx.camera:camera-camera2:1.4.2")
    implementation("androidx.camera:camera-lifecycle:1.4.2")
    implementation("androidx.camera:camera-view:1.4.2")
    implementation("androidx.lifecycle:lifecycle-runtime-compose:2.8.7")
    implementation("com.google.zxing:core:3.5.3")
    debugImplementation("androidx.compose.ui:ui-tooling")
    // JVM unit tests for pure helpers (formatting, parsing): ./gradlew testDebugUnitTest
    testImplementation("junit:junit:4.13.2")
    // Real org.json for JVM unit tests (the Android stub throws).
    testImplementation("org.json:json:20240303")
}

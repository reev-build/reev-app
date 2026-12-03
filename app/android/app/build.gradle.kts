plugins {
    id("com.android.application")
    // The Flutter Gradle Plugin must be applied after the Android and Kotlin Gradle plugins.
    id("dev.flutter.flutter-gradle-plugin")
}

android {
    namespace = "dev.reev.reev_app"
    compileSdk = flutter.compileSdkVersion
    ndkVersion = flutter.ndkVersion

    // ABIs this app ships: only what the Rust engine (libreev_android.so) is built for.
    // -Ptarget-platform (per-ABI CI lanes) selects one; no property = the universal APK,
    // which carries every supported ABI and no others (32-bit was never supported: minSdk 26
    // and no 32-bit Rust target).
    val reevSupportedAbis = listOf("arm64-v8a", "x86_64")
    val reevSelectedAbis = run {
        // Token-exact matching: Flutter always passes -Ptarget-platform, and its default is the
        // triple "android-arm,android-arm64,android-x64". Substring contains("arm64") matched that
        // triple and silently pinned the universal APK to arm64-v8a only (Dec 2026 CI guard catch).
        val tp = (project.findProperty("target-platform") as String?) ?: ""
        val requested = tp.split(",").map { it.trim() }.mapNotNull {
            when (it) {
                "android-arm64" -> "arm64-v8a"
                "android-x64" -> "x86_64"
                "android-arm" -> "armeabi-v7a"
                "android-x86" -> "x86"
                else -> null
            }
        }.filter { it in reevSupportedAbis }
        if (requested.isEmpty()) reevSupportedAbis else requested
    }

    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }

    defaultConfig {
        // TODO: Specify your own unique Application ID (https://developer.android.com/studio/build/application-id.html).
        applicationId = "dev.reev.reev_app"
        // You can update the following values to match your application needs.
        // For more information, see: https://flutter.dev/to/review-gradle-config.
        // API 26+: foreground-service notification channels, WebSettings.safeBrowsingEnabled (user decision, no installed base).
        minSdk = 26
        targetSdk = flutter.targetSdkVersion
        // Uses the version code from pubspec.yaml. When using split APKs, 1000 * ABI_VERSION
        // is added automatically by Flutter. (https://developer.android.com/studio/build/configure-apk-splits#configure-APK-versions)
        // You can force using the value of versionCode by specifying the `-P force-version-code-ignoring-abi=true`
        // flag during build.
        versionCode = flutter.versionCode
        versionName = flutter.versionName
        ndk {
            abiFilters += reevSelectedAbis
        }
    }

    // ABI discipline (Dec 2026 phone crash): package:dartjni ships prebuilt .so for ABIs we
    // never build (armeabi-v7a, x86) and they sailed past abiFilters into every APK, so an
    // x64 APK looked installable on an arm64 phone and died at launch. Packaging excludes pin
    // every APK to exactly reevSelectedAbis; app/android/scripts/check_apk_abis.sh asserts it
    // in CI so this cannot regress silently.
    packaging {
        jniLibs {
            excludes += (listOf("arm64-v8a", "armeabi-v7a", "x86", "x86_64") - reevSelectedAbis.toSet()).map { "lib/$it/**" }
        }
    }

    buildTypes {
        release {
            // TODO: Add your own signing config for the release build.
            // Signing with the debug keys for now, so `flutter run --release` works.
            signingConfig = signingConfigs.getByName("debug")
            // No R8/resource shrinking: Rust calls back into Kotlin by JNI name (ReevNative), no keep rules exist yet.
            isMinifyEnabled = false
            isShrinkResources = false
        }
    }
}

// Built-in skills bundle: ONE source of truth at <repo>/backend/assets/builtin_skills. A Sync task
// mirrors it into a generated assets dir on every build (Gradle compares the source tree's
// contents, so an edit to the backend bundle re-runs it, and a deleted skill is removed from the
// copy). The APK then carries assets/builtin_skills/; ReevBuiltinSkills seeds it onto the device
// on first launch. Nothing is copied into the repo. A missing bundle fails the build: shipping an
// APK with an empty skills page is the bug this prevents.
val builtinSkillsSrc = rootProject.projectDir.resolve("../../backend/assets/builtin_skills")
val builtinSkillsGen = layout.buildDirectory.dir("generated/builtinSkills")
val syncBuiltinSkills by tasks.registering(Sync::class) {
    from(builtinSkillsSrc) { into("builtin_skills") }
    into(builtinSkillsGen)
    doFirst {
        if (!builtinSkillsSrc.resolve("index.json").isFile) {
            throw GradleException("built-in skills bundle missing: expected index.json in $builtinSkillsSrc")
        }
    }
}
// Variant API (AGP 9 refuses sourceSets.assets.srcDir with a Provider): the
// TaskProvider carries the task dependency, so the sync always runs before
// packaging. The task's destinationDirectory is the assets root, so the APK
// gets assets/builtin_skills/... - the exact prefix ReevBuiltinSkills reads.
androidComponents.onVariants { variant ->
    variant.sources.assets?.addGeneratedSourceDirectory(
        syncBuiltinSkills,
        Sync::getDestinationDirectory,
    )
}

kotlin {
    compilerOptions {
        jvmTarget = org.jetbrains.kotlin.gradle.dsl.JvmTarget.JVM_17
    }
}

flutter {
    source = "../.."
}

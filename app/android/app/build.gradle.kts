// AGP 9's newDsl makes `java` resolve to the Java plugin extension inside the
// `android { }` scope, so `java.security.MessageDigest` there is an unresolved
// reference (it was the first thing to fail once anything compiled this script).
// Importing the class and naming it unqualified is correct under any AGP version.
import java.security.MessageDigest

plugins {
    id("com.android.application")
    // The Flutter Gradle Plugin must be applied after the Android and Kotlin Gradle plugins.
    id("dev.flutter.flutter-gradle-plugin")
}

// ABIs this app ships: only what the Rust engine (libreev_android.so) is built for.
// -Ptarget-platform (per-ABI CI lanes) selects one; no property = the universal APK,
// which carries every supported ABI and no others (32-bit was never supported: minSdk 26
// and no 32-bit Rust target).
val reevSupportedAbis = listOf("arm64-v8a", "x86_64")

// The one place a Flutter target-platform token becomes the ABI list the APK is pinned
// to. Named rather than inline because it is the only Kotlin in this module whose
// behaviour depends on which ABI was asked for: an arm64-only mistake lives here and
// nowhere else in the app's Kotlin, and a wrong mapping does not fail the build - it
// silently packages the wrong set. Dec 2026: a substring match pinned the universal APK
// to arm64-v8a only and every build stayed green. checkAbiSelection asserts the table.
fun reevAbisFor(targetPlatform: String?): List<String> {
    // Token-exact matching: Flutter always passes -Ptarget-platform, and its default is the
    // triple "android-arm,android-arm64,android-x64". Substring contains("arm64") matched that
    // triple and silently pinned the universal APK to arm64-v8a only (Dec 2026 CI guard catch).
    val requested = (targetPlatform ?: "").split(",").map { it.trim() }.mapNotNull {
        when (it) {
            "android-arm64" -> "arm64-v8a"
            "android-x64" -> "x86_64"
            "android-arm" -> "armeabi-v7a"
            "android-x86" -> "x86"
            else -> null
        }
    }.filter { it in reevSupportedAbis }
    return if (requested.isEmpty()) reevSupportedAbis else requested
}

android {
    namespace = "dev.reev.reev_app"
    compileSdk = flutter.compileSdkVersion
    ndkVersion = flutter.ndkVersion

    val reevSelectedAbis = reevAbisFor(project.findProperty("target-platform") as String?)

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

    // One fixed REEV signing identity. CI decodes the keystore from the
    // REEV_KEYSTORE_B64 secret into REEV_KEYSTORE_PATH and exports the other
    // three variables; every APK this repo builds - release AND debug - is
    // signed with that key, so a new build installs over the previous one
    // instead of demanding an uninstall. Before this, each CI run generated a
    // throwaway ~/.android debug key: eight published builds, eight different
    // certificates, and an uninstall required every single time.
    //
    // A local build with no keystore in the environment still falls back to the
    // machine's debug key so `flutter run` keeps working. CI never builds an APK
    // without the secret, and app/android/scripts/check_apk_signing.sh fails any
    // artifact that comes out with the Android debug certificate.
    val reevKsPath = System.getenv("REEV_KEYSTORE_PATH")
    val reevKsPass = System.getenv("REEV_KEYSTORE_PASSWORD")
    val reevKsAlias = System.getenv("REEV_KEY_ALIAS")
    val reevKsKeyPass = System.getenv("REEV_KEY_PASSWORD")
    val reevFixedSigning = reevKsPath != null && reevKsPass != null && reevKsAlias != null && reevKsKeyPass != null

    signingConfigs {
        if (reevFixedSigning) {
            create("reev") {
                storeFile = file(reevKsPath!!)
                storePassword = reevKsPass
                keyAlias = reevKsAlias
                keyPassword = reevKsKeyPass
            }
        }
    }

    buildTypes {
        release {
            // The fixed key when CI provided it, otherwise this machine's debug
            // key (a debug-signed artifact must never reach a user; see
            // check_apk_signing.sh).
            signingConfig = if (reevFixedSigning) signingConfigs.getByName("reev") else signingConfigs.getByName("debug")
            // No R8/resource shrinking: Rust calls back into Kotlin by JNI name (ReevNative), no keep rules exist yet.
            isMinifyEnabled = false
            isShrinkResources = false
            packaging {
                jniLibs {
                    // extractNativeLibs=true: .so are deflated in the APK and extracted to the
                    // app lib dir at install, which is what lets the app exec libproot.so out of
                    // that directory. The sideloaded release APK would be ~90 MB of stored-
                    // uncompressed native libs otherwise. Debug keeps the AGP default
                    // (extractNativeLibs=false) for fast deploys; release needs the extraction.
                    useLegacyPackaging = true
                }
            }
        }
        debug {
            // Same identity as release: a debug build has to install over an
            // earlier copy too, and CI must produce the same certificate on
            // every runner, not a fresh throwaway key per run.
            signingConfig = if (reevFixedSigning) signingConfigs.getByName("reev") else signingConfigs.getByName("debug")
        }
    }
}

// Built-in skills bundle: ONE source of truth at <repo>/backend/assets/builtin_skills. A custom
// task mirrors it into a generated assets dir on every build (a deleted skill is removed from the
// copy because the output is rebuilt from scratch). The APK then carries assets/builtin_skills/;
// ReevBuiltinSkills seeds it onto the device on first launch. Nothing is copied into the repo. A
// missing bundle fails the build: shipping an APK with an empty skills page is the bug this
// prevents.
abstract class SyncBuiltinSkills : DefaultTask() {
    @get:InputDirectory
    @get:PathSensitive(PathSensitivity.RELATIVE)
    abstract val sourceDir: DirectoryProperty

    @get:OutputDirectory
    abstract val outputDir: DirectoryProperty

    @TaskAction
    fun run() {
        val src = sourceDir.get().asFile
        if (!src.resolve("index.json").isFile) {
            throw GradleException("built-in skills bundle missing: expected index.json in $src")
        }
        val out = outputDir.get().asFile
        // Stale copies are worse than missing ones: rebuild the mirror from scratch.
        out.deleteRecursively()
        // The assets root gains a builtin_skills/ directory, so the APK path is
        // assets/builtin_skills/index.json - the exact prefix ReevBuiltinSkills reads.
        src.copyRecursively(out.resolve("builtin_skills"), overwrite = true)
    }
}

val syncBuiltinSkills = tasks.register<SyncBuiltinSkills>("syncBuiltinSkills") {
    sourceDir.set(rootProject.projectDir.resolve("../../backend/assets/builtin_skills"))
    outputDir.set(layout.buildDirectory.dir("generated/builtinSkills"))
}

// Bundled official plugin trees: ONE source of truth at <repo>/backend/assets/builtin_plugins, mirrored
// into the APK as assets/builtin_plugins/. ReevBuiltinPlugins extracts them to
// <filesDir>/.zcode/assets/builtin_plugins on first launch and the Rust seeder copies them into the
// plugin cache from there. A build with an empty plugin bundle would ship a store that has nothing
// installed, which is the state this exists to prevent, so a missing tree fails the build.
abstract class SyncBuiltinPlugins : DefaultTask() {
    @get:InputDirectory
    @get:PathSensitive(PathSensitivity.RELATIVE)
    abstract val sourceDir: DirectoryProperty

    @get:OutputDirectory
    abstract val outputDir: DirectoryProperty

    @TaskAction
    fun run() {
        val src = sourceDir.get().asFile
        // A tree counts only when it carries its manifest in one of the two places it can be: the
        // canonical `.zcode-plugin/plugin.json`, or the visible `zcode-plugin/plugin.json` mirror the
        // reference's mobile staging writes (scripts/build-mobile-runtime.mjs:521-525). A directory of
        // loose files with neither is not a plugin and the Rust seeder would skip it.
        val trees = src.listFiles()?.filter {
            it.isDirectory &&
                (it.resolve(".zcode-plugin/plugin.json").isFile || it.resolve("zcode-plugin/plugin.json").isFile)
        } ?: emptyList()
        if (trees.isEmpty()) {
            throw GradleException("bundled plugin trees missing: expected <name>-plugin/.zcode-plugin/plugin.json in $src")
        }
        val out = outputDir.get().asFile
        out.deleteRecursively()
        val dest = out.resolve("builtin_plugins")
        src.copyRecursively(dest, overwrite = true)
        // Android's asset packager drops hidden directories - `.*` is in the ignore pattern AGP
        // applies by default - so `.zcode-plugin/` does not reach the device even though it is in
        // this output directory. The visible mirror is what survives, and the Rust seeder reads it
        // (backend/crates/reev-extensions/src/plugins_seed.rs, manifest_path). Write it here when a
        // tree does not carry one, the same way the reference stages its mobile bundle.
        for (tree in dest.listFiles().orEmpty()) {
            if (!tree.isDirectory) continue
            val hidden = tree.resolve(".zcode-plugin")
            val visible = tree.resolve("zcode-plugin")
            if (hidden.resolve("plugin.json").isFile && !visible.resolve("plugin.json").isFile) {
                hidden.copyRecursively(visible, overwrite = true)
            }
        }
    }
}

val syncBuiltinPlugins = tasks.register<SyncBuiltinPlugins>("syncBuiltinPlugins") {
    sourceDir.set(rootProject.projectDir.resolve("../../backend/assets/builtin_plugins"))
    outputDir.set(layout.buildDirectory.dir("generated/builtinPlugins"))
}
// Variant API (AGP 9 refuses sourceSets.assets.srcDir with a Provider): the
// TaskProvider carries the task dependency, so the sync always runs before
// packaging, and outputDir is the Provider<Directory> the assets source needs.
// Debian rootfs: ONE source of truth at <repo>/backend/assets/rootfs/debian-rootfs.tar.xz, fetched
// and digest-verified by scripts/fetch-rootfs.sh (release asset on this repo; the upstream daily
// mirror deletes old builds, so an upstream URL would rot). The APK then carries
// assets/rootfs/debian-rootfs.tar.xz; ReevDebianRootfs copies it to <filesDir>/debian-rootfs.tar.xz
// and the Rust boot path extracts it on first launch. The Debian environment is an upgrade, never
// the only path to a shell: local bionic works with no archive at all.
//
// A missing or wrong archive FAILS the build. Shipping an APK that quietly cannot start Debian is
// the bug this prevents - and a 90 MB fetch that 404s must be loud, not silent.
abstract class SyncDebianRootfs : DefaultTask() {
    @get:InputFile
    @get:Optional
    abstract val archive: RegularFileProperty

    @get:OutputDirectory
    abstract val outputDir: DirectoryProperty

    // Kept inside the task class: a nested class cannot read the build script's top-level vals.
    // Both must equal ROOTFS_SHA256 in backend/crates/reev-supervisor/src/rootfs.rs and
    // EXPECTED_SHA256 in ReevDebianRootfs.kt.
    private val expectedSha256 = "534dfa7b43f6a222c7d88645a9a866769f3b4065b21f230fd72660642ceb6e6f"
    private val expectedBytes = 90357752L

    @TaskAction
    fun run() {
        val src = archive.get().asFile
        if (!src.isFile) {
            throw GradleException("Debian rootfs archive missing: expected $src - run scripts/fetch-rootfs.sh")
        }
        val size = src.length()
        if (size != expectedBytes) {
            throw GradleException("Debian rootfs archive is $size bytes, expected $expectedBytes: $src")
        }
        val digest = MessageDigest.getInstance("SHA-256")
        src.inputStream().use { input ->
            val buf = ByteArray(1 shl 16)
            while (true) {
                val n = input.read(buf)
                if (n < 0) break
                digest.update(buf, 0, n)
            }
        }
        val got = digest.digest().joinToString("") { "%02x".format(it) }
        if (!got.equals(expectedSha256, ignoreCase = true)) {
            throw GradleException("Debian rootfs archive sha256 $got != $expectedSha256: $src")
        }
        val out = outputDir.get().asFile
        out.deleteRecursively()
        // The assets root gains a rootfs/ directory, so the APK path is
        // assets/rootfs/debian-rootfs.tar.xz - the exact prefix ReevDebianRootfs reads.
        val dest = out.resolve("rootfs")
        dest.mkdirs()
        src.copyTo(dest.resolve("debian-rootfs.tar.xz"), overwrite = true)
    }
}

val syncDebianRootfs = tasks.register<SyncDebianRootfs>("syncDebianRootfs") {
    archive.set(rootProject.projectDir.resolve("../../backend/assets/rootfs/debian-rootfs.tar.xz"))
    outputDir.set(layout.buildDirectory.dir("generated/debianRootfs"))
}

// Variant API, same reason as syncBuiltinSkills above: the TaskProvider carries the dependency, so
// the sync always runs before packaging.
androidComponents.onVariants { variant ->
    variant.sources.assets?.addGeneratedSourceDirectory(
        syncBuiltinSkills,
        SyncBuiltinSkills::outputDir,
    )
    variant.sources.assets?.addGeneratedSourceDirectory(
        syncBuiltinPlugins,
        SyncBuiltinPlugins::outputDir,
    )
    variant.sources.assets?.addGeneratedSourceDirectory(
        syncDebianRootfs,
        SyncDebianRootfs::outputDir,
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

// The target-platform -> ABI table, asserted. Every shape this build can receive is
// listed with the set the APK must be pinned to, including Flutter's default triple
// (the shape that broke in Dec 2026) and the arm64-only lane the phone runs. It
// compiles nothing and builds no APK: it compares lists, so it costs seconds inside a
// job that already has Gradle configured. It is also the only check that can see a
// mapping that is wrong for arm64 alone, because such a build does not fail - it
// packages the wrong ABIs and succeeds (measured Dec 8: asked for arm64-v8a, packaged
// arm64-v8a + x86_64, BUILD SUCCESSFUL).
tasks.register("checkAbiSelection") {
    group = "verification"
    description = "Assert the target-platform to ABI table the APK packaging depends on."
    doLast {
        val table = listOf(
            // no property: the universal APK, every supported ABI and no others
            null to listOf("arm64-v8a", "x86_64"),
            "" to listOf("arm64-v8a", "x86_64"),
            // the lane the gate's compile job builds
            "android-x64" to listOf("x86_64"),
            // the ABI the phone runs
            "android-arm64" to listOf("arm64-v8a"),
            "android-x64,android-arm64" to listOf("arm64-v8a", "x86_64"),
            "android-arm64,android-x64" to listOf("arm64-v8a", "x86_64"),
            // Flutter's default triple: the shape that pinned the universal APK to arm64-v8a
            "android-arm,android-arm64,android-x64" to listOf("arm64-v8a", "x86_64"),
        )
        val wrong = table.filter { (tp, want) -> reevAbisFor(tp).sorted() != want.sorted() }
        if (wrong.isNotEmpty()) {
            val detail = wrong.joinToString("\n") { (tp, want) ->
                "  -Ptarget-platform=${tp ?: "<unset>"}: the APK would carry ${reevAbisFor(tp)}, not $want"
            }
            throw GradleException("ABI selection is wrong for ${wrong.size} of ${table.size} shapes:\n$detail")
        }
        println("ok: ABI selection matches the table for ${table.size} target-platform shapes")
    }
}

// A cargo-ndk run the kernel kills leaves the previous libreev_android.so sitting in
// src/main/jniLibs, and this build packages whatever is in there without ever looking at a
// mtime. Measured on 2026-12-10 on a 1 CPU / 1993 MB box: a SIGKILLed rustc leaves target/
// byte-identical and cargo exits 101, so the build that died is loud; the APK build after it is
// not, and nothing between the two asks whether the .so it packages came from this tree's
// source. scripts/artifact-fresh.sh makes that assertion where build-native.sh stages the .so.
// This task makes it where the APK is assembled, so a lane that never runs build-native at all
// is covered too.
//
// Not declared as an input on purpose: it reads mtimes. "The artifact is newer than its source"
// is the same question cargo and gradle ask to decide up-to-date, asked at the place the
// artifact is read. A rebuild that changed nothing passes, because the .so is already newer than
// the sources; a build that died after a source changed does not.
val checkJniLibsFresh = tasks.register("checkJniLibsFresh") {
    group = "verification"
    description = "Refuse to package a jniLibs .so older than the Rust source it was built from."
    doLast {
        val jni = project.file("src/main/jniLibs")
        val sos = if (jni.isDirectory) {
            jni.walkTopDown().filter { it.isFile && it.name.endsWith(".so") }.toList()
        } else {
            emptyList()
        }
        if (sos.isEmpty()) {
            logger.lifecycle(
                "checkJniLibsFresh: no .so under $jni, nothing to compare - this build carries no Rust engine",
            )
            return@doLast
        }
        val roots = listOf(
            project.file("../../../backend/crates"),
            project.file("../../../backend/Cargo.lock"),
        )
        val newestSource = roots.filter { it.exists() }
            .flatMap { r -> if (r.isDirectory) r.walkTopDown().filter { it.isFile }.toList() else listOf(r) }
            .maxByOrNull { it.lastModified() }
            ?: throw GradleException(
                "checkJniLibsFresh: no Rust source under $roots, so the freshness of ${sos.size} .so file(s) cannot be asserted",
            )
        val stale = sos.filter { it.lastModified() < newestSource.lastModified() }
        if (stale.isNotEmpty()) {
            val oldest = stale.minByOrNull { it.lastModified() }!!
            throw GradleException(
                "checkJniLibsFresh: ${oldest.relativeTo(project.projectDir)} is older than " +
                    "${newestSource.relativeTo(project.projectDir)}. A killed cargo-ndk build leaves the " +
                    "previous .so there, and this APK would ship Rust that was never compiled. Rebuild the " +
                    "engine (scripts/build-native.sh) before packaging.",
            )
        }
        logger.lifecycle(
            "checkJniLibsFresh: ${sos.size} .so file(s) newer than the newest Rust source " +
                "(${newestSource.relativeTo(project.projectDir)})",
        )
    }
}

// Wired into preBuild so a bare `flutter build apk` runs it: the point is the lane that never
// calls build-native.sh, and a task nobody invokes is the note this change exists to replace.
tasks.matching { it.name == "preBuild" }.configureEach { dependsOn(checkJniLibsFresh) }

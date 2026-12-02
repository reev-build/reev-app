# Gradle wiring (androidTest only, nothing ships in the release APK)
```kotlin
android {
    defaultConfig { ndk { abiFilters += listOf("arm64-v8a") } }          // add "x86_64" for the emulator
    sourceSets["androidTest"].jniLibs.srcDir("src/androidTest/jniLibs")
    packaging { jniLibs { useLegacyPackaging = false } }                 // keep .so uncompressed + page aligned
}
dependencies {
    androidTestImplementation("androidx.test.ext:junit:1.2.1")
    androidTestImplementation("androidx.test:runner:1.6.2")
}
```
Copy `docs/android/kotlin/*.kt` to `app/src/androidTest/java/dev/reev/smoke/`.
Build the library first: `NDK=... scripts/build-android-smoke.sh app/src/androidTest/jniLibs` (add `ABIS="aarch64 x86_64"` for an x86_64 emulator).
Run: `./gradlew connectedDebugAndroidTest` and read the `REEV_SMOKE_REPORT` line from logcat (`adb logcat -d | grep REEV_SMOKE_REPORT`).

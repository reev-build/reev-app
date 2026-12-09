allprojects {
    repositories {
        google()
        mavenCentral()
        // Flutter's engine artifacts (`io.flutter:flutter_embedding_release` and its debug twin) are
        // published to Flutter's own storage and to no other repository. Measured on the engine this
        // SDK pins (243fd893): the .pom is 200 at storage.googleapis.com/download.flutter.io, 404 on
        // Google's Maven, 404 on Maven Central. The Flutter Gradle plugin does add this repository
        // itself, but a plugin subproject's `releaseRuntimeClasspath` can be resolved before that
        // lands - which is how the release APK died six seconds into Gradle asking Maven Central for
        // an artifact it has never hosted, and got a 429 back instead of the 404 it deserved.
        //
        // This adds a source for an artifact the build already pins. It does not change the engine
        // revision, the dependency graph, or what the APK contains.
        maven { url = uri("https://storage.googleapis.com/download.flutter.io") }
    }
}

val newBuildDir: Directory =
    rootProject.layout.buildDirectory
        .dir("../../build")
        .get()
rootProject.layout.buildDirectory.value(newBuildDir)

subprojects {
    val newSubprojectBuildDir: Directory = newBuildDir.dir(project.name)
    project.layout.buildDirectory.value(newSubprojectBuildDir)
}
subprojects {
    project.evaluationDependsOn(":app")
}

tasks.register<Delete>("clean") {
    delete(rootProject.layout.buildDirectory)
}

// CI: AGP lint-vital crashes (Kotlin analysis NoSuchMethodError) on plugin libs; skip it.
gradle.taskGraph.whenReady {
    allTasks.filter { it.name.startsWith("lintVital") }.forEach { it.enabled = false }
}

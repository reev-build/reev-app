package dev.reev.reev_app

import ai.reev.runtime.ReevPlugin
import ai.reev.runtime.ReevTtsPlugin
import io.flutter.embedding.android.FlutterActivity
import io.flutter.embedding.engine.FlutterEngine

class MainActivity : FlutterActivity() {
    override fun configureFlutterEngine(flutterEngine: FlutterEngine) {
        super.configureFlutterEngine(flutterEngine)
        // MethodChannel reev/runtime: start/stop the foreground runtime service, endpoint, setSecure.
        flutterEngine.plugins.add(ReevPlugin())
        // MethodChannel reev/tts: offline TextToSpeech bridge (voice decision 2026-12-03).
        flutterEngine.plugins.add(ReevTtsPlugin())
    }
}

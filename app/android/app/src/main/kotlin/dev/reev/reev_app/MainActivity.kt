package dev.reev.reev_app

import ai.reev.runtime.ReevPlugin
import io.flutter.embedding.android.FlutterActivity
import io.flutter.embedding.engine.FlutterEngine

class MainActivity : FlutterActivity() {
    override fun configureFlutterEngine(flutterEngine: FlutterEngine) {
        super.configureFlutterEngine(flutterEngine)
        // MethodChannel reev/runtime: start/stop the foreground runtime service, endpoint, setSecure.
        flutterEngine.plugins.add(ReevPlugin())
    }
}

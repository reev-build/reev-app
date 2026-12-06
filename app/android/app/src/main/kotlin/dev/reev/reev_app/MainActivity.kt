package dev.reev.reev_app

import ai.reev.runtime.ReevPdfPlugin
import ai.reev.runtime.ReevPlugin
import ai.reev.runtime.ReevShortcutPlugin
import ai.reev.runtime.ReevSharePlugin
import ai.reev.runtime.ReevSpeechPlugin
import ai.reev.runtime.ReevTtsPlugin
import android.content.Intent
import io.flutter.embedding.android.FlutterActivity
import io.flutter.embedding.engine.FlutterEngine

class MainActivity : FlutterActivity() {
    private var share: ReevSharePlugin? = null

    override fun configureFlutterEngine(flutterEngine: FlutterEngine) {
        super.configureFlutterEngine(flutterEngine)
        // MethodChannel reev/runtime: start/stop the foreground runtime service, endpoint, setSecure.
        flutterEngine.plugins.add(ReevPlugin())
        // MethodChannel reev/tts: offline TextToSpeech bridge (voice decision 2026-12-03).
        flutterEngine.plugins.add(ReevTtsPlugin())
        // MethodChannel reev/pdf: PdfRenderer bridge for the document pane's PDF pages.
        flutterEngine.plugins.add(ReevPdfPlugin())
        flutterEngine.plugins.add(ReevShortcutPlugin())
        // MethodChannel reev/speech: SpeechRecognizer bridge (voice input).
        flutterEngine.plugins.add(ReevSpeechPlugin())
        // MethodChannel reev/share: share-sheet intake. Kept so onNewIntent can reach the live instance.
        val sp = ReevSharePlugin()
        share = sp
        flutterEngine.plugins.add(sp)
    }

    /**
     * Flutter calls this when Back reaches the root with nothing left to pop (overlays, dialogs, routes and settings
     * sections have already consumed Back via PopScope/Navigator, so they are unaffected). Default finishes the activity and
     * destroys the UI state; keep the task alive instead so a draft, a scroll position or an open diff survives.
     * Ends: swipe the app out of Recents. The notification Stop ends the run and the service, not the UI.
     */
    override fun popSystemNavigator(): Boolean {
        moveTaskToBack(true)
        return true
    }

    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        // singleTop: a share arriving while REEV is open lands here. ReevSharePlugin registers no new-intent listener
        // of its own, so this is the only path for later shares (the launching intent comes through onAttachedToActivity).
        setIntent(intent)
        share?.handleIntent(intent)
    }
}

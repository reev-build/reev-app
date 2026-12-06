// Live code: the `reev/tts` MethodChannel (offline Android TextToSpeech bridge), registered in MainActivity.kt:21 and
// called from packages/reev_composer/lib/src/speech_output.dart:27 (ChannelSpeechOutputGateway).
// Voice decision (2026-12-03, BE final): on-device TTS - no keys, no per-character cost,
// works offline, private; the reference app has no TTS so there is no parity constraint.
// A backend TTS endpoint is routed through the Dart-side SpeechOutputGateway later; this
// channel stays the on-device backend and its contract does not change.
//   speak({text: string, languageTag?: string}) -> completes when the utterance FINISHES
//     (success(null)); errors as PlatformException on init failure, unsupported language,
//     or engine error. QUEUE_FLUSH: a new speak interrupts the current utterance, whose
//     pending result then completes with success("stopped").
//   stop() -> interrupts the current utterance immediately; its result completes as above.
// The engine is created lazily on the first speak; results posted before init completes
// are queued. Everything runs on the platform (main) thread, which TextToSpeech requires.
package ai.reev.runtime

import android.content.Context
import android.speech.tts.TextToSpeech
import android.speech.tts.UtteranceProgressListener
import io.flutter.embedding.engine.plugins.FlutterPlugin
import io.flutter.plugin.common.MethodCall
import io.flutter.plugin.common.MethodChannel
import java.util.Locale

class ReevTtsPlugin : FlutterPlugin, MethodChannel.MethodCallHandler {
    private lateinit var ch: MethodChannel
    private var app: Context? = null
    private var tts: TextToSpeech? = null
    private var ready = false
    private var initFailed = false
    private var seq = 0

    // speak calls received while the engine initializes; (text, languageTag, result).
    private val pending = ArrayDeque<Triple<Pair<String, String?>, MethodChannel.Result, String>>()

    // utteranceId -> result waiting for completion.
    private val active = mutableMapOf<String, MethodChannel.Result>()

    override fun onAttachedToEngine(binding: FlutterPlugin.FlutterPluginBinding) {
        app = binding.applicationContext
        ch = MethodChannel(binding.binaryMessenger, "reev/tts")
        ch.setMethodCallHandler(this)
    }

    override fun onDetachedFromEngine(binding: FlutterPlugin.FlutterPluginBinding) {
        ch.setMethodCallHandler(null)
        pending.clear()
        active.clear()
        tts?.shutdown()
        tts = null
        ready = false
        app = null
    }

    override fun onMethodCall(call: MethodCall, result: MethodChannel.Result) {
        when (call.method) {
            "speak" -> {
                val text = call.argument<String>("text")
                if (text.isNullOrBlank()) {
                    result.error("BAD_ARGS", "speak needs a non-empty text", null)
                    return
                }
                speak(text, call.argument<String>("languageTag"), result)
            }
            "stop" -> {
                stopCurrent()
                result.success(null)
            }
            else -> result.notImplemented()
        }
    }

    private fun speak(text: String, languageTag: String?, result: MethodChannel.Result) {
        if (initFailed) {
            result.error("INIT_FAILED", "TextToSpeech engine failed to initialize", null)
            return
        }
        val engine = tts
        if (engine == null || !ready) {
            val id = "reev-tts-${++seq}"
            pending.addLast(Triple(text to languageTag, result, id))
            if (engine == null) initEngine()
            return
        }
        startUtterance(engine, text, languageTag, result)
    }

    private fun initEngine() {
        val ctx = app ?: run {
            initFailed = true
            drainPending { it.error("NO_CONTEXT", "TTS engine has no context", null) }
            return
        }
        tts = TextToSpeech(ctx) { status ->
            if (status == TextToSpeech.SUCCESS) {
                ready = true
                val queued = pending.toList()
                pending.clear()
                for ((args, res, _) in queued) startUtterance(tts!!, args.first, args.second, res)
            } else {
                initFailed = true
                drainPending { it.error("INIT_FAILED", "TextToSpeech init status $status", null) }
            }
        }
        tts?.setOnUtteranceProgressListener(object : UtteranceProgressListener() {
            override fun onStart(utteranceId: String) {}
            override fun onDone(utteranceId: String) {
                active.remove(utteranceId)?.success(null)
            }
            @Deprecated("API < 21 signature")
            override fun onError(utteranceId: String) {
                active.remove(utteranceId)?.error("TTS_ERROR", "utterance failed", null)
            }
            override fun onError(utteranceId: String, errorCode: Int) {
                active.remove(utteranceId)?.error("TTS_ERROR", "utterance failed ($errorCode)", null)
            }
            override fun onStop(utteranceId: String, interrupted: Boolean) {
                active.remove(utteranceId)?.success("stopped")
            }
        })
    }

    private fun startUtterance(
        engine: TextToSpeech,
        text: String,
        languageTag: String?,
        result: MethodChannel.Result,
    ) {
        if (!languageTag.isNullOrEmpty()) {
            val availability = engine.setLanguage(Locale.forLanguageTag(languageTag))
            if (availability == TextToSpeech.LANG_MISSING_DATA ||
                availability == TextToSpeech.LANG_NOT_SUPPORTED
            ) {
                result.error("LANG_UNSUPPORTED", "no TTS data for $languageTag", null)
                return
            }
        }
        val id = "reev-tts-${++seq}"
        active[id] = result
        engine.speak(text, TextToSpeech.QUEUE_FLUSH, null, id)
    }

    private fun stopCurrent() {
        tts?.stop()
        // Some engines never deliver onStop; complete any waiters so Dart futures never hang.
        val waiters = active.values.toList()
        active.clear()
        for (res in waiters) res.success("stopped")
    }

    private inline fun drainPending(fail: (MethodChannel.Result) -> Unit) {
        val queued = pending.toList()
        pending.clear()
        for ((_, res, _) in queued) fail(res)
    }
}

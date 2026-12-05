// MethodChannel `reev/speech`: Android SpeechRecognizer bridge for voice input (counterpart of reev/tts).
//   available() -> {available, onDevice}: a recognition service exists / an on-device recognizer exists (API 31+ only; false below).
//   listen({languageTag?: string, onDeviceOnly?: bool}) -> completes with {onDevice: bool} once the recognizer is ready for speech;
//       onDevice is the recognizer that ACTUALLY ran. Errors (PlatformException): PERMISSION_DENIED (details.permanent true when the
//       system will no longer prompt), NO_ACTIVITY, BUSY (a session or a permission prompt is already open), UNAVAILABLE,
//       ON_DEVICE_UNAVAILABLE (onDeviceOnly requested and not possible, nothing was recorded), START_FAILED, or a recognizer error code
//       delivered before it was ready.
//   stop()   -> stops recording and lets the recognizer deliver the final result. Idempotent: with nothing running it is a no-op success.
//       If the recognizer never delivers (3 s), a "final" with the last partial text is pushed so the session still ends exactly once.
//   cancel() -> abandons the session; nothing more is pushed. Safe with nothing running. Landing while listen() is still starting (permission
//       prompt open, or recognizer not yet ready) it cancels that start: no recognizer is left alive, and the pending listen() completes
//       with {onDevice:false, cancelled:true} (success, not an error).
// Lifecycle: the plugin watches the app's activity pause/stop itself (Dart does not). A live dictation is stopped (final text delivered)
//   when the app leaves the foreground. A permission prompt pausing the activity does not end anything: only a live session is touched.
// Pushed back with invokeMethod: "partial" {text}, "final" {text, onDevice}, "error" {code, message}. Exactly one of final/error ends a session
// that was not cancelled. error codes: PERMISSION_DENIED, NO_MATCH, SPEECH_TIMEOUT, NETWORK, NETWORK_TIMEOUT, AUDIO, SERVER, BUSY, CLIENT, TOO_MANY_REQUESTS, SERVER_DISCONNECTED, LANGUAGE_NOT_SUPPORTED, LANGUAGE_UNAVAILABLE, CANNOT_CHECK_SUPPORT, CANNOT_LISTEN_TO_DOWNLOAD_EVENTS, UNKNOWN (message carries the integer).
// RECORD_AUDIO goes through ReevPlugin's permission listener (ReevPlugin.requestRecordAudio). Everything runs on the main thread, which
// SpeechRecognizer requires. The recognizer is created lazily per session and destroyed when the session ends.
package ai.reev.runtime

import android.app.Activity
import android.app.Application
import android.content.Context
import android.os.Handler
import android.os.Looper
import android.content.Intent
import android.os.Build
import android.os.Bundle
import android.speech.RecognitionListener
import android.speech.RecognizerIntent
import android.speech.SpeechRecognizer
import io.flutter.embedding.engine.plugins.FlutterPlugin
import io.flutter.plugin.common.MethodCall
import io.flutter.plugin.common.MethodChannel

class ReevSpeechPlugin : FlutterPlugin, MethodChannel.MethodCallHandler {
    private lateinit var ch: MethodChannel
    private var app: Context? = null
    private var rec: SpeechRecognizer? = null
    private var sessionOnDevice = false
    private var starting: MethodChannel.Result? = null   // listen() result, completed at onReadyForSpeech or first error
    private var permissionOpen = false
    private var sessionLive = false
    private val main = Handler(Looper.getMainLooper())
    private var req = 0                                  // listen request id: cancel() bumps it so a late permission answer starts nothing
    private var lastPartial = ""
    private var lifecycle: Application.ActivityLifecycleCallbacks? = null
    private var gen = 0                                  // session id: events from a cancelled session are dropped

    override fun onAttachedToEngine(b: FlutterPlugin.FlutterPluginBinding) {
        app = b.applicationContext
        ch = MethodChannel(b.binaryMessenger, "reev/speech"); ch.setMethodCallHandler(this)
        val cb = object : Application.ActivityLifecycleCallbacks {
            override fun onActivityPaused(a: Activity) { stopForLifecycle() }
            override fun onActivityStopped(a: Activity) { stopForLifecycle() }
            override fun onActivityCreated(a: Activity, s: Bundle?) {}
            override fun onActivityStarted(a: Activity) {}
            override fun onActivityResumed(a: Activity) {}
            override fun onActivitySaveInstanceState(a: Activity, o: Bundle) {}
            override fun onActivityDestroyed(a: Activity) {}
        }
        lifecycle = cb
        (app as? Application)?.registerActivityLifecycleCallbacks(cb)
    }
    /** Pause/stop with a live session: stop recording, deliver what was heard. Does nothing while only a permission prompt is open. */
    private fun stopForLifecycle() { if (sessionLive) stopSession() }
    private fun stopSession() {
        val r = rec ?: return
        try { r.stopListening() } catch (_: Throwable) {}
        val id = gen
        main.postDelayed({
            if (id != gen || !sessionLive) return@postDelayed
            val t = lastPartial; val od = sessionOnDevice
            val s = starting; starting = null
            endSession()
            s?.success(mapOf("onDevice" to od))
            ch.invokeMethod("final", mapOf("text" to t, "onDevice" to od))
        }, 3000)
    }
    override fun onDetachedFromEngine(b: FlutterPlugin.FlutterPluginBinding) {
        ch.setMethodCallHandler(null)
        lifecycle?.let { (app as? Application)?.unregisterActivityLifecycleCallbacks(it) }; lifecycle = null
        req++
        val s = starting; starting = null
        endSession(); s?.error("UNAVAILABLE", "engine detached", null)
        app = null
    }

    override fun onMethodCall(call: MethodCall, result: MethodChannel.Result) {
        when (call.method) {
            "available" -> {
                val c = app
                if (c == null) { result.success(mapOf("available" to false, "onDevice" to false)); return }
                result.success(mapOf("available" to SpeechRecognizer.isRecognitionAvailable(c), "onDevice" to onDeviceAvailable(c)))
            }
            "listen" -> listen(call.argument<String>("languageTag"), call.argument<Boolean>("onDeviceOnly") == true, result)
            "stop" -> { if (sessionLive) stopSession(); result.success(null) }
            "cancel" -> {
                req++
                val s = starting; starting = null
                endSession(); s?.success(mapOf("onDevice" to false, "cancelled" to true))
                result.success(null)
            }
            else -> result.notImplemented()
        }
    }

    private fun onDeviceAvailable(c: Context): Boolean =
        Build.VERSION.SDK_INT >= 31 && try { SpeechRecognizer.isOnDeviceRecognitionAvailable(c) } catch (_: Throwable) { false }

    private fun listen(languageTag: String?, onDeviceOnly: Boolean, result: MethodChannel.Result) {
        val c = app ?: run { result.error("UNAVAILABLE", "no context", null); return }
        if (sessionLive || starting != null || permissionOpen) { result.error("BUSY", "a voice session is already active", null); return }
        permissionOpen = true
        val myReq = ++req
        ReevPlugin.requestRecordAudio { state ->
            permissionOpen = false
            if (myReq != req) { result.success(mapOf("onDevice" to false, "cancelled" to true)); return@requestRecordAudio }
            if (app == null) { result.error("UNAVAILABLE", "engine detached", null); return@requestRecordAudio }
            when (state) {
                "granted" -> start(c, languageTag, onDeviceOnly, result)
                "denied" -> result.error("PERMISSION_DENIED", "Microphone permission was denied", mapOf("permanent" to false))
                "denied_permanent" -> result.error("PERMISSION_DENIED", "Microphone permission is blocked; enable it in system settings", mapOf("permanent" to true))
                "busy" -> result.error("BUSY", "a permission prompt is already open", null)
                else -> result.error("NO_ACTIVITY", "no foreground activity to ask for the microphone", null)
            }
        }
    }

    private fun start(c: Context, languageTag: String?, onDeviceOnly: Boolean, result: MethodChannel.Result) {
        if (sessionLive || starting != null) { result.error("BUSY", "a voice session is already active", null); return }
        val onDevice = onDeviceAvailable(c)
        if (onDeviceOnly && !onDevice) { result.error("ON_DEVICE_UNAVAILABLE", "no on-device recognizer on this device", null); return }
        if (!onDevice && !SpeechRecognizer.isRecognitionAvailable(c)) { result.error("UNAVAILABLE", "no speech recognition service on this device", null); return }
        val r = try {
            if (onDevice && Build.VERSION.SDK_INT >= 31) SpeechRecognizer.createOnDeviceSpeechRecognizer(c) else SpeechRecognizer.createSpeechRecognizer(c)
        } catch (t: Throwable) { result.error("START_FAILED", "${t.javaClass.simpleName}: ${t.message}", null); return }
        val id = ++gen
        rec = r; sessionOnDevice = onDevice; sessionLive = true; starting = result; lastPartial = ""
        r.setRecognitionListener(object : RecognitionListener {
            override fun onReadyForSpeech(p: Bundle?) {
                if (id != gen) return
                starting?.success(mapOf("onDevice" to sessionOnDevice)); starting = null
            }
            override fun onPartialResults(p: Bundle?) { if (id == gen) text(p)?.let { lastPartial = it; ch.invokeMethod("partial", mapOf("text" to it)) } }
            override fun onResults(p: Bundle?) {
                if (id != gen) return
                val t = text(p) ?: ""
                val od = sessionOnDevice
                val s = starting; starting = null
                endSession()
                // A final before ready (very short audio): still complete the pending listen so the Dart future never hangs.
                s?.success(mapOf("onDevice" to od))
                ch.invokeMethod("final", mapOf("text" to t, "onDevice" to od))
            }
            override fun onError(code: Int) {
                if (id != gen) return
                val (name, msg) = mapError(code)
                val s = starting; starting = null
                endSession()
                if (s != null) s.error(name, msg, null)   // failed before ready: reported as the listen() result
                else ch.invokeMethod("error", mapOf("code" to name, "message" to msg))
            }
            override fun onBeginningOfSpeech() {}
            override fun onRmsChanged(v: Float) {}
            override fun onBufferReceived(b: ByteArray?) {}
            override fun onEndOfSpeech() {}
            override fun onEvent(t: Int, b: Bundle?) {}
        })
        val i = Intent(RecognizerIntent.ACTION_RECOGNIZE_SPEECH)
            .putExtra(RecognizerIntent.EXTRA_LANGUAGE_MODEL, RecognizerIntent.LANGUAGE_MODEL_FREE_FORM)
            .putExtra(RecognizerIntent.EXTRA_PARTIAL_RESULTS, true)
            .putExtra(RecognizerIntent.EXTRA_MAX_RESULTS, 1)
            .putExtra(RecognizerIntent.EXTRA_PREFER_OFFLINE, true)
            .putExtra(RecognizerIntent.EXTRA_CALLING_PACKAGE, c.packageName)
        if (!languageTag.isNullOrEmpty()) i.putExtra(RecognizerIntent.EXTRA_LANGUAGE, languageTag)
        try { r.startListening(i) } catch (t: Throwable) {
            val s = starting; starting = null
            endSession(); s?.error("START_FAILED", "${t.javaClass.simpleName}: ${t.message}", null)
        }
    }

    private fun text(b: Bundle?): String? = b?.getStringArrayList(SpeechRecognizer.RESULTS_RECOGNITION)?.firstOrNull()?.takeIf { it.isNotBlank() }

    private fun mapError(code: Int): Pair<String, String> = when (code) {
        SpeechRecognizer.ERROR_INSUFFICIENT_PERMISSIONS -> "PERMISSION_DENIED" to "Microphone permission missing"
        SpeechRecognizer.ERROR_NO_MATCH -> "NO_MATCH" to "nothing recognized"
        SpeechRecognizer.ERROR_SPEECH_TIMEOUT -> "SPEECH_TIMEOUT" to "no speech heard"
        SpeechRecognizer.ERROR_NETWORK -> "NETWORK" to "network error"
        SpeechRecognizer.ERROR_NETWORK_TIMEOUT -> "NETWORK_TIMEOUT" to "network timeout"
        SpeechRecognizer.ERROR_AUDIO -> "AUDIO" to "audio recording error"
        SpeechRecognizer.ERROR_SERVER -> "SERVER" to "recognizer server error"
        SpeechRecognizer.ERROR_RECOGNIZER_BUSY -> "BUSY" to "recognizer busy"
        SpeechRecognizer.ERROR_CLIENT -> "CLIENT" to "client error"
        // API 31+ codes as literals (the constants need a newer compileSdk than API 30 devices).
        10 -> "TOO_MANY_REQUESTS" to "too many recognition requests"
        11 -> "SERVER_DISCONNECTED" to "recognizer service disconnected"
        12 -> "LANGUAGE_NOT_SUPPORTED" to "language not supported by the recognizer"
        13 -> "LANGUAGE_UNAVAILABLE" to "language pack not installed for the recognizer"
        14 -> "CANNOT_CHECK_SUPPORT" to "cannot check language support"
        15 -> "CANNOT_LISTEN_TO_DOWNLOAD_EVENTS" to "cannot listen to language pack download events"
        else -> "UNKNOWN" to "recognizer error $code"
    }

    /** Invalidates the session first so late callbacks from the destroyed recognizer are dropped. */
    private fun endSession() {
        gen++
        sessionLive = false
        val r = rec; rec = null
        if (r != null) { try { r.cancel() } catch (_: Throwable) {}; try { r.destroy() } catch (_: Throwable) {} }
    }
}

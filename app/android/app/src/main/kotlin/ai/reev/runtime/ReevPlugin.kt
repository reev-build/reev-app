// SKELETON, not compiled (Flutter plugin glue, app lane may replace). MethodChannel `reev/runtime`:
//   start() -> starts the foreground service (call from a user action while the app is visible)
//   stop()  -> stops it
//   endpoint() -> {port, token} from process memory, or null before RUNTIME_READY / after stop
//   setSecure(bool) -> FLAG_SECURE on the activity (screens that show keys; also blanks the recents thumbnail)
// The token only travels over this in-process channel. Never log it or put it in an Intent, prefs or a notification.
package ai.reev.runtime

import android.app.Activity
import android.content.Intent
import android.view.WindowManager
import io.flutter.embedding.engine.plugins.FlutterPlugin
import io.flutter.embedding.engine.plugins.activity.ActivityAware
import io.flutter.embedding.engine.plugins.activity.ActivityPluginBinding
import io.flutter.plugin.common.MethodCall
import io.flutter.plugin.common.MethodChannel

class ReevPlugin : FlutterPlugin, ActivityAware, MethodChannel.MethodCallHandler {
    private lateinit var ch: MethodChannel
    private var activity: Activity? = null
    private var ctx: android.content.Context? = null

    override fun onAttachedToEngine(b: FlutterPlugin.FlutterPluginBinding) {
        ctx = b.applicationContext
        ch = MethodChannel(b.binaryMessenger, "reev/runtime"); ch.setMethodCallHandler(this)
    }
    override fun onDetachedFromEngine(b: FlutterPlugin.FlutterPluginBinding) { ch.setMethodCallHandler(null) }
    override fun onAttachedToActivity(b: ActivityPluginBinding) { activity = b.activity }
    override fun onDetachedFromActivity() { activity = null }
    override fun onReattachedToActivityForConfigChanges(b: ActivityPluginBinding) { activity = b.activity }
    override fun onDetachedFromActivityForConfigChanges() { activity = null }

    override fun onMethodCall(call: MethodCall, r: MethodChannel.Result) {
        when (call.method) {
            "start" -> { ctx!!.startForegroundService(Intent(ctx, ReevRuntimeService::class.java)); r.success(null) }
            "stop" -> { ctx!!.stopService(Intent(ctx, ReevRuntimeService::class.java)); r.success(null) }
            "endpoint" -> {
                val e = ReevRuntimeService.endpoint.get()
                r.success(e?.let { mapOf("port" to it.port, "token" to it.token) })
            }
            "setSecure" -> {
                val on = call.argument<Boolean>("on") == true
                activity?.runOnUiThread {
                    if (on) activity?.window?.setFlags(WindowManager.LayoutParams.FLAG_SECURE, WindowManager.LayoutParams.FLAG_SECURE)
                    else activity?.window?.clearFlags(WindowManager.LayoutParams.FLAG_SECURE)
                }
                r.success(null)
            }
            else -> r.notImplemented()
        }
    }
}

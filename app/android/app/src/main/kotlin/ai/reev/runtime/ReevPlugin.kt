// SKELETON, not compiled (Flutter plugin glue, app lane may replace). MethodChannel `reev/runtime`:
//   start() -> starts the foreground service (call from a user action while the app is visible)
//   stop()  -> stops it
//   endpoint() -> {port, token} from process memory, or null before RUNTIME_READY / after stop
//   notify({kind: approval|done, id, title, text}) -> posts a PRIVATE-visibility notification (generic text only)
//   notificationsPermission() -> true when POST_NOTIFICATIONS is granted (always true below API 33)
//   requestNotificationsPermission() -> prompts (API 33+) and returns the grant result
//   hasAllFilesAccess() -> true when the app may read/write all files (MANAGE_EXTERNAL_STORAGE on API 30+, WRITE_EXTERNAL_STORAGE below)
//   requestAllFilesAccess() -> opens the system all-files-access screen (API 30+) or prompts (API 29-); returns the CURRENT state,
//     so callers re-check hasAllFilesAccess() when the app resumes
//   setSecure(bool) -> FLAG_SECURE on the activity (screens that show keys; also blanks the recents thumbnail)
// The token only travels over this in-process channel. Never log it or put it in an Intent, prefs or a notification.
package ai.reev.runtime

import android.app.Activity
import android.content.Intent
import android.Manifest
import android.content.pm.PackageManager
import android.os.Build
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
    private var binding: ActivityPluginBinding? = null
    private var pendingPerm: MethodChannel.Result? = null
    private val permListener = io.flutter.plugin.common.PluginRegistry.RequestPermissionsResultListener { code, _, res ->
        if (code != PERM_REQ) return@RequestPermissionsResultListener false
        pendingPerm?.success(res.isNotEmpty() && res[0] == PackageManager.PERMISSION_GRANTED); pendingPerm = null
        true
    }
    private fun notifGranted(): Boolean = Build.VERSION.SDK_INT < 33 ||
        ctx!!.checkSelfPermission(Manifest.permission.POST_NOTIFICATIONS) == PackageManager.PERMISSION_GRANTED

    private fun allFilesGranted(): Boolean =
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) android.os.Environment.isExternalStorageManager()
        else ctx?.checkSelfPermission(Manifest.permission.WRITE_EXTERNAL_STORAGE) == PackageManager.PERMISSION_GRANTED

    override fun onAttachedToEngine(b: FlutterPlugin.FlutterPluginBinding) {
        ctx = b.applicationContext
        ch = MethodChannel(b.binaryMessenger, "reev/runtime"); ch.setMethodCallHandler(this)
    }
    override fun onDetachedFromEngine(b: FlutterPlugin.FlutterPluginBinding) { ch.setMethodCallHandler(null) }
    override fun onAttachedToActivity(b: ActivityPluginBinding) { activity = b.activity; binding = b; b.addRequestPermissionsResultListener(permListener) }
    override fun onDetachedFromActivity() { binding?.removeRequestPermissionsResultListener(permListener); binding = null; activity = null }
    override fun onReattachedToActivityForConfigChanges(b: ActivityPluginBinding) { activity = b.activity; binding = b; b.addRequestPermissionsResultListener(permListener) }
    override fun onDetachedFromActivityForConfigChanges() { binding?.removeRequestPermissionsResultListener(permListener); binding = null; activity = null }

    override fun onMethodCall(call: MethodCall, r: MethodChannel.Result) {
        when (call.method) {
            "start" -> { ctx!!.startForegroundService(Intent(ctx, ReevRuntimeService::class.java)); r.success(null) }
            "stop" -> { ctx!!.stopService(Intent(ctx, ReevRuntimeService::class.java)); r.success(null) }
            "endpoint" -> {
                val e = ReevRuntimeService.endpoint.get()
                r.success(e?.let { mapOf("port" to it.port, "token" to it.token) })
            }
            "notify" -> {
                val id = call.argument<Int>("id") ?: 1
                val title = call.argument<String>("title") ?: ""
                val text = call.argument<String>("text") ?: ""
                if (call.argument<String>("kind") == "approval") ReevNotifier.approval(ctx!!, id, title, text)
                else ReevNotifier.done(ctx!!, id, title, text)
                r.success(null)
            }
            "notificationsPermission" -> r.success(notifGranted())
            "requestNotificationsPermission" -> {
                val a = activity
                if (notifGranted()) r.success(true)
                else if (a == null || pendingPerm != null) r.success(false)
                else { pendingPerm = r; a.requestPermissions(arrayOf(Manifest.permission.POST_NOTIFICATIONS), PERM_REQ) }
            }
            "hasAllFilesAccess" -> r.success(allFilesGranted())
            "requestAllFilesAccess" -> {
                val a = activity
                if (allFilesGranted()) r.success(true)
                else if (a == null) r.success(false)
                else if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
                    val uri = android.net.Uri.parse("package:" + a.packageName)
                    try { a.startActivity(Intent(android.provider.Settings.ACTION_MANAGE_APP_ALL_FILES_ACCESS_PERMISSION, uri)) }
                    catch (e: Exception) { a.startActivity(Intent(android.provider.Settings.ACTION_MANAGE_ALL_FILES_ACCESS_PERMISSION)) }
                    r.success(false)
                } else if (pendingPerm != null) r.success(false)
                else { pendingPerm = r; a.requestPermissions(arrayOf(Manifest.permission.WRITE_EXTERNAL_STORAGE), PERM_REQ) }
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
    companion object { private const val PERM_REQ = 7301 }
}

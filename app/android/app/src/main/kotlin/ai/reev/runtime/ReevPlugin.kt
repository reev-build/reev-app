// Live code: the `reev/runtime` Flutter plugin glue, registered in MainActivity.kt:19 and called from
// lib/shell/runtime_channel.dart:62.
//   start() -> starts the foreground service (call from a user action while the app is visible)
//   stop()  -> stops it
//   endpoint() -> {port, token} from process memory, or null before RUNTIME_READY / after stop
//   notify({kind: approval|done, id, title, text}) -> posts a PRIVATE-visibility notification (generic text only)
//   notificationsPermission() -> true when POST_NOTIFICATIONS is granted (always true below API 33)
//   requestNotificationsPermission() -> prompts (API 33+) and returns the grant result
//   openNotificationSettings() -> opens this app's notification settings page (below API 26, the app details page). This is the route
//     back after a deny: Android does not show the POST_NOTIFICATIONS prompt a second time, so the system page is the only way in.
//     Returns true when a settings screen started.
//   hasAllFilesAccess() -> true when the app may read/write all files (MANAGE_EXTERNAL_STORAGE on API 30+, WRITE_EXTERNAL_STORAGE below)
//   requestAllFilesAccess() -> opens the system all-files-access screen (API 30+) or prompts (API 29-); returns the CURRENT state,
//     so callers re-check hasAllFilesAccess() when the app resumes
//   pickFolder() -> opens the system folder picker and returns {"path": "/storage/emulated/0/..."} or null if cancelled.
//       Errors: UNSUPPORTED_FOLDER (provider folder with no filesystem path), NO_ACTIVITY, BUSY.
//   openExternal(path) -> true when the chooser started (ACTION_VIEW via FileProvider content:// URI), false when no app/activity or path unreadable
//   shareExternal({path, mime?, subject?}) -> true when the share sheet started (ACTION_SEND via the same FileProvider content:// URI), false when
//     the activity is gone, the file is absent or empty, or nothing can take it. The URI points at the file itself, so what the recipient gets is
//     the writer's own bytes and never a copy a reader made of them.
//   startState() -> {state: starting|ready|failed|crashed|interrupted, error?, detail?, stoppedByUser: bool}: why the hub did not start (service records it) or that it died.
//     "interrupted": the process died mid-boot and left a half-built sandbox behind; the next start redoes that work.
//     stoppedByUser is true after the notification's Stop until the next start (app start, Retry, share); a crash leaves it false. While it is true
//     state still reads "starting" (no endpoint, no error), so callers must check stoppedByUser first.
//   resetLocalState() -> stops the hub and deletes engine/agent state, chats and sessions; keeps reev_prefs.json, filesDir/workspace and filesDir/attachments
//   setNotificationStrings({runningTitle, stopLabel, approvalTitle, approvalBody, doneTitle, doneBody, channelRun, channelApproval, channelDone}) -> stores the
//     localized text the service uses for notifications it posts itself (call on start and on locale change)
//   setRunActive({active: bool}) -> holds/releases the run PARTIAL_WAKE_LOCK (20 min cap, re-send every <=10 min while active)
//   microphonePermission() -> true when RECORD_AUDIO is granted; requestMicrophonePermission() -> prompts, returns the grant result
//   setSecure(bool) -> FLAG_SECURE on the activity (screens that show keys; also blanks the recents thumbnail)
// The token only travels over this in-process channel. Never log it or put it in an Intent, prefs or a notification.
package ai.reev.runtime

import android.app.Activity
import android.content.Intent
import android.Manifest
import android.content.pm.PackageManager
import android.net.Uri
import android.os.Build
import android.os.Environment
import android.provider.DocumentsContract
import android.provider.Settings
import android.view.WindowManager
import dev.reev.reev_app.R
import io.flutter.embedding.engine.plugins.FlutterPlugin
import io.flutter.embedding.engine.plugins.activity.ActivityAware
import io.flutter.embedding.engine.plugins.activity.ActivityPluginBinding
import io.flutter.plugin.common.MethodCall
import io.flutter.plugin.common.MethodChannel

class ReevPlugin : FlutterPlugin, ActivityAware, MethodChannel.MethodCallHandler {
    private lateinit var ch: MethodChannel
    /** The pane's half of the agent browser: which surface to show, where to go, where it is. */
    private lateinit var bch: MethodChannel
    private var activity: Activity? = null
    private var ctx: android.content.Context? = null
    private var binding: ActivityPluginBinding? = null
    private var pendingPerm: MethodChannel.Result? = null
    private var pendingMic: ((String) -> Unit)? = null
    private var pendingLocation: ((String) -> Unit)? = null
    private val permListener = io.flutter.plugin.common.PluginRegistry.RequestPermissionsResultListener { code, _, res ->
        if (code == PERM_MIC) {
            // RECORD_AUDIO for reev/speech (same listener, second request code). Denial is reported, never swallowed.
            val cb = pendingMic; pendingMic = null
            val granted = res.isNotEmpty() && res[0] == PackageManager.PERMISSION_GRANTED
            val permanent = !granted && activity?.shouldShowRequestPermissionRationale(Manifest.permission.RECORD_AUDIO) == false
            cb?.invoke(if (granted) "granted" else if (permanent) "denied_permanent" else "denied")
            return@RequestPermissionsResultListener true
        }
        if (code == PERM_LOCATION) {
            // The embedded browser's location grant (ReevBrowserHost). FINE and COARSE are asked for
            // together, so "any granted" is the answer: a user who picks Approximate gets COARSE only,
            // and WebView can use that.
            val cb = pendingLocation; pendingLocation = null
            val granted = res.isNotEmpty() && res.any { it == PackageManager.PERMISSION_GRANTED }
            val permanent = !granted && activity?.shouldShowRequestPermissionRationale(Manifest.permission.ACCESS_FINE_LOCATION) == false
            cb?.invoke(if (granted) "granted" else if (permanent) "denied_permanent" else "denied")
            return@RequestPermissionsResultListener true
        }
        if (code != PERM_REQ) return@RequestPermissionsResultListener false
        pendingPerm?.success(res.isNotEmpty() && res[0] == PackageManager.PERMISSION_GRANTED); pendingPerm = null
        true
    }
    private var pendingStorage: MethodChannel.Result? = null
    private var pendingPick: MethodChannel.Result? = null
    /**
     * The previous start died while unpacking the rootfs. Read from the candidate directory at
     * `start`, because that is the only moment the evidence exists: the Rust boot deletes the
     * directory at the beginning of every attempt, and a finished one is renamed into place.
     * Kept for this process so `startState` can say what happened instead of reporting a plain
     * "starting", which made a killed boot byte-identical to a slow one.
     */
    private var interruptedBoot = false
    private val storageListener = io.flutter.plugin.common.PluginRegistry.RequestPermissionsResultListener { code, _, res ->
        if (code != PERM_STORAGE) return@RequestPermissionsResultListener false
        pendingStorage?.success(res.isNotEmpty() && res.all { it == PackageManager.PERMISSION_GRANTED }); pendingStorage = null
        true
    }
    private val resultListener = io.flutter.plugin.common.PluginRegistry.ActivityResultListener { code, resultCode, data ->
        if (code != PICK_REQ) return@ActivityResultListener false
        val r = pendingPick; pendingPick = null
        val uri = data?.data
        if (r == null) return@ActivityResultListener true
        if (resultCode != Activity.RESULT_OK || uri == null) { r.success(null); return@ActivityResultListener true }
        val path = treeUriToPath(uri)
        if (path == null) r.error("UNSUPPORTED_FOLDER", "This folder has no filesystem path. Pick a folder on internal storage or an SD card.", null)
        else r.success(mapOf("path" to path))
        true
    }
    /** content://com.android.externalstorage.documents/tree/primary%3ADocuments%2FX -> /storage/emulated/0/Documents/X */
    private fun treeUriToPath(uri: Uri): String? {
        if (uri.authority != "com.android.externalstorage.documents") return null
        val id = try { DocumentsContract.getTreeDocumentId(uri) } catch (e: Exception) { return null }
        val i = id.indexOf(':'); if (i < 0) return null
        val vol = id.substring(0, i); val rel = id.substring(i + 1)
        val base = if (vol == "primary") "/storage/emulated/0" else "/storage/$vol"
        return if (rel.isEmpty()) base else "$base/$rel"
    }
    private fun allFilesGranted(): Boolean =
        if (Build.VERSION.SDK_INT >= 30) Environment.isExternalStorageManager()
        else ctx!!.checkSelfPermission(Manifest.permission.READ_EXTERNAL_STORAGE) == PackageManager.PERMISSION_GRANTED &&
            ctx!!.checkSelfPermission(Manifest.permission.WRITE_EXTERNAL_STORAGE) == PackageManager.PERMISSION_GRANTED
    private fun notifGranted(): Boolean = Build.VERSION.SDK_INT < 33 ||
        ctx!!.checkSelfPermission(Manifest.permission.POST_NOTIFICATIONS) == PackageManager.PERMISSION_GRANTED

    override fun onAttachedToEngine(b: FlutterPlugin.FlutterPluginBinding) {
        ctx = b.applicationContext
        ch = MethodChannel(b.binaryMessenger, "reev/runtime"); ch.setMethodCallHandler(this)
        // The side pane shows the agent's OWN WebView through a platform view over the one the host
        // already owns - never a second browser. The host is the singleton the runtime service
        // attached at start (ReevRuntimeService), so the surface outlives any screen.
        b.platformViewRegistry.registerViewFactory("reev/browser_surface", ReevBrowserSurfaceFactory { ReevBrowserHost.current })
        bch = MethodChannel(b.binaryMessenger, "reev/browser"); bch.setMethodCallHandler(BrowserControl())
        current = this
        // The embedded browser asks the page's location permission through this, because the host's
        // own file must typecheck without the Flutter embedding on the classpath.
        ReevBrowserHost.locationGrantRequester = { cb -> requestFineLocation(cb) }
        // The permission dialog's words, from res/values/strings.xml: the host cannot name a resource
        // id (it compiles without the generated R) and the tree does not allow a literal in Kotlin.
        val c0 = b.applicationContext
        ReevBrowserHost.promptStrings = BrowserPromptStrings(
            title = c0.getString(R.string.reev_browser_perm_location_title),
            message = c0.getString(R.string.reev_browser_perm_location_message),
            allow = c0.getString(R.string.reev_browser_perm_allow),
            deny = c0.getString(R.string.reev_browser_perm_deny))
    }
    override fun onDetachedFromEngine(b: FlutterPlugin.FlutterPluginBinding) { ch.setMethodCallHandler(null); bch.setMethodCallHandler(null); ReevBrowserHost.locationGrantRequester = { cb -> cb("no_activity") }; ReevBrowserHost.promptStrings = null; if (current === this) current = null }
    override fun onAttachedToActivity(b: ActivityPluginBinding) { activity = b.activity; binding = b; b.addRequestPermissionsResultListener(permListener); b.addRequestPermissionsResultListener(storageListener); b.addActivityResultListener(resultListener); ReevBrowserHost.paneActivity = b.activity; ReevBrowserHost.current?.attachActivity(b.activity) }
    override fun onDetachedFromActivity() { failMic(); failLocation(); binding?.removeRequestPermissionsResultListener(permListener); binding?.removeRequestPermissionsResultListener(storageListener); binding?.removeActivityResultListener(resultListener); binding = null; activity = null; ReevBrowserHost.paneActivity = null; ReevBrowserHost.current?.attachActivity(null) }
    override fun onReattachedToActivityForConfigChanges(b: ActivityPluginBinding) { activity = b.activity; binding = b; b.addRequestPermissionsResultListener(permListener); b.addRequestPermissionsResultListener(storageListener); b.addActivityResultListener(resultListener); ReevBrowserHost.paneActivity = b.activity; ReevBrowserHost.current?.attachActivity(b.activity) }
    override fun onDetachedFromActivityForConfigChanges() { failMic(); failLocation(); binding?.removeRequestPermissionsResultListener(permListener); binding?.removeRequestPermissionsResultListener(storageListener); binding?.removeActivityResultListener(resultListener); binding = null; activity = null; ReevBrowserHost.paneActivity = null; ReevBrowserHost.current?.attachActivity(null) }

    private fun failMic() { val cb = pendingMic; pendingMic = null; cb?.invoke("no_activity") }
    private fun failLocation() { val cb = pendingLocation; pendingLocation = null; cb?.invoke("no_activity") }
    private fun micGranted(): Boolean = (ctx ?: activity)!!.checkSelfPermission(Manifest.permission.RECORD_AUDIO) == PackageManager.PERMISSION_GRANTED
    /** Result: granted | denied | denied_permanent | no_activity | busy. Always calls back exactly once, on the main thread. */
    private fun requestMic(cb: (String) -> Unit) {
        val a = activity
        when {
            (ctx ?: a) == null -> cb("no_activity")
            micGranted() -> cb("granted")
            a == null -> cb("no_activity")
            pendingMic != null -> cb("busy")
            else -> { pendingMic = cb; a.requestPermissions(arrayOf(Manifest.permission.RECORD_AUDIO), PERM_MIC) }
        }
    }
    /** Result: granted | denied | denied_permanent | no_activity | busy. Always calls back exactly once, on the main thread. */
    private fun requestFineLocation(cb: (String) -> Unit) {
        val a = activity
        val c = ctx ?: a
        when {
            c == null -> cb("no_activity")
            locationGranted(c) -> cb("granted")
            a == null -> cb("no_activity")
            pendingLocation != null -> cb("busy")
            else -> {
                pendingLocation = cb
                // Both, in one request: on API 31+ a request for FINE on its own is ignored, and the
                // dialog it shows offers "Approximate", which grants COARSE only.
                a.requestPermissions(arrayOf(Manifest.permission.ACCESS_FINE_LOCATION, Manifest.permission.ACCESS_COARSE_LOCATION), PERM_LOCATION)
            }
        }
    }
    private fun locationGranted(c: android.content.Context): Boolean =
        c.checkSelfPermission(Manifest.permission.ACCESS_FINE_LOCATION) == PackageManager.PERMISSION_GRANTED ||
        c.checkSelfPermission(Manifest.permission.ACCESS_COARSE_LOCATION) == PackageManager.PERMISSION_GRANTED

    override fun onMethodCall(call: MethodCall, r: MethodChannel.Result) {
        when (call.method) {
            "start" -> {
                // Was unconditional success. Not-allowed / security failures now reach Dart as START_FAILED.
                interruptedBoot = java.io.File(ctx!!.cacheDir, ROOTFS_CANDIDATE).exists()
                if (interruptedBoot) android.util.Log.w("REEV", "REEV_BOOT_INTERRUPTED previous start died while unpacking the sandbox")
                try { ctx!!.startForegroundService(Intent(ctx, ReevRuntimeService::class.java)); r.success(null) }
                catch (t: Throwable) { r.error("START_FAILED", "${t.javaClass.simpleName}: ${t.message}", null) }
            }
            "startState" -> {
                // {state: starting|ready|failed|crashed|interrupted, error?: text, detail?: native phase text}.
                // "failed": the service recorded why the hub did not start. "crashed": the engine reports it died after start.
                // "interrupted": the previous process died mid-boot (see interruptedBoot); the boot now running is redoing it.
                val e = ReevRuntimeService.endpoint.get()
                val err = ReevRuntimeService.startError.get()
                var native: String? = null; var detail: String? = null
                try {
                    val j = org.json.JSONObject(ReevNative.state())
                    native = j.optString("state"); detail = j.optString("detail").ifEmpty { null }
                } catch (_: Throwable) {}
                val state = when {
                    err != null -> "failed"
                    e != null && native == "crashed" -> "crashed"
                    e != null -> "ready"
                    interruptedBoot -> "interrupted"
                    else -> "starting"
                }
                if (state == "interrupted" && detail == null) detail = "the previous start was interrupted while unpacking the sandbox"
                r.success(mapOf("state" to state, "error" to (err ?: if (state == "crashed") detail else null), "detail" to detail,
                    "stoppedByUser" to ReevRuntimeService.stoppedByUser.get()))
            }
            "resetLocalState" -> {
                // "Clear the engine, keep my stuff": stops the hub, then deletes ONLY the named engine state and scratch under
                // filesDir (RESET_DELETE, all regenerated at the next start) and empties cacheDir. Everything else is untouched:
                // workspace/, attachments/, user-roots.json, active-workspace.json, agent/sessions, agent/harness.json,
                // agent/settings.json, workflows/, agent/auth/, reev_prefs.json. dataDir (.zcode/hub-secret) is never touched.
                val c: android.content.Context? = ctx ?: activity
                if (c == null) r.error("RESET_FAILED", "no context", null)
                else try {
                    try { c.stopService(android.content.Intent(c, ReevRuntimeService::class.java)) } catch (_: Throwable) {}
                    try { ReevNative.stop() } catch (_: Throwable) {}
                    ReevRuntimeService.endpoint.set(null)
                    ReevRuntimeService.startError.set(null)
                    var ok = true
                    for (rel in RESET_DELETE) {
                        val f = java.io.File(c.filesDir, rel)
                        // Never follow a path out of filesDir.
                        if (!f.canonicalPath.startsWith(c.filesDir.canonicalPath + java.io.File.separator)) continue
                        if (f.exists() && !f.deleteRecursively()) ok = false
                    }
                    c.cacheDir.listFiles()?.forEach { if (!it.deleteRecursively()) ok = false }
                    r.success(ok)
                } catch (t: Throwable) { r.error("RESET_FAILED", t.message ?: t.javaClass.simpleName, null) }
            }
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
            "openNotificationSettings" -> {
                // The route back after a deny. Android will not show the POST_NOTIFICATIONS prompt again once it has been
                // denied, so the app has to send the person to the page that owns the switch. ACTION_APP_NOTIFICATION_SETTINGS
                // exists from API 26; below that the app details page carries the same switch. Returns false when no activity
                // could start it, so Dart can tell "opened" from "nothing happened" and does not claim a route it lacks.
                val a = activity
                if (a == null) r.success(false)
                else {
                    val details = Intent(Settings.ACTION_APPLICATION_DETAILS_SETTINGS, Uri.parse("package:" + a.packageName))
                    val ok = try {
                        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) {
                            a.startActivity(Intent(Settings.ACTION_APP_NOTIFICATION_SETTINGS)
                                .putExtra(Settings.EXTRA_APP_PACKAGE, a.packageName))
                        } else {
                            a.startActivity(details)
                        }
                        true
                    } catch (t: Throwable) {
                        // A ROM without the notification-settings activity: the app's own details page is one step further
                        // from the switch but still shows it.
                        try { a.startActivity(details); true } catch (t2: Throwable) { false }
                    }
                    r.success(ok)
                }
            }
            "setNotificationStrings" -> {
                // Dart's localized catalog text for the notifications the service posts on its own. Keys: runningTitle, stopLabel,
                // approvalTitle, approvalBody, doneTitle, doneBody, channelRun, channelApproval, channelDone (all optional strings).
                val c = ctx ?: activity
                if (c == null) r.error("NO_CONTEXT", "no context", null)
                else {
                    @Suppress("UNCHECKED_CAST") val m = (call.arguments as? Map<String, Any?>) ?: emptyMap()
                    ReevNotifStrings.set(c, m); r.success(null)
                }
            }
            "setRunActive" -> {
                // {active: bool}. Dart's "any session running or awaiting input" signal. true takes (or refreshes) the run wake lock with a
                // 20 min cap, so Dart re-sends it at least every 10 min while a run is active; false releases it.
                val c = ctx ?: activity
                if (c == null) r.error("NO_CONTEXT", "no context", null)
                else { ReevRunLock.set(c, call.argument<Boolean>("active") == true); r.success(null) }
            }
            "microphonePermission" -> r.success(micGranted())
            "requestMicrophonePermission" -> requestMic { r.success(it == "granted") }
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
                } else if (pendingStorage != null) r.success(false)
                else { pendingStorage = r; a.requestPermissions(arrayOf(Manifest.permission.READ_EXTERNAL_STORAGE, Manifest.permission.WRITE_EXTERNAL_STORAGE), PERM_STORAGE) }
            }
            "openExternal" -> {
                val a = activity
                val path = call.argument<String>("path")
                if (a == null || path == null) r.success(false)
                else try {
                    val f = java.io.File(path)
                    val uri = androidx.core.content.FileProvider.getUriForFile(a, a.packageName + ".reevfiles", f)
                    val mime = android.webkit.MimeTypeMap.getSingleton()
                        .getMimeTypeFromExtension(f.extension.lowercase()) ?: "*/*"
                    val view = Intent(Intent.ACTION_VIEW).setDataAndType(uri, mime)
                        .addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION)
                    val chooser = Intent.createChooser(view, null)
                        .addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION)
                    chooser.clipData = android.content.ClipData.newRawUri(f.name, uri)
                    a.startActivity(chooser)
                    r.success(true)
                } catch (e: Exception) { r.success(false) }
            }
            "shareExternal" -> {
                val a = activity
                val path = call.argument<String>("path")
                if (a == null || path == null) r.success(false)
                else try {
                    val f = java.io.File(path)
                    // Absent and empty are the same answer: a half-written document would reach the recipient as one that
                    // parses as nothing, and the caller has a sentence for "nothing recorded yet" already.
                    if (!f.isFile || f.length() <= 0L) r.success(false)
                    else {
                        val uri = androidx.core.content.FileProvider.getUriForFile(a, a.packageName + ".reevfiles", f)
                        val mime = call.argument<String>("mime")
                            ?: android.webkit.MimeTypeMap.getSingleton().getMimeTypeFromExtension(f.extension.lowercase())
                            ?: "application/octet-stream"
                        val send = Intent(Intent.ACTION_SEND).setType(mime)
                            .putExtra(Intent.EXTRA_STREAM, uri)
                            .addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION)
                        call.argument<String>("subject")?.let { send.putExtra(Intent.EXTRA_SUBJECT, it) }
                        send.clipData = android.content.ClipData.newRawUri(f.name, uri)
                        val chooser = Intent.createChooser(send, null)
                            .addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION)
                        a.startActivity(chooser)
                        r.success(true)
                    }
                } catch (e: Exception) { r.success(false) }
            }
            "pickFolder" -> {
                val a = activity
                if (a == null) r.error("NO_ACTIVITY", "no foreground activity", null)
                else if (pendingPick != null) r.error("BUSY", "a folder picker is already open", null)
                else { pendingPick = r; a.startActivityForResult(Intent(Intent.ACTION_OPEN_DOCUMENT_TREE), PICK_REQ) }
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
    /**
     * `reev/browser` - the side pane's view of the agent's browser. Every answer carries
     * `supported`, so a build with no host attached (unit tests, no engine yet) renders instead of
     * throwing. The pane never creates a browser of its own: it asks which surface to show.
     *
     *   surface()                    -> {supported, workspaceKey, url, title}
     *   state({workspaceKey})        -> {supported, url, title}
     *   navigate({workspaceKey, url})-> {supported, url} or {supported, error, message}
     *   reload({workspaceKey})       -> {supported}
     */
    private inner class BrowserControl : MethodChannel.MethodCallHandler {
        override fun onMethodCall(call: MethodCall, r: MethodChannel.Result) {
            val host = ReevBrowserHost.current
            if (host == null) { r.success(mapOf("supported" to false)); return }
            val key = call.argument<String>("workspaceKey") ?: host.surfaceKey()
            try {
                when (call.method) {
                    "surface" -> {
                        val s = host.stateOf(key)
                        r.success(mapOf("supported" to true, "workspaceKey" to key,
                            "url" to s.optString("url"), "title" to s.optString("title")))
                    }
                    "state" -> {
                        val s = host.stateOf(key)
                        r.success(mapOf("supported" to true, "url" to s.optString("url"), "title" to s.optString("title")))
                    }
                    "navigate" -> {
                        val url = call.argument<String>("url") ?: throw IllegalArgumentException("url is required")
                        r.success(mapOf("supported" to true, "url" to host.navigateFromUi(key, url)))
                    }
                    "reload" -> { host.reloadFromUi(key); r.success(mapOf("supported" to true)) }
                    else -> r.notImplemented()
                }
            } catch (e: ReevBrowserHost.Blocked) {
                // A refused URL is an answer, not a channel error: the pane shows why.
                r.success(mapOf("supported" to true, "error" to "navigation_blocked", "message" to (e.message ?: "blocked")))
            } catch (t: Throwable) {
                r.success(mapOf("supported" to true, "error" to "execution_error", "message" to (t.message ?: t.javaClass.simpleName)))
            }
        }
    }

    companion object { private const val PERM_REQ = 7301; private const val PERM_STORAGE = 7302; private const val PICK_REQ = 7303; private const val PERM_MIC = 7304; private const val PERM_LOCATION = 7305
        /** Mirrors reev_supervisor's BootPaths::rootfs_candidate: <cacheDir>/debian-rootfs.candidate. */
        private const val ROOTFS_CANDIDATE = "debian-rootfs.candidate"
        @Volatile private var current: ReevPlugin? = null
        /** Used by ReevSpeechPlugin so RECORD_AUDIO goes through this plugin's one permission listener. Main thread only. */
        fun requestRecordAudio(cb: (String) -> Unit) { val p = current; if (p == null) cb("no_activity") else p.requestMic(cb) }
        /** The only filesDir paths resetLocalState deletes (engine state and scratch; all regenerate). */
        private val RESET_DELETE = listOf(
            "agent/usage.db", "agent/route_outcomes.db", "agent/recall.sqlite", "agent/mailbox",
            "snapshots", "empty-openssl.cnf", "selftest.txt") }
}

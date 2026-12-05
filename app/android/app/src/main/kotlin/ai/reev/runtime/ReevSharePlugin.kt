// MethodChannel `reev/share`: Android share-sheet intake (ACTION_SEND / ACTION_SEND_MULTIPLE).
//   take()  -> null when nothing is pending, else {text: string?, files: [{path, name, mime, size}], errors: [{name, code}]}.
//              Does not consume: the same payload is returned until clear(). If a copy is still running, the result completes when it ends.
//   clear() -> forgets the payload and deletes the staged copies (cacheDir/share/<batch>/). Call after the files are attached or the user dismisses.
// Pushed to Dart (invokeMethod on this channel): "shared" with no arguments, after a NEW share finished staging while the engine is up
// (warm onNewIntent). Dart then calls take(). A cold launch needs no push: Dart calls take() once after start.
// Every content:// stream is copied into cacheDir/share/ immediately, because the sender's URI grant ends with the receiving activity.
// Caps (backend/crates/reev-protocol/src/limits.rs): ATTACHMENT_MAX_BYTES = 20 MiB per file; ATTACHMENT_UPLOAD_MAX_STAGED_BYTES = 64 MiB is the
// server-wide staged budget across concurrent uploads, not a per-file limit. Here: 20 MiB per file, 64 MiB total per share.
// A stream over a cap, an unreadable stream or a non-content:// URI becomes an `errors` entry, never a crash, and never blocks the rest.
// A share must not restart the engine: this plugin never touches the hub. If no hub is up (cold share) it asks ReevRuntimeService to start,
// and the service adopts a live hub when one exists (see its onStartCommand guard).
package ai.reev.runtime

import android.app.Activity
import android.content.ContentResolver
import android.content.Context
import android.content.Intent
import android.net.Uri
import android.os.Build
import android.os.Handler
import android.os.Looper
import android.provider.OpenableColumns
import io.flutter.embedding.engine.plugins.FlutterPlugin
import io.flutter.embedding.engine.plugins.activity.ActivityAware
import io.flutter.embedding.engine.plugins.activity.ActivityPluginBinding
import io.flutter.plugin.common.MethodCall
import io.flutter.plugin.common.MethodChannel
import java.io.File
import java.util.concurrent.Executors

class ReevSharePlugin : FlutterPlugin, ActivityAware, MethodChannel.MethodCallHandler {
    private lateinit var ch: MethodChannel
    private var app: Context? = null
    private var activity: Activity? = null
    private val main = Handler(Looper.getMainLooper())
    private val io = Executors.newSingleThreadExecutor()

    // Main-thread state.
    private var payload: Map<String, Any?>? = null
    private var staging = 0                      // copies in flight
    private val waiting = ArrayList<MethodChannel.Result>()
    private var lastHandled: Intent? = null      // same Intent object is never ingested twice (config change re-attach)
    private val batches = ArrayList<File>()      // staged dirs belonging to `payload`

    override fun onAttachedToEngine(b: FlutterPlugin.FlutterPluginBinding) {
        app = b.applicationContext
        ch = MethodChannel(b.binaryMessenger, "reev/share"); ch.setMethodCallHandler(this)
    }
    override fun onDetachedFromEngine(b: FlutterPlugin.FlutterPluginBinding) {
        ch.setMethodCallHandler(null); io.shutdown()
        val w = waiting.toList(); waiting.clear(); for (r in w) r.success(null)
        app = null
    }
    override fun onAttachedToActivity(b: ActivityPluginBinding) { activity = b.activity; handleIntent(b.activity.intent) }
    override fun onDetachedFromActivity() { activity = null }
    override fun onReattachedToActivityForConfigChanges(b: ActivityPluginBinding) { activity = b.activity; handleIntent(b.activity.intent) }
    override fun onDetachedFromActivityForConfigChanges() { activity = null }

    override fun onMethodCall(call: MethodCall, r: MethodChannel.Result) {
        when (call.method) {
            "take" -> if (staging > 0) waiting.add(r) else r.success(payload)
            "clear" -> { clearPayload(); r.success(null) }
            else -> r.notImplemented()
        }
    }

    /** Main thread. Called for the launching intent, from the ActivityAware callbacks, and by MainActivity.onNewIntent. */
    fun handleIntent(intent: Intent?) {
        val ctx = app ?: return
        if (intent == null || intent === lastHandled) return
        val action = intent.action
        if (action != Intent.ACTION_SEND && action != Intent.ACTION_SEND_MULTIPLE) return
        // Relaunch from Recents replays the original share intent; that is not a new share.
        if (intent.flags and Intent.FLAG_ACTIVITY_LAUNCHED_FROM_HISTORY != 0) { lastHandled = intent; return }
        lastHandled = intent

        val text = intent.getCharSequenceExtra(Intent.EXTRA_TEXT)?.toString()?.takeIf { it.isNotBlank() }
        val uris = ArrayList<Uri>()
        try {
            if (action == Intent.ACTION_SEND_MULTIPLE) {
                val l = if (Build.VERSION.SDK_INT >= 33) intent.getParcelableArrayListExtra(Intent.EXTRA_STREAM, Uri::class.java)
                        else @Suppress("DEPRECATION") intent.getParcelableArrayListExtra<Uri>(Intent.EXTRA_STREAM)
                if (l != null) uris.addAll(l.filterNotNull())
            } else {
                val u = if (Build.VERSION.SDK_INT >= 33) intent.getParcelableExtra(Intent.EXTRA_STREAM, Uri::class.java)
                        else @Suppress("DEPRECATION") intent.getParcelableExtra<Uri>(Intent.EXTRA_STREAM)
                if (u != null) uris.add(u)
            }
        } catch (_: Throwable) { /* malformed extras: treat as no streams */ }
        val fallbackMime = intent.type
        if (text == null && uris.isEmpty()) return

        // A cold share needs a hub. Starting the service is safe with a live hub: onStartCommand adopts it instead of restarting.
        if (ReevRuntimeService.endpoint.get() == null) {
            try { ctx.startForegroundService(Intent(ctx, ReevRuntimeService::class.java)) } catch (_: Throwable) { /* Dart's own start() reports START_FAILED */ }
        }

        purgeOld(ctx)
        staging++
        val resolver = ctx.contentResolver
        val batchDir = File(File(ctx.cacheDir, "share"), "b" + System.currentTimeMillis() + "-" + (seq++))
        io.execute {
            val files = ArrayList<Map<String, Any?>>()
            val errors = ArrayList<Map<String, Any?>>()
            var total = 0L
            if (uris.isNotEmpty()) batchDir.mkdirs()
            for (u in uris) {
                val name = displayName(resolver, u)
                try {
                    if (u.scheme != ContentResolver.SCHEME_CONTENT) { errors.add(err(name, "UNSUPPORTED_URI")); continue }
                    val declared = declaredSize(resolver, u)
                    if (declared > MAX_FILE_BYTES || declared > MAX_BYTES - total) { errors.add(err(name, "TOO_LARGE")); continue }
                    val out = uniqueFile(batchDir, safeName(name))
                    var copied = 0L; var over = false
                    val ins = resolver.openInputStream(u)
                    if (ins == null) { errors.add(err(name, "UNREADABLE")); continue }
                    ins.use { i -> out.outputStream().use { o ->
                        val buf = ByteArray(64 * 1024)
                        while (true) {
                            val n = i.read(buf); if (n < 0) break
                            if (copied + n > MAX_FILE_BYTES || total + copied + n > MAX_BYTES) { over = true; break }
                            o.write(buf, 0, n); copied += n
                        }
                    } }
                    if (over) { out.delete(); errors.add(err(name, "TOO_LARGE")); continue }
                    total += copied
                    files.add(mapOf("path" to out.absolutePath, "name" to out.name,
                        "mime" to (resolver.getType(u) ?: fallbackMime ?: "application/octet-stream"), "size" to copied))
                } catch (_: SecurityException) { errors.add(err(name, "PERMISSION_DENIED"))
                } catch (_: Throwable) { errors.add(err(name, "COPY_FAILED")) }
            }
            main.post {
                staging--
                // A newer share replaces the pending one; the older staged copies are removed with it.
                if (payload != null) deleteBatches()
                if (files.isNotEmpty()) batches.add(batchDir) else batchDir.deleteRecursively()
                payload = mapOf("text" to text, "files" to files, "errors" to errors)
                if (staging == 0) {
                    val w = waiting.toList(); waiting.clear(); for (r in w) r.success(payload)
                }
                if (app != null) try { ch.invokeMethod("shared", null) } catch (_: Throwable) {}
            }
        }
    }

    private fun clearPayload() {
        payload = null
        deleteBatches()
        // The launching intent stays on the activity; neutralize it so a recreated activity does not re-ingest the share.
        activity?.let { a -> try { if (a.intent?.action.let { it == Intent.ACTION_SEND || it == Intent.ACTION_SEND_MULTIPLE }) a.intent = Intent(Intent.ACTION_MAIN) } catch (_: Throwable) {} }
    }
    private fun deleteBatches() { val l = batches.toList(); batches.clear(); io.execute { for (d in l) d.deleteRecursively() } }

    /** Staged dirs left by an earlier process life (never cleared) are removed after a day. */
    private fun purgeOld(ctx: Context) {
        val cutoff = System.currentTimeMillis() - 24L * 3600_000
        val live = batches.toSet()
        io.execute { File(ctx.cacheDir, "share").listFiles()?.forEach { if (it !in live && it.lastModified() < cutoff) it.deleteRecursively() } }
    }

    private fun err(name: String, code: String): Map<String, Any?> = mapOf("name" to name, "code" to code)
    private fun displayName(r: ContentResolver, u: Uri): String {
        try { r.query(u, arrayOf(OpenableColumns.DISPLAY_NAME), null, null, null)?.use { c ->
            if (c.moveToFirst()) { val i = c.getColumnIndex(OpenableColumns.DISPLAY_NAME); if (i >= 0) c.getString(i)?.let { if (it.isNotBlank()) return it } } } } catch (_: Throwable) {}
        return u.lastPathSegment?.substringAfterLast('/')?.takeIf { it.isNotBlank() } ?: "shared"
    }
    private fun declaredSize(r: ContentResolver, u: Uri): Long {
        try { r.query(u, arrayOf(OpenableColumns.SIZE), null, null, null)?.use { c ->
            if (c.moveToFirst()) { val i = c.getColumnIndex(OpenableColumns.SIZE); if (i >= 0 && !c.isNull(i)) return c.getLong(i) } } } catch (_: Throwable) {}
        return -1L
    }
    /** Basename only, no separators or control characters, bounded length: the name becomes a path under our cache. */
    private fun safeName(n: String): String {
        val b = n.substringAfterLast('/').substringAfterLast('\\').replace(Regex("[\\u0000-\\u001f:*?\"<>|]"), "_").trim().trimStart('.')
        val s = if (b.isEmpty()) "shared" else b
        return if (s.length <= 120) s else { val ext = s.substringAfterLast('.', ""); s.take(100) + if (ext.isNotEmpty() && ext.length <= 10) ".$ext" else "" }
    }
    private fun uniqueFile(dir: File, name: String): File {
        var f = File(dir, name); var i = 1
        val stem = name.substringBeforeLast('.', name); val ext = name.substringAfterLast('.', "")
        while (f.exists()) { f = File(dir, if (ext.isEmpty() || stem == name) "$stem ($i)" else "$stem ($i).$ext"); i++ }
        return f
    }

    companion object {
        /** ATTACHMENT_MAX_BYTES in backend/crates/reev-protocol/src/limits.rs: 20 MiB per attachment. */
        const val MAX_FILE_BYTES = 20L * 1024 * 1024
        /** ATTACHMENT_UPLOAD_MAX_STAGED_BYTES in the same file: 64 MiB staged budget, applied here as the total for one share. */
        const val MAX_BYTES = 64L * 1024 * 1024
        private var seq = 0
    }
}

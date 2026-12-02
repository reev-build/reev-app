// SKELETON, not compiled or run (no APK builds until 100%). Foreground service for the in-process hub (JNI).
// Supersedes NodeRuntimeService.java; see android/runtime-delta/NOTES.md for the design reasons.
package ai.reev.runtime

import android.app.*
import android.content.Context
import android.content.Intent
import android.content.pm.ServiceInfo
import android.os.Binder
import android.os.Build
import android.os.IBinder
import org.json.JSONObject
import java.io.File
import java.util.concurrent.Executors
import java.util.concurrent.atomic.AtomicReference

/** In-process hub (JNI, same process as Flutter): one runtime, one lifecycle. Service exists only to keep the process
 *  foreground-priority while work is active. Start it from a user action (app in foreground). */
class ReevRuntimeService : Service() {
    data class Endpoint(val port: Int, val token: String)
    companion object {
        const val CH_RUN = "reev-run"            // ongoing, LOW
        const val CH_APPROVAL = "reev-approval"  // HIGH: needs the user
        const val CH_DONE = "reev-done"          // DEFAULT: run finished
        const val ACTION_STOP = "ai.reev.STOP"
        @Volatile var endpoint = AtomicReference<Endpoint?>(null)  // read by the Flutter plugin
    }
    private val io = Executors.newSingleThreadExecutor()
    private var browser: ReevBrowserHost? = null
    private val binder = object : Binder() { fun endpoint() = Companion.endpoint.get() }

    override fun onCreate() {
        val nm = getSystemService(NotificationManager::class.java)
        nm.createNotificationChannel(NotificationChannel(CH_RUN, "Agent running", NotificationManager.IMPORTANCE_LOW))
        nm.createNotificationChannel(NotificationChannel(CH_APPROVAL, "Approval needed", NotificationManager.IMPORTANCE_HIGH))
        nm.createNotificationChannel(NotificationChannel(CH_DONE, "Run finished", NotificationManager.IMPORTANCE_DEFAULT))
    }

    override fun onStartCommand(i: Intent?, f: Int, id: Int): Int {
        if (i?.action == ACTION_STOP) { stopSelf(); return START_NOT_STICKY }
        val stop = PendingIntent.getService(this, 0, Intent(this, javaClass).setAction(ACTION_STOP), PendingIntent.FLAG_IMMUTABLE)
        val n = Notification.Builder(this, CH_RUN).setContentTitle("Reev agent is running")
            .setSmallIcon(android.R.drawable.stat_notify_sync).setOngoing(true)
            .addAction(Notification.Action.Builder(null, "Stop", stop).build()).build()
        if (Build.VERSION.SDK_INT >= 34) startForeground(1, n, ServiceInfo.FOREGROUND_SERVICE_TYPE_SPECIAL_USE) else startForeground(1, n)
        io.execute {
            val ca = ReevCaBundle.build(File("/system/etc/security/cacerts"), File(filesDir, "reev-ca-bundle.pem"))
            val cfg = JSONObject().put("filesDir", filesDir.absolutePath).put("cacheDir", cacheDir.absolutePath)
                .put("nativeDir", applicationInfo.nativeLibraryDir).put("workspace", File(filesDir, "workspace").absolutePath)
                .put("caBundle", ca?.absolutePath ?: JSONObject.NULL)
                .put("powerMode", "balanced")
            // missing/unlinked libreev_android.so must not crash the service: stop quietly, Dart falls back to the connect screen
            val res = try { JSONObject(ReevNative.start(cfg.toString())) } catch (_: Throwable) { stopSelf(); return@execute }
            if (res.optBoolean("ok")) {
                // Token stays in memory + the same process. Never log it, never put it in an Intent extra or notification.
                endpoint.set(Endpoint(res.getInt("port"), res.getString("token")))
                // agent browser tool: WebView host on the main looper's context; replies go straight back to the engine.
                // Guarded: if attach fails (e.g. older native lib), the hub still works and the failure lands in logcat.
                try {
                    ReevNative.browserAttach(ReevBrowserHost(applicationContext) { ReevNative.browserReply(it) }.also { browser = it })
                    android.util.Log.i("ReevRuntime", "browser host attached")
                } catch (t: Throwable) {
                    android.util.Log.e("ReevRuntime", "browserAttach failed - agent browser tool unavailable", t)
                }
                // approval needed / run finished -> generic lock-screen notification (ids stay in Rust, no titles or command text)
                // runCatching: no UnsatisfiedLinkError crash if the native lib/symbol is absent
                runCatching { ReevNative.setNotifier(object : ReevNotifyListener {
                    override fun onNotification(json: String) {
                        val n = try { JSONObject(json) } catch (_: Exception) { return }
                        val id = (n.optString("interactionId").ifEmpty { n.optString("sessionId") }).hashCode()
                        when (n.optString("kind")) {
                            "approvalNeeded" -> ReevNotifier.approval(applicationContext, id, "Approval needed", "Open REEV to review.")
                            "runCompleted" -> ReevNotifier.done(applicationContext, id, "Run finished", "Open REEV to see the result.")
                        }
                    }
                }) }
                sendBroadcast(Intent("ai.reev.RUNTIME_READY").setPackage(packageName)) // no payload
            } else stopSelf()
        }
        return START_NOT_STICKY  // restart only on user action; sticky restarts from background are blocked on API 31+ anyway
    }

    // Android 15+: only dataSync/mediaProcessing time out, specialUse does not. Keep onTimeout for safety.
    override fun onTimeout(startId: Int, fgsType: Int) { stopSelf() }
    override fun onBind(i: Intent?): IBinder = binder
    override fun onDestroy() { endpoint.set(null); runCatching { ReevNative.browserAttach(null) }; runCatching { ReevNative.setNotifier(null) }; runCatching { ReevNative.stop() }; io.shutdownNow(); super.onDestroy() }
}

/** Called by the hub's event hook (JNI callback or a localhost subscriber) when an approval or completion occurs while backgrounded. */
object ReevNotifier {
    fun approval(c: Context, id: Int, text: String) = post(c, ReevRuntimeService.CH_APPROVAL, id, "Approval needed", text)
    fun done(c: Context, id: Int, text: String) = post(c, ReevRuntimeService.CH_DONE, id, "Run finished", text)
    // Localized title/text come from the app (catalog keys); never pass command text, URLs or secrets.
    fun approval(c: Context, id: Int, title: String, text: String) = post(c, ReevRuntimeService.CH_APPROVAL, id, title, text)
    fun done(c: Context, id: Int, title: String, text: String) = post(c, ReevRuntimeService.CH_DONE, id, title, text)
    private fun post(c: Context, ch: String, id: Int, title: String, text: String) {
        val open = PendingIntent.getActivity(c, id, c.packageManager.getLaunchIntentForPackage(c.packageName), PendingIntent.FLAG_IMMUTABLE)
        // Keep text generic ("Approval needed in project X"); never put command text, URLs or secrets on the lock screen.
        c.getSystemService(NotificationManager::class.java).notify(id, Notification.Builder(c, ch)
            .setSmallIcon(android.R.drawable.stat_notify_sync).setContentTitle(title).setContentText(text)
            .setContentIntent(open).setAutoCancel(true).setVisibility(Notification.VISIBILITY_PRIVATE).build())
    }
}

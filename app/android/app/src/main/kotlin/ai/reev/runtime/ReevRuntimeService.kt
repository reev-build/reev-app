// Live code. Foreground service for the in-process hub (JNI).
// Supersedes NodeRuntimeService.java; see android/runtime-delta/NOTES.md for the design reasons.
package ai.reev.runtime

import android.app.*
import android.content.Context
import android.content.Intent
import android.content.pm.ServiceInfo
import android.os.Binder
import android.os.Build
import android.os.Process
import android.os.SystemClock
import android.os.IBinder
import dev.reev.reev_app.R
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
        /** A tap on an approval notification's Allow or Deny. Carries the request and the option it stands for. */
        const val ACTION_ANSWER = "ai.reev.ANSWER"
        const val EXTRA_REQUEST_ID = "requestId"
        const val EXTRA_OPTION_ID = "optionId"
        const val EXTRA_NOTIF_ID = "notifId"
        @Volatile var endpoint = AtomicReference<Endpoint?>(null)  // read by the Flutter plugin
        /** Why the hub did not start (null = no failure recorded). Read by the plugin's startState(); text only, never a token. */
        val startError = AtomicReference<String?>(null)
        /** True from the notification's Stop until the hub is started again. Lets the app tell "the user stopped it" from "it died".
         *  Process memory only: a new process starts clean, and the app's own cold start starts the hub anyway. Read via reev/runtime startState. */
        val stoppedByUser = java.util.concurrent.atomic.AtomicBoolean(false)
        fun fail(why: String) = startError.set(why.take(300))
    }
    /**
     * One log line per boot step, in the app's own log: elapsed milliseconds since the process
     * started, so a slow first launch can be attributed to a step instead of to "startup". Read
     * over adb under the tag REEVPERF; the Dart half of the same measurement writes its own
     * numbers to <filesDir>/perf/perf.jsonl. Never logs a token, a path or a command.
     */
    private fun perf(name: String, extra: String = "") {
        val ms = SystemClock.elapsedRealtime() - Process.getStartElapsedRealtime()
        android.util.Log.i("REEVPERF", "{\"kind\":\"step\",\"name\":\"$name\",\"ms\":$ms$extra}")
    }

    private val io = Executors.newSingleThreadExecutor()
    private var browser: ReevBrowserHost? = null
    private var tzReceiver: android.content.BroadcastReceiver? = null
    private val binder = object : Binder() { fun endpoint() = Companion.endpoint.get() }

    override fun onCreate() {
        val nm = getSystemService(NotificationManager::class.java)
        ReevNotifStrings.ensureChannels(this)
    }

    override fun onStartCommand(i: Intent?, f: Int, id: Int): Int {
        if (i?.action == ACTION_STOP) { stoppedByUser.set(true); stopSelf(); return START_NOT_STICKY }
        // A tap on an approval notification's Allow or Deny. Not a start: it must not re-announce the hub,
        // re-post the running notification or touch startError, so it returns before any of that.
        if (i != null && i.action == ACTION_ANSWER) return answerFromNotification(i)
        stoppedByUser.set(false)  // any start (app start, retry, share) is the user wanting the hub again
        val stop = PendingIntent.getService(this, 0, Intent(this, javaClass).setAction(ACTION_STOP), PendingIntent.FLAG_IMMUTABLE)
        val n = Notification.Builder(this, CH_RUN).setContentTitle(ReevNotifStrings.get(this, ReevNotifStrings.RUNNING_TITLE))
            .setSmallIcon(android.R.drawable.stat_notify_sync).setOngoing(true)
            .addAction(Notification.Action.Builder(null, ReevNotifStrings.get(this, ReevNotifStrings.STOP), stop).build()).build()
        if (Build.VERSION.SDK_INT >= 34) startForeground(1, n, ServiceInfo.FOREGROUND_SERVICE_TYPE_SPECIAL_USE) else startForeground(1, n)
        startError.set(null)
        // Relaunch with the process (and so this service and its hub) still alive: the hub is already running and
        // `endpoint` is current. Starting again would run ReevNative.start a second time; a refusal there goes to
        // fail() + stopSelf(), whose onDestroy stops the RUNNING hub and clears the endpoint that Dart just read.
        // So: keep the live hub, and only announce it again.
        if (endpoint.get() != null) {
            val alive = try { JSONObject(ReevNative.state()).optString("state") != "crashed" } catch (_: Throwable) { false }
            if (alive) { sendBroadcast(Intent("ai.reev.RUNTIME_READY").setPackage(packageName)); return START_NOT_STICKY }
            endpoint.set(null)
            try { ReevNative.stop() } catch (_: Throwable) {}
        }
        io.execute {
            // Executor.execute has no Future to capture a throw, so anything escaping this Runnable reaches the
            // thread's uncaught handler, and on Android that kills the process before a reason is recorded. Most
            // steps below are guarded where a failure is survivable, but two are not - the browser attach
            // (UnsatisfiedLinkError when the native lib or symbol is missing) and ReevCaBundle.build (an
            // IOException from a full or unwritable filesDir) - and a condition that persists turns a failed
            // start into a crash loop. One catch at the boundary: record why, stop, and let the next start try
            // again with the reason visible in startState instead of the app dying without one.
            try {
                perf("service_io_start")
                // A second start queued behind one that was still in flight (Retry, relaunch while starting): the first
                // already published the endpoint, so adopt it instead of starting the engine twice.
                if (endpoint.get() != null) { sendBroadcast(Intent("ai.reev.RUNTIME_READY").setPackage(packageName)); return@execute }
                // Attach BEFORE start: the engine can issue browser requests the moment it
                // boots (restored automations resume at engine start), long before
                // RUNTIME_READY; attaching after start() returned raced those requests
                // into "no WebView host attached" (device finding, 29d3c22).
                ReevNative.browserAttach(ReevBrowserHost(applicationContext, reply = { ReevNative.browserReply(it) }).also { browser = it })
                perf("browser_attach")
                // Built-in skills: APK assets -> <filesDir>/.zcode/assets/builtin_skills (where the registry reads).
                // Idempotent (skips when index.json is unchanged). A failure must not stop the hub: the skills
                // page would be empty, but chat and the rest still work, so log and carry on.
                try {
                    val n = ReevBuiltinSkills.seed(File(applicationInfo.sourceDir), filesDir)
                    android.util.Log.i("ReevRuntime", "builtin-skills seed: " + (n?.toString() ?: "no bundle in APK"))
                } catch (t: Throwable) { android.util.Log.w("ReevRuntime", "builtin-skills seed failed: " + t.message) }
                perf("skills_seed")
                // Bundled plugin trees: APK assets -> <filesDir>/.zcode/assets/builtin_plugins, where the
                // Rust seeder (plugins_seed) copies them into the plugin cache. Idempotent (skips when the
                // archive manifest is unchanged). Same rule as skills: a failure must not stop the hub.
                try {
                    val pn = ReevBuiltinPlugins.seed(File(applicationInfo.sourceDir), filesDir)
                    android.util.Log.i("ReevRuntime", "builtin-plugins seed: " + (pn?.toString() ?: "no bundle in APK"))
                } catch (t: Throwable) { android.util.Log.w("ReevRuntime", "builtin-plugins seed failed: " + t.message) }
                perf("plugins_seed")
                // Debian rootfs: APK asset -> <filesDir>/debian-rootfs.tar.xz, where the Rust boot path
                // reads and extracts it. Before start(), so first boot never races the copy. ~90 MB, copied
                // once (digest-checked); a missing asset or bad digest only loses Debian, so log and carry on.
                // hadArchive says whether this launch paid the ~90 MB copy or found the archive
                // already in place: that difference is the whole gap between a first launch and
                // every later one, so the number is recorded with the step.
                val hadArchive = File(filesDir, ReevDebianRootfs.FILE_NAME).isFile
                try {
                    val rfs = ReevDebianRootfs.install(File(applicationInfo.sourceDir), filesDir)
                    android.util.Log.i("ReevRuntime", "debian-rootfs: " + (rfs?.absolutePath ?: "no archive in APK, or digest mismatch"))
                } catch (t: Throwable) { android.util.Log.w("ReevRuntime", "debian-rootfs install failed: " + t.message) }
                perf("rootfs", ",\"present_before\":$hadArchive")
                // UTC offset file for the Rust scheduler (no tz db on device): written before the
                // hub starts and rewritten on zone/clock/date changes. Never throws.
                ReevTzOffset.write(filesDir)
                tzReceiver = ReevTzOffset.register(this@ReevRuntimeService, filesDir)
                val ca = ReevCaBundle.build(File("/system/etc/security/cacerts"), File(filesDir, "reev-ca-bundle.pem"))
                // Cipher secret: wrapped by a non-exportable Keystore key on disk, unwrapped here and handed to
                // Rust in the start config (ReevHubSecret.kt). A Keystore failure must not stop the hub: log it
                // and let Rust fall back to the plaintext secret file, which is the pre-patch behaviour.
                val hubSecret = try {
                    ReevHubSecret.getOrCreate(File(filesDir, ".zcode"))
                } catch (t: Throwable) {
                    android.util.Log.e("ReevRuntime", "hub-secret: Keystore unusable (" + t.javaClass.simpleName + ": " + t.message + "); falling back to the plaintext secret file", t)
                    null
                }
                if (hubSecret?.keyLoss != null) {
                    // Credentials stored under the lost secret cannot be decrypted; the provider pages will ask
                    // for sign-in again. The user-facing message for that is a separate, later unit.
                    android.util.Log.w("ReevRuntime", "hub-secret: previous secret unrecoverable (" + hubSecret.keyLoss + "); issued a new one")
                }
                perf("config_ready")
                val cfg = JSONObject().put("filesDir", filesDir.absolutePath).put("cacheDir", cacheDir.absolutePath)
                    .put("nativeDir", applicationInfo.nativeLibraryDir).put("workspace", File(filesDir, "workspace").absolutePath)
                    .put("caBundle", ca?.absolutePath ?: JSONObject.NULL)
                    .put("powerMode", ReevPowerSettings.mode(filesDir))
                    .apply { if (hubSecret != null) put("hubSecret", hubSecret.value) }
                // A missing/unlinked libreev_android.so or a JNI/engine crash must not be swallowed by the executor:
                // record WHY (Dart's startState reads it) and stop. Text only, never a token.
                val res = try { JSONObject(ReevNative.start(cfg.toString())) } catch (t: Throwable) { fail("${t.javaClass.simpleName}: ${t.message}"); stopSelf(); return@execute }
                perf("native_start", ",\"ok\":" + res.optBoolean("ok"))
                if (res.optBoolean("ok")) {
                    // Token stays in memory + the same process. Never log it, never put it in an Intent extra or notification.
                    endpoint.set(Endpoint(res.getInt("port"), res.getString("token")))
                    // approval needed / run finished -> generic lock-screen notification (only ids, kinds and
                    // phases leave Rust: no titles, command text or option labels)
                    // runCatching: no UnsatisfiedLinkError crash if the native lib/symbol is absent
                    runCatching { ReevNative.setNotifier(object : ReevNotifyListener {
                        override fun onNotification(json: String) {
                            val n = try { JSONObject(json) } catch (_: Exception) { return }
                            val id = notifId(n)
                            when (n.optString("kind")) {
                                "approvalNeeded" -> {
                                    val title = ReevNotifStrings.get(applicationContext, ReevNotifStrings.APPROVAL_TITLE)
                                    val body = ReevNotifStrings.get(applicationContext, ReevNotifStrings.APPROVAL_BODY)
                                    // The hub sends the request's own option ids and kinds, never the labels: an
                                    // answer is only accepted with one of those ids. Allow and Deny are offered
                                    // only when the request actually has one of each; anything else (a userInput
                                    // row, an odd option set) keeps today's open-the-app notification.
                                    val reqId = n.optString("interactionId")
                                    val opts = n.optJSONArray("options")
                                    var allow: String? = null
                                    var deny: String? = null
                                    if (opts != null) for (k in 0 until opts.length()) {
                                        val o = opts.optJSONObject(k) ?: continue
                                        val oid = o.optString("optionId")
                                        if (oid.isEmpty()) continue
                                        when (o.optString("kind")) {
                                            "allowOnce", "allowAlways" -> if (allow == null) allow = oid
                                            "deny" -> if (deny == null) deny = oid
                                        }
                                    }
                                    val a = allow
                                    val d = deny
                                    if (reqId.isNotEmpty() && a != null && d != null) {
                                        ReevNotifier.approval(applicationContext, id, title, body, reqId, listOf(
                                            ReevNotifStrings.get(applicationContext, ReevNotifStrings.ALLOW) to a,
                                            ReevNotifStrings.get(applicationContext, ReevNotifStrings.DENY) to d))
                                    } else {
                                        ReevNotifier.approval(applicationContext, id, title, body)
                                    }
                                }
                                // The request left pendingInteractions - answered in the app, answered by a tap, or
                                // timed out - so its notification must not outlive it. cancel() is a no-op when the
                                // shade already lost it, which is the race with the tap path, and it never throws.
                                "approvalResolved" -> {
                                    val reqId = n.optString("interactionId")
                                    if (reqId.isNotEmpty()) ReevNotifier.cancel(applicationContext, reqId.hashCode())
                                }
                                "runCompleted" -> ReevNotifier.done(applicationContext, id, ReevNotifStrings.get(applicationContext, ReevNotifStrings.DONE_TITLE), ReevNotifStrings.get(applicationContext, ReevNotifStrings.DONE_BODY))
                            }
                        }
                    }) }
                    perf("runtime_ready")
                    sendBroadcast(Intent("ai.reev.RUNTIME_READY").setPackage(packageName)) // no payload
                } else { fail(res.optString("error", "hub start failed")); stopSelf() }
            } catch (t: Throwable) {
                android.util.Log.e("ReevRuntime", "hub boot body failed", t)
                fail("${t.javaClass.simpleName}: ${t.message}")
                stopSelf()
            }
        }
        return START_NOT_STICKY  // restart only on user action; sticky restarts from background are blocked on API 31+ anyway
    }

    // Android 15+: only dataSync/mediaProcessing time out, specialUse does not. Keep onTimeout for safety.
    override fun onTimeout(startId: Int, fgsType: Int) { stopSelf() }
    override fun onBind(i: Intent?): IBinder = binder
    // Lifecycle decision: the service OUTLIVES the activity on purpose (agents keep running with the app swiped away;
    // the notification has Stop and the idle-stop setting ends it). A relaunch ADOPTS the live hub (guard above).
    /**
     * One tap on a notification action. Answers through [ReevNative.answerInteraction], the same door the
     * WebSocket uses, with the request's own optionId - the hub refuses any other.
     *
     * Allow from a locked screen is a decision nobody made, so a locked device opens the app instead of
     * answering and leaves the notification where it is.
     *
     * A refusal is shown, never swallowed: if that interaction is no longer pending (the process restarted,
     * or it was answered elsewhere) the notification is replaced by a "no longer valid" note with no
     * actions. A button that appears to work and does not is worse than no button, and a notification
     * outliving its process is exactly the case this path exists for.
     */
    /** The notification id for an event, derived in one place: the post and the cancel must agree, and two
     *  derivations would cancel the wrong notification - invisible until the moment it matters. */
    private fun notifId(n: JSONObject) = (n.optString("interactionId").ifEmpty { n.optString("sessionId") }).hashCode()

    private fun answerFromNotification(i: Intent): Int {
        val req = i.getStringExtra(EXTRA_REQUEST_ID)
        val opt = i.getStringExtra(EXTRA_OPTION_ID)
        val notifId = i.getIntExtra(EXTRA_NOTIF_ID, req?.hashCode() ?: 0)
        if (req.isNullOrEmpty() || opt.isNullOrEmpty()) { ReevNotifier.stale(this, notifId); return START_NOT_STICKY }
        if (getSystemService(KeyguardManager::class.java)?.isDeviceLocked == true) {
            runCatching {
                packageManager.getLaunchIntentForPackage(packageName)?.let {
                    startActivity(it.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK))
                }
            }
            return START_NOT_STICKY  // the notification stays, to be answered once the device is unlocked
        }
        val reply = try { JSONObject(ReevNative.answerInteraction(req, opt)) } catch (t: Throwable) {
            android.util.Log.i("REEV", "REEV_NOTIF answer threw " + t.javaClass.simpleName) // logcat marker
            ReevNotifier.stale(this, notifId)
            return START_NOT_STICKY
        }
        if (reply.optBoolean("ok")) {
            ReevNotifier.cancel(this, notifId)
        } else {
            // fault.session.interactionNotPending: nothing to answer. Anything else: the hub could not take
            // it. Both end the same way for the user - the notification stops pretending it can be answered.
            android.util.Log.i("REEV", "REEV_NOTIF answer refused code=" + reply.optString("code")) // logcat marker
            ReevNotifier.stale(this, notifId)
        }
        return START_NOT_STICKY
    }

    override fun onDestroy() { ReevRunLock.release(); endpoint.set(null); runCatching { tzReceiver?.let { unregisterReceiver(it) } }; tzReceiver = null; runCatching { ReevNative.browserAttach(null) }; runCatching { ReevNative.setNotifier(null) }; runCatching { ReevNative.stop() }; io.shutdownNow(); super.onDestroy() }
}

/** Called by the hub's event hook (JNI callback or a localhost subscriber) when an approval or completion occurs while backgrounded. */
object ReevNotifier {
    fun approval(c: Context, id: Int, text: String) = post(c, ReevRuntimeService.CH_APPROVAL, id, ReevNotifStrings.get(c, ReevNotifStrings.APPROVAL_TITLE), text)
    fun done(c: Context, id: Int, text: String) = post(c, ReevRuntimeService.CH_DONE, id, ReevNotifStrings.get(c, ReevNotifStrings.DONE_TITLE), text)
    // Localized title/text come from the app (catalog keys); never pass command text, URLs or secrets.
    fun approval(c: Context, id: Int, title: String, text: String) = post(c, ReevRuntimeService.CH_APPROVAL, id, title, text)
    fun done(c: Context, id: Int, title: String, text: String) = post(c, ReevRuntimeService.CH_DONE, id, title, text)

    /** An approval with Allow and Deny buttons. `options` is (label, optionId): the label is ours, the id is the
     *  request's own and the only thing the hub will accept as an answer. */
    fun approval(c: Context, id: Int, title: String, text: String, requestId: String, options: List<Pair<String, String>>) =
        post(c, ReevRuntimeService.CH_APPROVAL, id, title, text, requestId, options)

    fun cancel(c: Context, id: Int) {
        c.getSystemService(NotificationManager::class.java).cancel(id)
    }

    /** The interaction this notification was about is gone: say so and drop the buttons, rather than leave a
     *  control that answers nothing. Replaces the notification in place, so the shade does not grow. */
    fun stale(c: Context, id: Int) {
        val open = PendingIntent.getActivity(c, id, c.packageManager.getLaunchIntentForPackage(c.packageName), PendingIntent.FLAG_IMMUTABLE)
        c.getSystemService(NotificationManager::class.java).notify(id, Notification.Builder(c, ReevRuntimeService.CH_APPROVAL)
            .setSmallIcon(android.R.drawable.stat_notify_sync)
            .setContentTitle(ReevNotifStrings.get(c, ReevNotifStrings.STALE_TITLE))
            .setContentText(ReevNotifStrings.get(c, ReevNotifStrings.STALE_BODY))
            .setContentIntent(open).setAutoCancel(true).setVisibility(Notification.VISIBILITY_PRIVATE).build())
    }

    private fun post(c: Context, ch: String, id: Int, title: String, text: String,
                     requestId: String? = null, options: List<Pair<String, String>> = emptyList()) {
        val open = PendingIntent.getActivity(c, id, c.packageManager.getLaunchIntentForPackage(c.packageName), PendingIntent.FLAG_IMMUTABLE)
        // Keep text generic ("Approval needed in project X"); never put command text, URLs or secrets on the lock screen.
        val b = Notification.Builder(c, ch)
            .setSmallIcon(android.R.drawable.stat_notify_sync).setContentTitle(title).setContentText(text)
            .setContentIntent(open).setAutoCancel(true).setVisibility(Notification.VISIBILITY_PRIVATE)
        if (requestId != null) for ((label, optionId) in options) {
            val answer = Intent(c, ReevRuntimeService::class.java).setAction(ReevRuntimeService.ACTION_ANSWER)
                .putExtra(ReevRuntimeService.EXTRA_REQUEST_ID, requestId)
                .putExtra(ReevRuntimeService.EXTRA_OPTION_ID, optionId)
                .putExtra(ReevRuntimeService.EXTRA_NOTIF_ID, id)
            // One PendingIntent per (request, option): two buttons sharing one would answer whichever was built last.
            val pi = PendingIntent.getService(c, (requestId + "/" + optionId).hashCode(), answer, PendingIntent.FLAG_IMMUTABLE)
            b.addAction(Notification.Action.Builder(null, label, pi).build())
        }
        c.getSystemService(NotificationManager::class.java).notify(id, b.build())
    }
}

/** PARTIAL_WAKE_LOCK held only while a run is active. Nothing else in the app acquires one. Every exit path releases it:
 *  Dart reports false, the 20 min acquire timeout (Dart must keep re-sending true), the service's onDestroy, and a watchdog
 *  that drops it when the hub endpoint is gone or the engine reports crashed (a crashed run never reports false). */
object ReevRunLock {
    private const val CAP_MS = 20L * 60 * 1000
    private const val WATCH_MS = 60_000L
    private var lock: android.os.PowerManager.WakeLock? = null
    private val main = android.os.Handler(android.os.Looper.getMainLooper())
    private val watchdog = object : Runnable {
        override fun run() {
            val e = ReevRuntimeService.endpoint.get()
            val crashed = try { JSONObject(ReevNative.state()).optString("state") == "crashed" } catch (_: Throwable) { true }
            if (e == null || crashed) release() else main.postDelayed(this, WATCH_MS)
        }
    }
    @Synchronized fun set(c: Context, active: Boolean) { if (active) acquire(c) else release() }
    @Synchronized private fun acquire(c: Context) {
        val l = lock ?: (c.applicationContext.getSystemService(Context.POWER_SERVICE) as android.os.PowerManager)
            .newWakeLock(android.os.PowerManager.PARTIAL_WAKE_LOCK, "reev:run").also { it.setReferenceCounted(false); lock = it }
        try { l.acquire(CAP_MS) } catch (_: Throwable) {}   // re-acquire with a timeout refreshes it (non-reference-counted)
        main.removeCallbacks(watchdog); main.postDelayed(watchdog, WATCH_MS)
    }
    @Synchronized fun release() {
        main.removeCallbacks(watchdog)
        try { lock?.takeIf { it.isHeld }?.release() } catch (_: Throwable) {}
    }
}

/** Localized notification text. Dart pushes its catalog strings (reev/runtime setNotificationStrings) and they are kept in
 *  SharedPreferences, so the service can post "approval needed" / "run finished" while the Flutter engine is detached.
 *  Fallback when Dart never sent them: Android string resources (res/values/strings.xml), never a literal in Kotlin. */
object ReevNotifStrings {
    const val RUNNING_TITLE = "runningTitle"; const val STOP = "stopLabel"
    const val APPROVAL_TITLE = "approvalTitle"; const val APPROVAL_BODY = "approvalBody"
    const val DONE_TITLE = "doneTitle"; const val DONE_BODY = "doneBody"
    const val ALLOW = "allowLabel"; const val DENY = "denyLabel"
    const val STALE_TITLE = "staleTitle"; const val STALE_BODY = "staleBody"
    const val CH_RUN = "channelRun"; const val CH_APPROVAL = "channelApproval"; const val CH_DONE = "channelDone"
    private val ALL = listOf(RUNNING_TITLE, STOP, APPROVAL_TITLE, APPROVAL_BODY, DONE_TITLE, DONE_BODY,
        ALLOW, DENY, STALE_TITLE, STALE_BODY, CH_RUN, CH_APPROVAL, CH_DONE)
    private fun prefs(c: Context) = c.applicationContext.getSharedPreferences("reev_notif_strings", Context.MODE_PRIVATE)
    private fun fallback(c: Context, key: String): String = c.getString(when (key) {
        RUNNING_TITLE -> R.string.reev_notif_running_title; STOP -> R.string.reev_notif_stop
        APPROVAL_TITLE -> R.string.reev_notif_approval_title; APPROVAL_BODY -> R.string.reev_notif_approval_body
        DONE_TITLE -> R.string.reev_notif_done_title; DONE_BODY -> R.string.reev_notif_done_body
        ALLOW -> R.string.reev_notif_allow; DENY -> R.string.reev_notif_deny
        STALE_TITLE -> R.string.reev_notif_stale_title; STALE_BODY -> R.string.reev_notif_stale_body
        CH_RUN -> R.string.reev_notif_channel_run; CH_APPROVAL -> R.string.reev_notif_channel_approval
        else -> R.string.reev_notif_channel_done })
    fun get(c: Context, key: String): String = prefs(c).getString(key, null)?.takeIf { it.isNotBlank() } ?: fallback(c, key)
    /** Stores any known keys present in [m] (text only, capped), then renames the channels to match. */
    fun set(c: Context, m: Map<String, Any?>) {
        val e = prefs(c).edit()
        for (k in ALL) (m[k] as? String)?.takeIf { it.isNotBlank() }?.let { e.putString(k, it.take(120)) }
        e.apply()
        ensureChannels(c)
    }
    /** Create (or rename: creating an existing channel updates its name) the three channels. Importance of an existing channel is kept by the OS. */
    fun ensureChannels(c: Context) {
        val nm = c.getSystemService(NotificationManager::class.java)
        nm.createNotificationChannel(NotificationChannel(ReevRuntimeService.CH_RUN, get(c, CH_RUN), NotificationManager.IMPORTANCE_LOW))
        nm.createNotificationChannel(NotificationChannel(ReevRuntimeService.CH_APPROVAL, get(c, CH_APPROVAL), NotificationManager.IMPORTANCE_HIGH))
        nm.createNotificationChannel(NotificationChannel(ReevRuntimeService.CH_DONE, get(c, CH_DONE), NotificationManager.IMPORTANCE_DEFAULT))
    }
}

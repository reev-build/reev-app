// Android WebView backend for the agent browser tool.
// Contract: browser-host-bridge-spec (REEV_BROWSER_REQ/RES lines). Engine side: reev-agent-tools::browser executor;
// device transport: reev-android::browser_bridge::CallbackBridge (set_request_sink -> handle(), deliver_response <- reply).
//
// Security (R6), all enforced in `hardened()`:
//  * the hub token / RPC URL never enter this WebView: no addJavascriptInterface, no JavascriptChannel, the page is
//    loaded without credentials and the WebView is never pointed at the hub's /ws or /api;
//  * file/content access off, no universal file access, mixed content blocked, third-party cookies off,
//    popups/downloads blocked, per-workspace isolated storage (separate data-directory suffix, wiped on close),
//    navigation allow-list (http/https only, no loopback/private hosts, no file:/content:/intent: schemes);
//  * the only page-script this host runs is its own fixed snippets (snapshot/waitFor/click-at/scroll/ref-actions);
//    `evaluate` and playwright.evaluate/locator are capability_unsupported per the advertised descriptor;
//  * snapshot() keeps its ref -> element map in `window.__reevRefs` (no DOM attributes are written), and every
//    ref action resolves through that map; a ref from an older snapshot is reported as ref_not_found.
package ai.reev.runtime

import android.Manifest
import android.annotation.SuppressLint
import android.content.Context
import android.content.pm.PackageManager
import android.graphics.Bitmap
import android.net.Uri
import android.os.Handler
import android.os.Looper
import android.util.Log
import android.webkit.*
import ai.reev.runtime.cdp.AbstractUnixTransport
import ai.reev.runtime.cdp.CdpSession
import ai.reev.runtime.cdp.CdpWebSocket
import ai.reev.runtime.cdp.WebViewDevtools
import org.json.JSONArray
import org.json.JSONObject
import java.io.ByteArrayOutputStream
import java.util.concurrent.CountDownLatch
import java.util.concurrent.TimeUnit
import java.util.concurrent.atomic.AtomicBoolean

class ReevBrowserHost(
    private val ctx: Context,
    private val reply: (String) -> Unit,
    /** Hosts that may resolve to a private address. Empty by default; a preview listener adds
     *  exactly one entry here rather than the host hard-coding a port. */
    private val privateAddressAllowlist: Set<String> = emptySet(),
) {
    private val ui = Handler(Looper.getMainLooper())
    /** True once the process-wide WebView debug toggle has been applied; see enableWebContentsDebugging. */
    private val debuggingEnabled = AtomicBoolean(false)
    private class Tab(val web: WebView, val key: String) { val console = ArrayDeque<String>() }
    private val tabs = HashMap<String, Tab>() // workspaceKey -> single-tab backend
    /** Resolved-address refusal (DNS rebinding). Hosts on its allowlist skip the lookup; empty
     *  until a preview listener exists, so today every private resolution is refused. */
    private val resolver = PrivateAddressPolicy.Resolver()
    private var viewport = 1280 to 720
    // Bridge extensions (network/blocking/console/cookies/storage/emulation/throttle). The descriptor in
    // reev-agent-tools advertises exactly these ids; every command is implemented in ReevBrowserExt.
    private val ext = ReevBrowserExt(
        onUi = { f -> onUi(f) },
        webOf = { k -> tab(k).web },
        evalJson = { k, js -> evalJson(k, js) },
        viewportSet = { k, w, h -> viewport = w to h; onUi { layout(tab(k).web) } },
        checkUrl = { u -> checkUrl(u) },
    )
    /** The workspace the engine last drove. The pane shows that WebView instead of assuming one. */
    @Volatile private var lastKey: String? = null
    /** CDP sessions, one per workspace key: the capture path that survives the WebView being visible. */
    private val cdpSessions = HashMap<String, CdpSession>()
    /** The activity the pane's surface is hosted in. Null until Flutter attaches one. */
    @Volatile private var activity: android.app.Activity? = null

    /** Where the browser's per-origin permission answers live: files/browser_permissions.tsv, beside
     *  the app's other private state. This is the one place the path is decided - the store's
     *  loadFrom/saveTo take a File and name nothing themselves. */
    private val permissionFile = java.io.File(ctx.applicationContext.filesDir, PERMISSION_STORE_FILE)

    /** The user's answers, and the prompt bookkeeping on top of them. One host per process, so one
     *  copy: a second would answer from a file the first has already moved past. */
    private val permissionStore: BrowserPermissionStore = loadPermissionStore(permissionFile)
    private val permissionPrompter = BrowserPermissionPrompter(permissionStore)

    /** One origin's page requests waiting on one open prompt. A page can ask twice while the dialog
     *  is up; the prompter keeps a single prompt, so both callbacks are answered together. */
    private class GeoWait(val origin: String, val callbacks: MutableList<GeolocationPermissions.Callback>)
    private val geoPending = HashMap<String, GeoWait>()

    /** The dialog showing for each open prompt, so an answer or a navigation takes it down instead of
     *  leaving a question on screen about a page that has already gone. */
    private val geoDialogs = HashMap<String, android.app.AlertDialog>()

    /** Whether the manifest declares the location permission. Read once from the package, because a
     *  WebView setting must follow the manifest rather than a second copy of the answer. */
    @Volatile private var declaredLocation: Boolean? = null

    init {
        // The pane attaches this WebView now, and an attached, hardware-accelerated WebView draws
        // through the renderer's surface, so `draw(Canvas)` captures nothing. The capture that
        // survives that is Page.captureScreenshot over the WebView's own DevTools socket, which
        // only exists when debugging is enabled. It has to be on before the first WebView exists:
        // tabs are lazy (see tab()), so the pane's first surface() is that deadline.
        //
        // Not called on this thread. WebView.setWebContentsDebuggingEnabled is a UI-thread call -
        // the framework throws "Toggling of Web Contents Debugging must be done on the UI thread"
        // anywhere else - and this constructor runs off-main by design: ReevRuntimeService builds
        // it inside io.execute {}, and the JNI attach path reaches it on the engine thread. The
        // engine start path is not moved for a WebView-wide setting: the toggle is posted to the
        // main looper here, and hardened() applies it inline on the UI thread before it builds a
        // WebView, so the ordering above holds whichever path gets there first.
        ui.post { enableWebContentsDebugging() }
        // Published by ReevPlugin when the activity attached, which is before this host exists: the
        // runtime service starts from Dart, after the engine and its plugins. Without this a host
        // created at runtime would have no window for its dialogs until the next configuration change.
        activity = paneActivity
        current = this
    }

    /** Applies the process-wide WebView debug toggle, once, on the main looper. Called from the
     *  init post and from hardened()'s UI-thread block; whichever runs first applies it and the
     *  other is a no-op, so the DevTools socket the capture path needs exists for every WebView. */
    private fun enableWebContentsDebugging() {
        if (!debuggingEnabled.compareAndSet(false, true)) return
        WebView.setWebContentsDebuggingEnabled(true)
    }

    /** Called from JNI (engine thread). Wiring: `ReevNative.browserAttach(ReevBrowserHost(ctx, reply = { ReevNative.browserReply(it) }))`.
     *  `reply` is passed by name on purpose: a trailing lambda binds to the LAST parameter, and `privateAddressAllowlist`
     *  follows it, so the old trailing-lambda form handed the lambda to the allowlist and left `reply` unfilled. */
    fun handleLine(line: String) = handle(line)

    /** One `REEV_BROWSER_REQ {...}` line from the engine. Always answers, even on failure (spec s.1). */
    fun handle(line: String) {
        val t0 = System.nanoTime()
        // Tolerant prefix strip: "REEV_BROWSER_REQ{...}" and extra spaces still parse.
        val raw = line.trim().removePrefix("REEV_BROWSER_REQ").trim()
        val req = try { JSONObject(raw) } catch (e: Exception) {
            // Spec s.1: always answer. A silent drop here hangs the engine until its own timeout.
            Log.w(TAG, "browser request line is not JSON: ${e.message}")
            reply("REEV_BROWSER_RES " + JSONObject().put("id", JSONObject.NULL)
                .put("result", err("bad_request", "request line is not JSON")) + "\n")
            return
        }
        // Echo the id EXACTLY as sent. optString("") on a numeric id makes the reply
        // unmatchable engine-side and every browser command times out.
        val id: Any = req.opt("id") ?: JSONObject.NULL
        Thread {
            val res = try { run(req.getJSONObject("command"), req.optJSONObject("context") ?: JSONObject()) }
            catch (e: RefNotFound) { err("ref_not_found", e.message ?: "ref not found") }
            catch (e: Unsupported) { err("capability_unsupported", e.message ?: "unsupported") }
            catch (e: Blocked) { err("navigation_blocked", e.message ?: "blocked") }
            catch (e: java.util.concurrent.TimeoutException) { err("timeout", e.message ?: "timeout") }
            catch (e: Exception) { err("execution_error", e.message ?: e.toString()) }
            res.put("elapsedMs", (System.nanoTime() - t0) / 1e6)
            try { reply("REEV_BROWSER_RES " + JSONObject().put("id", id).put("result", res) + "\n") }
            catch (e: Exception) { Log.e(TAG, "browserReply failed", e) }
        }.start()
    }

    class Unsupported(m: String) : Exception(m)
    class Blocked(m: String) : Exception(m)
    /** Message wording is the reference's (browserCommandResult.refNotFound), letter for letter. */
    class RefNotFound(ref: String) : Exception("ref $ref not found (take a fresh snapshot() first)")

    private fun ok() = JSONObject().put("ok", true)
    private fun err(code: String, msg: String) =
        JSONObject().put("ok", false).put("error", JSONObject().put("code", code).put("message", msg))

    private fun run(cmd: JSONObject, c: JSONObject): JSONObject {
        val key = c.optString("workspaceKey")
        return when (val m = cmd.getString("method")) {
            "list", "capabilities" -> ok()
            "newTab" -> ok().put("tab", summary(tab(key)))
            "activateTab" -> ok()
            "navigate" -> { val u = checkUrl(cmd.getString("url")); onUi { tab(key).web.loadUrl(u) }; waitLoad(key); ok().put("state", state(tab(key))) }
            "back" -> { onUi { tab(key).web.goBack() }; ok().put("state", state(tab(key))) }
            "forward" -> { onUi { tab(key).web.goForward() }; ok().put("state", state(tab(key))) }
            "reload" -> { onUi { tab(key).web.reload() }; waitLoad(key); ok().put("state", state(tab(key))) }
            "getState" -> ok().put("state", state(tab(key)))
            "close" -> { closeTab(key); ok() }
            "closeSession" -> { closeTab(key); ok() }
            "browserViewportSet" -> {
                val w = cmd.getInt("width"); val h = cmd.getInt("height")
                require(w in 320..3840 && h in 320..2160) { "viewport out of range" }
                viewport = w to h; onUi { layout(tab(key).web) }; ok().put("state", state(tab(key)))
            }
            "snapshot" -> ok().put("snapshot", evalJson(key, SNAPSHOT_JS.replace("__MAX__", cmd.optInt("maxElements", 200).toString())))
            "screenshot" -> ok().put("image", screenshot(key))
            "click" -> click(key, cmd)
            "type" -> type(key, cmd)
            "fill" -> fill(key, cmd)
            "hover" -> hover(key, cmd)
            "select" -> select(key, cmd)
            "check" -> check(key, cmd)
            "press" -> { val k = cmd.getString("key")
                require(k in setOf("Enter", "Backspace", "Escape", "Tab") || k.startsWith("Arrow")) { "key not supported: $k" }
                val kk = JSONObject.quote(k)
                onUi { tab(key).web.evaluateJavascript("document.activeElement&&document.activeElement.dispatchEvent(new KeyboardEvent('keydown',{key:$kk,bubbles:true}))", null) }; ok() }
            "scroll" -> { onUi { tab(key).web.evaluateJavascript("window.scrollBy(${cmd.optDouble("scrollX", 0.0)},${cmd.optDouble("scrollY", 0.0)})", null) }; ok() }
            "waitFor" -> waitFor(key, cmd)
            "playwright" -> {
                val name = cmd.getJSONObject("action").getString("name")
                if (name != "waitForLoadState" && name != "waitForTimeout") throw Unsupported("playwright.$name")
                if (name == "waitForLoadState") waitLoad(key) else Thread.sleep(cmd.getJSONObject("action").optLong("timeoutMs", 0).coerceIn(0, 30_000))
                ok()
            }
            "playwrightWaitForTimeout" -> { Thread.sleep(cmd.getLong("timeoutMs").coerceIn(0, 30_000)); ok() }
            else -> {
                // delta 28 extension commands; null = not an extension command
                val body = ext.handle(key, m, cmd) ?: throw Unsupported(m)
                ok().also { o -> for (k in body.keys()) o.put(k, body.get(k)) }
            }
        }
    }

    // ---- hardened WebView -------------------------------------------------------------------------------
    @SuppressLint("SetJavaScriptEnabled")
    private fun hardened(key: String): WebView {
        var w: WebView? = null
        onUi {
            // Process-wide, UI-thread only, and needed before this WebView exists: the DevTools
            // socket the capture path uses is created with the WebView, not on demand.
            enableWebContentsDebugging()
            // per-workspace isolated storage; the suffix can only be set once per process, so it is chosen at first use
            val web = WebView(ctx)
            web.settings.apply {
                javaScriptEnabled = true            // previews/pages need JS; no bridge object is ever added
                allowFileAccess = false; allowContentAccess = false
                allowFileAccessFromFileURLs = false; allowUniversalAccessFromFileURLs = false
                mixedContentMode = WebSettings.MIXED_CONTENT_NEVER_ALLOW
                javaScriptCanOpenWindowsAutomatically = false
                setSupportMultipleWindows(false)
                // Geolocation follows the manifest: on only when this build declares the location
                // permission. A WebView that prompts and then cannot deliver is worse than one that
                // refuses, because the page's failure reads as a bug in the site - see
                // BrowserPermissionStore, which keeps the platform's own limits in front of the
                // user's answer for the same reason.
                setGeolocationEnabled(geolocationDeclared())
                safeBrowsingEnabled = true
                domStorageEnabled = true
                // Autoplay is allowed on purpose. Android's default is `true` (a page may not start
                // media without a user gesture), and every page the agent drives has no user
                // gesture to give it: a click is a trusted tap only when A1 lands, and even then
                // the agent opens a video page and expects it to play. With the default on, the
                // video the user asked to hear stays paused with no error, which reads as a broken
                // browser rather than a policy. Turning it off is also what Chrome on Android does
                // for a site the user has interacted with, so it is not a new tell.
                //
                // Guarded by `media_autoplay_is_allowed_in_the_hardened_settings` in
                // reev-agent-tools/src/browser/tests.rs: the setting must stay in this block, so
                // an edit that drops it fails the gate instead of silently muting video again.
                mediaPlaybackRequiresUserGesture = false
            }
            // stealth: named override "ua" (registry: reev-agent-tools::browser::stealth; native
            // half: StealthOverrides). The system WebView UA announces itself with `; wv` and
            // `Version/4.0`. Applied here, before the first load, so the very first request
            // already carries Chrome's own string. null = the value was not a WebView UA, leave it.
            if (StealthOverrides.UA in StealthOverrides.enabled(null)) {
                StealthOverrides.chromeUserAgent(web.settings.userAgentString)
                    ?.let { web.settings.userAgentString = it }
            }
            CookieManager.getInstance().setAcceptThirdPartyCookies(web, false)
            web.setDownloadListener { _, _, _, _, _ -> /* downloads blocked */ }
            web.webViewClient = object : WebViewClient() {
                override fun shouldOverrideUrlLoading(v: WebView, r: WebResourceRequest): Boolean =
                    try { checkUrl(r.url.toString()); false } catch (e: Blocked) { true }
                override fun shouldInterceptRequest(v: WebView, r: WebResourceRequest): WebResourceResponse? =
                    try {
                        checkUrl(r.url.toString())
                        // DNS rebinding: a public hostname that resolves to 127.0.0.1 passes the
                        // string check above. Resolve and refuse here, on Chromium's background
                        // thread - never on the UI thread. See PrivateAddressPolicy.
                        val rp = r.url.port
                        val rport = if (rp > 0) rp else if (r.url.scheme == "https") 443 else 80
                        resolver.refuseReason(r.url.host ?: "", rport, privateAddressAllowlist)
                            ?.let { throw Blocked("$it: ${r.url.host}") }
                        ext.intercept(key, r)
                    } catch (e: Blocked) { WebResourceResponse("text/plain", "utf-8", 403, "Blocked", emptyMap(), "".byteInputStream()) }
                override fun onPageStarted(v: WebView, url: String?, favicon: Bitmap?) { ext.onPageStarted(key, v) }
                // The WebView's HTTP cache has no ceiling of its own on Android,
                // so it is measured here, after each load, and cleared when it
                // passes one.
                override fun onPageFinished(v: WebView, url: String?) { enforceCacheCeiling(key, v) }
                override fun onReceivedHttpError(v: WebView, r: WebResourceRequest, e: WebResourceResponse) { ext.onHttpError(key, r, e.statusCode, e.responseHeaders) }
                override fun onReceivedError(v: WebView, r: WebResourceRequest, e: WebResourceError) { ext.onNetError(key, r, e.errorCode, e.description?.toString() ?: "") }
            }
            web.webChromeClient = object : WebChromeClient() {
                override fun onConsoleMessage(m: ConsoleMessage): Boolean {
                    ext.onConsole(key, m)
                    return true
                }
                override fun onCreateWindow(v: WebView, d: Boolean, u: Boolean, r: android.os.Message): Boolean = false
                // JS dialogs need a window, which is why they never worked while the view was
                // offscreen. Wired to the activity the pane is hosted in.
                override fun onJsAlert(v: WebView, u: String?, m: String?, r: JsResult): Boolean = jsDialog(m, null, { r.confirm() }, { r.cancel() })
                override fun onJsConfirm(v: WebView, u: String?, m: String?, r: JsResult): Boolean = jsDialog(m, null, { r.confirm() }, { r.cancel() })
                override fun onJsPrompt(v: WebView, u: String?, m: String?, d: String?, r: JsPromptResult): Boolean = jsDialog(m, d ?: "", { text -> r.confirm(text ?: "") }, { r.cancel() })
                // Geolocation: the store answers, the user is asked only when it has no answer.
                // Camera and microphone stay unwired - onPermissionRequest is still not implemented,
                // so WebView's own default refuses them before a user is asked anything.
                override fun onGeolocationPermissionsShowPrompt(origin: String?, callback: GeolocationPermissions.Callback) =
                    geolocationRequest(origin, callback)
                override fun onGeolocationPermissionsHidePrompt() {
                    for (id in geoPending.keys.toList()) answerGeolocation(id, allow = false, remember = false)
                }
            }
            layout(web)
            w = web
        }
        return w!!
    }

    /**
     * http/https only; loopback, link-local and private-range hosts are refused (the hub lives on
     * loopback), with one exception: a host:port on the allowlist passes here, because that is how
     * the per-session preview listener is reachable. The entry is port-scoped, so the exception is
     * exactly one loopback port and never the loopback host as a whole - see PrivateAddressPolicy.
     * This is the first gate a request meets, so it has to be port-aware or the allowlist below
     * would never be consulted.
     */
    fun checkUrl(u: String): String {
        val uri = Uri.parse(u)
        if (uri.scheme != "http" && uri.scheme != "https") throw Blocked("scheme not allowed: ${uri.scheme}")
        val host = (uri.host ?: throw Blocked("no host")).lowercase()
        val port = uri.port.takeIf { it > 0 } ?: if (uri.scheme == "https") 443 else 80
        if (PrivateAddressPolicy.allows(host, port, privateAddressAllowlist)) return u
        val bad = host == "localhost" || host.endsWith(".local") || host.endsWith(".internal") ||
            Regex("^(127\\.|10\\.|192\\.168\\.|169\\.254\\.|172\\.(1[6-9]|2\\d|3[01])\\.|0\\.0\\.0\\.0)").containsMatchIn(host) ||
            host == "[::1]" || host.startsWith("[fe80") || host.startsWith("[fc") || host.startsWith("[fd")
        if (bad) throw Blocked("private or loopback host refused: $host")
        return u
    }

    private fun layout(w: WebView) {
        // While the pane shows this view its parent owns measurement. Measuring it here would fight
        // the real layout and resize the page under the user, so the offscreen sizing applies only
        // before the view is attached.
        if (w.parent != null) return
        w.measure(android.view.View.MeasureSpec.makeMeasureSpec(viewport.first, android.view.View.MeasureSpec.EXACTLY),
            android.view.View.MeasureSpec.makeMeasureSpec(viewport.second, android.view.View.MeasureSpec.EXACTLY))
        w.layout(0, 0, viewport.first, viewport.second)
    }

    private fun tab(key: String): Tab = synchronized(tabs) {
        lastKey = key
        tabs.getOrPut(key) { Tab(hardened(key), key) }
    }

    /** The key the pane should ask for: the workspace the engine last drove, or the UI's own. */
    fun surfaceKey(): String = lastKey ?: UI_KEY

    /** The WebView the pane shows for [key]. The host creates it; the pane only attaches it. */
    fun surface(key: String): WebView = tab(key).web

    /** The activity the pane's surface lives in. JS dialogs need it; null means "not attached". */
    fun attachActivity(a: android.app.Activity?) { activity = a }

    /** The address bar. Non-blocking on purpose: the pane polls stateOf() for the result. */
    fun navigateFromUi(key: String, url: String): String {
        val u = checkUrl(url)
        onUi { tab(key).web.loadUrl(u) }
        return u
    }

    fun reloadFromUi(key: String) { existing(key)?.let { t -> onUi { t.web.reload() } } }

    /** Non-creating on purpose: the pane polls this, and polling must not resurrect a closed tab. */
    fun stateOf(key: String): JSONObject = existing(key)?.let { state(it) } ?: JSONObject().put("url", "").put("title", "")

    private fun existing(key: String): Tab? = synchronized(tabs) { tabs[key] }
    private fun closeTab(key: String) {
        ext.drop(key)
        val t = synchronized(tabs) { tabs.remove(key) } ?: return
        onUi {
            t.web.stopLoading(); t.web.clearCache(true); t.web.clearHistory(); WebStorage.getInstance().deleteAllData(); CookieManager.getInstance().removeAllCookies(null)
            // Detach before destroy: a destroyed WebView that is still in a view hierarchy is a crash.
            (t.web.parent as? android.view.ViewGroup)?.removeView(t.web)
            t.web.destroy()
        }
    }

    /**
     * Keep the WebView's own HTTP cache under [CACHE_CEILING_BYTES].
     *
     * That cache lives in the app's WebView data directory, not in cacheDir, so
     * the app's cache trim cannot see it and Android's "Clear cache" does not
     * clear it. WebView exposes no byte quota on Android - the quota belongs to
     * the HTTP cache it owns - so the honest ceiling is a measurement after each
     * page load and a clear when it passes it. Measuring a directory is cheap
     * next to a page load, and this is deliberately the same 256 MB the app's
     * own prune uses: one cache ceiling in this app, not two.
     *
     * Closing a tab already clears the cache (closeTab -> clearCache(true)), so
     * a session that ends takes its cache with it; this is the case where a
     * single session browses long enough to fill it while the tab stays open.
     */
    private fun enforceCacheCeiling(key: String, web: WebView) {
        val dir = java.io.File(ctx.applicationInfo.dataDir, WEBVIEW_DATA_DIR)
        val bytes = dirBytes(dir)
        if (bytes <= CACHE_CEILING_BYTES) return
        onUi { web.clearCache(true) }
        Log.i(TAG, "webview cache over ceiling: $bytes bytes in ${dir.path}, cleared (tab=$key)")
    }

    /** Bytes under [root], symlinks counted as themselves and never followed. */
    internal fun dirBytes(root: java.io.File, depth: Int = 0): Long {
        if (depth > 8) return 0L
        val entries = root.listFiles() ?: return 0L
        var total = 0L
        for (e in entries) {
            total += if (e.isDirectory) dirBytes(e, depth + 1) else e.length()
        }
        return total
    }

    private fun <T> onUi(f: () -> T): T {
        if (Looper.myLooper() == Looper.getMainLooper()) return f()
        var r: Result<T>? = null; val l = CountDownLatch(1)
        ui.post { r = runCatching(f); l.countDown() }
        if (!l.await(15, TimeUnit.SECONDS)) throw java.util.concurrent.TimeoutException("ui thread busy")
        return r!!.getOrThrow()
    }

    private fun waitLoad(key: String) {
        val end = System.currentTimeMillis() + 30_000
        while (System.currentTimeMillis() < end) { if (onUi { tab(key).web.progress } >= 100) return; Thread.sleep(50) }
        throw java.util.concurrent.TimeoutException("page load")
    }

    private fun state(t: Tab): JSONObject = onUi {
        JSONObject().put("url", t.web.url ?: "").put("title", t.web.title ?: "").put("canGoBack", t.web.canGoBack())
            .put("canGoForward", t.web.canGoForward()).put("scrollX", t.web.scrollX).put("scrollY", t.web.scrollY)
            .put("viewportWidth", viewport.first).put("viewportHeight", viewport.second)
            .let { ext.stateExtras(t.key, it) }
    }
    private fun summary(t: Tab) = JSONObject().put("tabId", "tab-1").put("url", onUi { t.web.url ?: "" }).put("title", onUi { t.web.title ?: "" })
        .put("viewport", JSONObject().put("width", viewport.first).put("height", viewport.second)).put("active", true)

    private fun evalJson(key: String, js: String): JSONObject {
        var out: String? = null; val l = CountDownLatch(1)
        onUi { tab(key).web.evaluateJavascript(js) { out = it; l.countDown() } }
        if (!l.await(15, TimeUnit.SECONDS)) throw java.util.concurrent.TimeoutException("snapshot")
        // evaluateJavascript returns a JSON-encoded string of the JSON text we produced.
        // A JS-level failure yields null: answer with an empty object (snapshot still
        // replies, waitFor keeps polling) instead of throwing into execution_error.
        val s = JSONArray("[${out ?: "null"}]").getString(0)
        if (s == "null") return JSONObject()
        return JSONObject(s)
    }

    // ---- ref actions (refs come from the last snapshot, resolved through window.__reevRefs) -----------

    private fun refOf(cmd: JSONObject): String = cmd.optString("ref").ifEmpty {
        throw IllegalArgumentException("this action needs `ref` from a snapshot()")
    }

    /**
     * Run one fixed ref snippet and turn its answer into the matching failure. evalJson() returns an
     * empty object when the page script produced nothing, so success has to be explicit: a missing
     * `ok` is a failure, never a silent pass.
     */
    private fun refEval(key: String, ref: String, js: String): JSONObject {
        val r = evalJson(key, js.replace("__REF__", JSONObject.quote(ref)))
        when (r.optString("error")) {
            "" -> if (!r.optBoolean("ok")) throw IllegalArgumentException("$ref: the page script returned nothing")
            "ref_not_found" -> throw RefNotFound(ref)
            "not_select" -> throw IllegalArgumentException("element $ref is not a <select>")
            "not_checkable" -> throw IllegalArgumentException("element $ref is not a checkbox or radio")
            "not_editable" -> throw IllegalArgumentException("element $ref is not an editable field")
            "no_match" -> throw IllegalArgumentException("no option of $ref matches ${r.optString("value")}")
            else -> throw IllegalArgumentException("$ref: ${r.optString("error")}")
        }
        return r
    }

    private fun click(key: String, cmd: JSONObject): JSONObject {
        val ref = cmd.optString("ref").ifEmpty { null }
        val x: Double
        val y: Double
        if (ref != null) {
            val p = refEval(key, ref, REF_POINT_JS)
            x = p.getDouble("x"); y = p.getDouble("y")
        } else {
            if (!cmd.has("x") || !cmd.has("y")) throw IllegalArgumentException("click needs `ref` or `x`,`y`")
            x = cmd.getDouble("x"); y = cmd.getDouble("y")
        }
        var ctrl = false; var meta = false; var shift = false; var alt = false
        val mods = cmd.optJSONArray("modifiers")
        if (mods != null) for (i in 0 until mods.length()) when (mods.optString(i)) {
            "Control", "ControlOrMeta" -> ctrl = true
            "Meta" -> meta = true
            "Shift" -> shift = true
            "Alt" -> alt = true
            else -> throw IllegalArgumentException("unknown modifier: ${mods.optString(i)}")
        }
        val button = when (val b = cmd.optString("button", "left")) {
            "left" -> 0; "right" -> 2; "middle" -> 1
            else -> throw IllegalArgumentException("unknown mouse button: $b")
        }
        val dbl = cmd.optBoolean("doubleClick", false)
        // The plain path stays exactly what it always was (element.click()). Modifiers, a non-left button or a
        // double click need a synthetic MouseEvent sequence, which pages gating on isTrusted will not see.
        val plain = !dbl && button == 0 && !ctrl && !meta && !shift && !alt
        val js = CLICK_JS
            .replace("__X__", x.toString()).replace("__Y__", y.toString())
            .replace("__MODE__", if (plain) "0" else "1")
            .replace("__BUTTON__", button.toString())
            .replace("__CTRL__", ctrl.toString()).replace("__META__", meta.toString())
            .replace("__SHIFT__", shift.toString()).replace("__ALT__", alt.toString())
            .replace("__DOUBLE__", dbl.toString())
        val r = evalJson(key, js)
        if (r.optString("error") == "no_element_at_point") {
            throw IllegalArgumentException("nothing at ${x.toInt()},${y.toInt()} in the viewport")
        }
        if (!r.optBoolean("ok")) throw IllegalArgumentException("the click did not reach the page")
        return ok()
    }

    private fun type(key: String, cmd: JSONObject): JSONObject {
        val t = JSONObject.quote(cmd.getString("text")) // quote() makes it a JS string literal
        val ref = cmd.optString("ref").ifEmpty { null }
        if (ref != null) { refEval(key, ref, TYPE_REF_JS.replace("__TEXT__", t)); return ok() }
        onUi { tab(key).web.evaluateJavascript("(()=>{const e=document.activeElement;if(e&&('value' in e)){e.value+=$t;e.dispatchEvent(new Event('input',{bubbles:true}))}})()", null) }
        return ok()
    }

    private fun fill(key: String, cmd: JSONObject): JSONObject {
        refEval(key, refOf(cmd), FILL_JS.replace("__VALUE__", JSONObject.quote(cmd.getString("value"))))
        return ok()
    }

    private fun hover(key: String, cmd: JSONObject): JSONObject {
        refEval(key, refOf(cmd), HOVER_JS)
        return ok()
    }

    private fun select(key: String, cmd: JSONObject): JSONObject {
        val values = cmd.optJSONArray("values") ?: throw IllegalArgumentException("select needs `values`")
        if (values.length() == 0) throw IllegalArgumentException("select needs at least one value")
        val arr = JSONArray()
        for (i in 0 until values.length()) arr.put(values.getString(i))
        refEval(key, refOf(cmd), SELECT_JS.replace("__VALUES__", arr.toString()))
        return ok()
    }

    private fun check(key: String, cmd: JSONObject): JSONObject {
        val want = if (cmd.has("checked")) cmd.getBoolean("checked") else true
        refEval(key, refOf(cmd), CHECK_JS.replace("__CHECKED__", want.toString()))
        return ok()
    }

    /**
     * The agent's screenshot. Two paths on the same WebView, and the answer says which one ran:
     *
     *  * `via: cdp` - Page.captureScreenshot over the WebView's own DevTools socket. This is the
     *    path that keeps working once the pane attaches the view, because an attached,
     *    hardware-accelerated WebView draws through the renderer's surface and `draw(Canvas)`
     *    captures nothing.
     *  * `via: software-draw` - the old offscreen capture, forced into software for one frame.
     *    Kept so the tool never returns a silently blank image, and deleted once a real run
     *    reports `via: cdp`.
     */
    private fun screenshot(key: String): JSONObject = cdpScreenshot(key) ?: softwareDrawScreenshot(key)

    private fun cdpScreenshot(key: String): JSONObject? {
        val session = cdpSession(key) ?: return null
        return try {
            val res = JSONObject(session.call("Page.captureScreenshot", "{\"format\":\"png\"}"))
            val data = res.optString("data")
            if (data.isEmpty()) { dropCdp(key); null }
            else JSONObject().put("base64", data).put("mimeType", "image/png").put("via", "cdp")
        } catch (e: Exception) {
            Log.w(TAG, "cdp screenshot failed, falling back to software draw: ${e.message}")
            dropCdp(key)
            null
        }
    }

    /**
     * The Android half of the DevTools transport, kept here on purpose: the cdp package stays free
     * of Android imports so its harness can compile and run it on a plain JVM (linux-gates
     * kotlin-overrides). One LocalSocket in the abstract namespace, plus the close the streams
     * cannot do.
     */
    private fun devtoolsConnector() = AbstractUnixTransport.Connector { name, soTimeoutMs ->
        val s = android.net.LocalSocket()
        if (soTimeoutMs > 0) s.soTimeout = soTimeoutMs
        s.connect(android.net.LocalSocketAddress(name, android.net.LocalSocketAddress.Namespace.ABSTRACT))
        AbstractUnixTransport.Pipe(s.inputStream, s.outputStream) { runCatching { s.close() } }
    }

    private fun cdpSession(key: String): CdpSession? {
        synchronized(cdpSessions) { cdpSessions[key]?.let { return it } }
        val name = WebViewDevtools.socketName(android.os.Process.myPid()) ?: return null
        val target = try {
            val probe = AbstractUnixTransport(name, devtoolsConnector(), 4_000)
            probe.connect()
            try { WebViewDevtools.targetFor(probe, onUi { tab(key).web.url ?: "" }) } finally { probe.close() }
        } catch (e: Exception) {
            Log.w(TAG, "devtools target lookup failed: ${e.message}")
            null
        }
        if (target == null) return null
        val transport = AbstractUnixTransport(name, devtoolsConnector(), 15_000)
        return try {
            transport.connect()
            val ws = CdpWebSocket(transport, "/devtools/page/${target.id}")
            ws.handshake()
            CdpSession(ws).also {
                it.start()
                synchronized(cdpSessions) { cdpSessions[key] = it }
            }
        } catch (e: Exception) {
            runCatching { transport.close() }
            Log.w(TAG, "devtools session failed: ${e.message}")
            null
        }
    }

    private fun dropCdp(key: String) {
        synchronized(cdpSessions) { cdpSessions.remove(key) }?.let { runCatching { it.close() } }
    }

    private fun softwareDrawScreenshot(key: String): JSONObject {
        val bmp = onUi {
            val w = tab(key).web
            val previous = w.layerType
            // Forced for the capture and restored in a finally: a throw here must not leave the page
            // in software for the rest of the session, where every later screenshot inherits it.
            w.setLayerType(android.view.View.LAYER_TYPE_SOFTWARE, null)
            try {
                val b = Bitmap.createBitmap(viewport.first, viewport.second, Bitmap.Config.ARGB_8888)
                w.draw(android.graphics.Canvas(b))
                b
            } finally {
                w.setLayerType(previous, null)
            }
        }
        val bo = ByteArrayOutputStream(); bmp.compress(Bitmap.CompressFormat.PNG, 100, bo)
        return JSONObject().put("base64", android.util.Base64.encodeToString(bo.toByteArray(), android.util.Base64.NO_WRAP))
            .put("mimeType", "image/png").put("via", "software-draw")
    }

    /**
     * A JS dialog needs a window, so it goes to the activity the pane attached. With no activity the
     * dialog is cancelled rather than swallowed, so the page sees an answer either way.
     *
     * File chooser (`onShowFileChooser`) and camera/microphone prompts (`onPermissionRequest`) are
     * NOT wired here: both need request plumbing this patch does not add, so WebView's own defaults
     * still apply to them. Geolocation is not one of these - it arrives on
     * `onGeolocationPermissionsShowPrompt`, which `geolocationRequest` answers.
     */
    private fun jsDialog(message: String?, defaultValue: String?, onOk: (String?) -> Unit, onCancel: () -> Unit): Boolean {
        val a = activity ?: run { onCancel(); return true }
        val input = if (defaultValue == null) null else android.widget.EditText(a).apply { setText(defaultValue) }
        a.runOnUiThread {
            android.app.AlertDialog.Builder(a)
                .setMessage(message ?: "")
                .setView(input)
                .setPositiveButton(android.R.string.ok) { _, _ -> onOk(input?.text?.toString()) }
                .setNegativeButton(android.R.string.cancel) { _, _ -> onCancel() }
                .setOnCancelListener { onCancel() }
                .show()
        }
        return true
    }

    /**
     * One geolocation request from a page.
     *
     * The order is the whole point. An origin WebView cannot name is answered before anything else
     * looks at it: the store throws on a blank or opaque origin, and that throw would land inside
     * the WebView's callback with no answer for the page. Then the platform's own limits: a build
     * that does not declare the location permission cannot deliver coordinates however the user
     * answers, so it refuses and says why in the log rather than asking a question it cannot honour.
     * Then the app's grant, which WebView's location provider needs as much as the manifest line -
     * without it the page gets an error after the user has already said yes. Only then does the
     * store's answer, and the user's, decide.
     */
    private fun geolocationRequest(origin: String?, callback: GeolocationPermissions.Callback) {
        val o = browserOriginOrNull(origin)
        if (o == null) { callback.invoke(origin.orEmpty(), false, false); return }
        if (!geolocationDeclared()) {
            Log.i(TAG, "geolocation refused: this build declares no location permission")
            callback.invoke(o, false, false)
            return
        }
        if (geolocationGranted()) { answerFromStore(o, callback); return }
        locationGrantRequester { state ->
            onUi {
                if (state == "granted") answerFromStore(o, callback)
                else {
                    Log.i(TAG, "geolocation refused: the app's location grant is $state")
                    callback.invoke(o, false, false)
                }
            }
        }
    }

    /** The store's answer for one origin, prompting only when it has none. */
    private fun answerFromStore(o: String, callback: GeolocationPermissions.Callback) {
        when (val r = permissionPrompter.request(o, BrowserCapability.Geolocation)) {
            BrowserPromptResult.Granted -> callback.invoke(o, true, false)
            BrowserPromptResult.Denied -> callback.invoke(o, false, false)
            is BrowserPromptResult.RefusedByPlatform -> {
                Log.i(TAG, "geolocation refused by the platform: ${r.reason}")
                callback.invoke(o, false, false)
            }
            is BrowserPromptResult.Show -> showGeolocationPrompt(r.prompt, callback)
        }
    }

    /**
     * Show the dialog for [prompt] and keep every page request waiting on it.
     *
     * retain is false on every invoke below: the store is the memory. A WebView that retained would
     * answer the next request from its own copy, and a forget() in the store would never reach the
     * page that asks next.
     */
    private fun showGeolocationPrompt(prompt: BrowserPermissionPrompt, callback: GeolocationPermissions.Callback) {
        val wait = geoPending.getOrPut(prompt.id) { GeoWait(prompt.origin, ArrayList()) }
        wait.callbacks.add(callback)
        if (wait.callbacks.size > 1) return   // the dialog is already up for this prompt
        val a = activity
        val words = promptStrings
        if (a == null || words == null) {
            // No window, or no words read from strings.xml yet. The page is answered rather than left
            // hanging, and the log says which of the two it was.
            Log.i(TAG, "geolocation prompt not shown: ${if (a == null) "no activity" else "no prompt strings"}")
            answerGeolocation(prompt.id, allow = false, remember = false)
            return
        }
        a.runOnUiThread {
            val d = android.app.AlertDialog.Builder(a)
                .setTitle(words.title)
                .setMessage(java.lang.String.format(words.message, prompt.origin))
                .setPositiveButton(words.allow) { _, _ -> answerGeolocation(prompt.id, allow = true, remember = true) }
                .setNegativeButton(words.deny) { _, _ -> answerGeolocation(prompt.id, allow = false, remember = true) }
                .setOnCancelListener { answerGeolocation(prompt.id, allow = false, remember = false) }
                .create()
            geoDialogs[prompt.id] = d
            d.show()
        }
    }

    /**
     * Record the user's answer, persist it, and answer every callback waiting on [promptId].
     *
     * remember=false (a dismissed dialog, a navigation, a hidden prompt) answers this request only:
     * the origin is asked again next time, which is what a question that never got an answer means.
     */
    private fun answerGeolocation(promptId: String, allow: Boolean, remember: Boolean) {
        val wait = geoPending.remove(promptId) ?: return
        geoDialogs.remove(promptId)?.dismiss()
        val answered = permissionPrompter.answer(promptId, allow, remember)
        if (answered && remember) savePermissionStore()
        val grant = answered && allow
        for (cb in wait.callbacks) cb.invoke(wait.origin, grant, false)
    }

    /** Write the answers. A failure keeps them for this process and costs the next one a prompt, so
     *  it is a line in the log, never an exception thrown out of a dialog callback. */
    private fun savePermissionStore() {
        try {
            permissionStore.saveTo(permissionFile)
        } catch (e: Exception) {
            Log.w(TAG, "browser permission answers not saved to $permissionFile: ${e.message}")
        }
    }

    /**
     * Whether this build declares the location permission, read from the package's own request list
     * so the WebView setting follows the manifest rather than a second copy of the answer.
     */
    private fun geolocationDeclared(): Boolean = declaredLocation ?: run {
        val declared = try {
            ctx.packageManager.getPackageInfo(ctx.packageName, PackageManager.GET_PERMISSIONS)
                ?.requestedPermissions
                ?.any { it == Manifest.permission.ACCESS_FINE_LOCATION || it == Manifest.permission.ACCESS_COARSE_LOCATION } == true
        } catch (e: Exception) { false }
        declaredLocation = declared
        declared
    }

    /** Whether the app holds the grant right now. A manifest line is not a grant: the system asks
     *  the user, and until they answer WebView's location provider gets nothing at all. */
    private fun geolocationGranted(): Boolean =
        ctx.checkSelfPermission(Manifest.permission.ACCESS_FINE_LOCATION) == PackageManager.PERMISSION_GRANTED ||
        ctx.checkSelfPermission(Manifest.permission.ACCESS_COARSE_LOCATION) == PackageManager.PERMISSION_GRANTED

    /**
     * The answers on disk, or an empty store when the file cannot be read.
     *
     * The reason and the path go to the log: a store that came back silently empty turns a
     * remembered deny into a fresh prompt, and the reader of that log is the only one who can tell
     * a corrupt file from a first run.
     */
    private fun loadPermissionStore(file: java.io.File): BrowserPermissionStore = try {
        BrowserPermissionStore.loadFrom(file)
    } catch (e: Exception) {
        Log.w(TAG, "browser permission store $file unreadable, starting with none: ${e.message}")
        BrowserPermissionStore()
    }

    private fun waitFor(key: String, cmd: JSONObject): JSONObject {
        val end = System.currentTimeMillis() + cmd.optLong("timeoutMs", 10_000).coerceIn(1, 30_000)
        val sel = cmd.optString("selector"); val text = cmd.optString("text"); val gone = cmd.optString("textGone")
        // selector/text travel as JS string literals via JSONObject.quote, never concatenated raw
        val js = when {
            sel.isNotEmpty() -> "JSON.stringify({ok:!!document.querySelector(${JSONObject.quote(sel)})})"
            text.isNotEmpty() -> "JSON.stringify({ok:!!document.body&&document.body.innerText.includes(${JSONObject.quote(text)})})"
            gone.isNotEmpty() -> "JSON.stringify({ok:!document.body||!document.body.innerText.includes(${JSONObject.quote(gone)})})"
            else -> throw IllegalArgumentException("waitFor needs selector, text or textGone")
        }
        while (System.currentTimeMillis() < end) { if (evalJson(key, js).optBoolean("ok")) return ok(); Thread.sleep(100) }
        throw java.util.concurrent.TimeoutException("waitFor")
    }

    companion object {
        /** The WebView's own data directory, beside files/ and cache/ in the app root. */
        internal const val WEBVIEW_DATA_DIR = "app_webview"

        /** The browser's permission answers, one line per origin and capability, under filesDir. */
        internal const val PERMISSION_STORE_FILE = "browser_permissions.tsv"

        /** The activity ReevPlugin has attached, published here rather than pushed to the instance:
         *  the plugins attach before the runtime service builds this host, so an instance-only hand
         *  over reaches a host that does not exist yet. Cleared with the plugin's own activity. */
        @Volatile internal var paneActivity: android.app.Activity? = null

        /** The dialog's words, read from res/values/strings.xml by ReevPlugin, which has the generated
         *  R class. This file cannot name a resource id itself: it typechecks with android.jar and no
         *  generated R (linux-gates: android-host-compile), so the words arrive as text. Null until
         *  the plugin has read them, and a null set refuses the prompt rather than opening a dialog
         *  with an empty title - a dialog nobody can read is worse than a refusal. */
        @Volatile internal var promptStrings: BrowserPromptStrings? = null

        /** Asks the app for the Android location grant and says how it went: "granted", "denied",
         *  "denied_permanent" or "no_activity" - the words ReevPlugin uses for the microphone.
         *  Installed by ReevPlugin at engine attach and put back to the refusal at detach, so a
         *  detached plugin never leaves the host asking a dead Activity. A function type rather than
         *  a call into ReevPlugin because this file typechecks without the Flutter embedding on the
         *  classpath (linux-gates: android-host-compile). The default refuses, so a host with no
         *  requester answers the page instead of showing a prompt it cannot deliver. */
        @Volatile internal var locationGrantRequester: ((String) -> Unit) -> Unit = { cb -> cb("no_activity") }

        /** The same ceiling the app's cache prune uses, so the app has one number. */
        internal const val CACHE_CEILING_BYTES = 256L * 1024 * 1024

        private const val TAG = "ReevBrowserHost"

        /** The surface key the pane uses before the engine has driven any workspace. */
        const val UI_KEY = "ui"

        /** The host the Flutter platform-view factory and the browser channel talk to. One per process. */
        @Volatile var current: ReevBrowserHost? = null

        /** Shared ref lookup: `__REF__` is a JS string literal, and `return` exits the action snippet. */
        private const val REF_LOOKUP = "var m=window.__reevRefs;var el=m&&m.get(__REF__);if(!el||!el.isConnected)return JSON.stringify({error:'ref_not_found'});"

        /** Resolve a ref to its viewport centre, scrolling it into view first (the reference does the same). */
        private const val REF_POINT_JS = "(function(){" + REF_LOOKUP + "el.scrollIntoView({block:'center',inline:'center'});var b=el.getBoundingClientRect();return JSON.stringify({ok:true,x:b.left+b.width/2,y:b.top+b.height/2});})()"

        private const val CLICK_JS = "(function(){" +
            "var x=__X__,y=__Y__;var e=document.elementFromPoint(x,y);if(!e)return JSON.stringify({error:'no_element_at_point'});" +
            "if(__MODE__===0){e.click();return JSON.stringify({ok:true,tag:e.tagName.toLowerCase(),plain:true});}" +
            "var o={bubbles:true,cancelable:true,composed:true,view:window,clientX:x,clientY:y,ctrlKey:__CTRL__,metaKey:__META__,shiftKey:__SHIFT__,altKey:__ALT__,button:__BUTTON__,buttons:(__BUTTON__===0?1:(__BUTTON__===2?2:4))};" +
            "e.dispatchEvent(new MouseEvent('mousedown',o));e.dispatchEvent(new MouseEvent('mouseup',o));e.dispatchEvent(new MouseEvent('click',o));" +
            "if(__DOUBLE__)e.dispatchEvent(new MouseEvent('dblclick',o));" +
            "if(__BUTTON__===2)e.dispatchEvent(new MouseEvent('contextmenu',o));" +
            "return JSON.stringify({ok:true,tag:e.tagName.toLowerCase(),plain:false});})()"

        private const val TYPE_REF_JS = "(function(){" + REF_LOOKUP + "if(!('value' in el))return JSON.stringify({error:'not_editable'});el.focus&&el.focus();el.value+=__TEXT__;el.dispatchEvent(new Event('input',{bubbles:true}));return JSON.stringify({ok:true});})()"

        private const val FILL_JS = "(function(){" + REF_LOOKUP + "if(!('value' in el))return JSON.stringify({error:'not_editable'});el.focus&&el.focus();el.value=__VALUE__;el.dispatchEvent(new Event('input',{bubbles:true}));el.dispatchEvent(new Event('change',{bubbles:true}));return JSON.stringify({ok:true});})()"

        private const val HOVER_JS = "(function(){" + REF_LOOKUP + "var r=el.getBoundingClientRect();var o={bubbles:true,cancelable:true,view:window,clientX:r.left+r.width/2,clientY:r.top+r.height/2};el.dispatchEvent(new MouseEvent('mouseover',o));el.dispatchEvent(new MouseEvent('mouseenter',o));el.dispatchEvent(new MouseEvent('mousemove',o));return JSON.stringify({ok:true});})()"

        private const val SELECT_JS = "(function(){" + REF_LOOKUP + "if(el.tagName!=='SELECT')return JSON.stringify({error:'not_select'});var want=__VALUES__;var opts=Array.prototype.slice.call(el.options);var hit=[];for(var i=0;i<want.length;i++){var w=want[i];var o=null;for(var j=0;j<opts.length;j++){if(opts[j].value===w){o=opts[j];break}}if(!o){for(var k=0;k<opts.length;k++){if((opts[k].text||'').trim()===w){o=opts[k];break}}}if(!o)return JSON.stringify({error:'no_match',value:w});hit.push(o)}for(var q=0;q<opts.length;q++){opts[q].selected=hit.indexOf(opts[q])>=0}el.dispatchEvent(new Event('input',{bubbles:true}));el.dispatchEvent(new Event('change',{bubbles:true}));return JSON.stringify({ok:true,count:hit.length});})()"

        private const val CHECK_JS = "(function(){" + REF_LOOKUP + "var ty=(el.type||'').toLowerCase();if(!(el.tagName==='INPUT'&&(ty==='checkbox'||ty==='radio')))return JSON.stringify({error:'not_checkable'});var want=__CHECKED__;if(el.checked!==want){el.click()}return JSON.stringify({ok:true,checked:el.checked});})()"
        // Fixed snippet: aligned to shared browser-use/snapshot.ts (strict zod
        // schemas). Top level {url, title, dom?, domTruncated?, elements,
        // truncated} - no extra keys anywhere (all three schemas are .strict()).
        // dom = flattened visible semantic walk {tag, depth, inViewport, ref?,
        // role?, name?, text?, attributes?}; a dom node carries ref only when it
        // is also in elements (same element -> same ref). elements = interactive
        // handles (a/button/input/select/textarea/[role]) in DOM order with
        // refs e1..eN; selector/xpath/rect required, value/disabled/checked/
        // parentRef/attributes optional. Strings bounded at 200, both arrays
        // bounded by __MAX__; domTruncated / truncated report the caps (spec s.4).
        const val SNAPSHOT_JS = """(()=>{const max=__MAX__;
const INTER='a,button,input,select,textarea,[role]';const SKIP=['script','style','noscript','svg','path','head','meta','link','br','hr'];
const A=['id','name','type','href','role','aria-label','placeholder','alt','title'];
function attrs(e){const at={};for(const k of A){const v=e.getAttribute(k);if(v!=null)at[k]=v.slice(0,200)}return at}
function inVp(r){return r.bottom>0&&r.top<innerHeight&&r.right>0&&r.left<innerWidth}
const refs=new Map();const els=[];
const cand=document.querySelectorAll(INTER);
for(const e of cand){if(els.length>=max)break;
const r=e.getBoundingClientRect();const ref='e'+(els.length+1);refs.set(e,ref);
const en={ref:ref,tag:e.tagName.toLowerCase(),role:e.getAttribute('role')||undefined,name:(e.getAttribute('aria-label')||'').slice(0,200)||undefined,text:(e.innerText||'').slice(0,200)||undefined,selector:e.id?'#'+e.id:e.tagName.toLowerCase(),xpath:'',rect:{x:r.x,y:r.y,width:r.width,height:r.height},inViewport:inVp(r)};
const tg=e.tagName;
if(tg==='INPUT'||tg==='SELECT'||tg==='TEXTAREA'){const v=e.value;if(v)en.value=String(v).slice(0,200)}
if(e.disabled)en.disabled=true;
if((e.type==='checkbox'||e.type==='radio')&&typeof e.checked==='boolean')en.checked=e.checked;
let pa=e.parentElement;while(pa){const pr=refs.get(pa);if(pr){en.parentRef=pr;break}pa=pa.parentElement}
const at=attrs(e);if(Object.keys(at).length)en.attributes=at;
els.push(en)}
const truncated=cand.length>max;
const out=[];let i=0;let domTrunc=false;
function walk(e,d){if(i>=max){domTrunc=true;return}
const tag=e.tagName.toLowerCase();if(SKIP.indexOf(tag)>=0)return;i++;
const r=e.getBoundingClientRect();
const n={tag:tag,depth:d,inViewport:inVp(r)};
const ref=refs.get(e);if(ref)n.ref=ref;
const role=e.getAttribute('role');if(role)n.role=role;
const al=e.getAttribute('aria-label');if(al)n.name=al.slice(0,200);
let own='';const cn=e.childNodes;for(let k=0;k<cn.length;k++){if(cn[k].nodeType===3)own+=cn[k].textContent+' '}
own=own.replace(/\s+/g,' ').trim();if(own)n.text=own.slice(0,200);
const at2=attrs(e);if(Object.keys(at2).length)n.attributes=at2;
out.push(n);
const ch=e.children;for(let k=0;k<ch.length;k++)walk(ch[k],d+1)}
if(document.body)walk(document.body,0);
const rev=new Map();refs.forEach(function(ref,el){rev.set(ref,el)});window.__reevRefs=rev;
const res={url:location.href,title:document.title,dom:out,elements:els,truncated:truncated};
if(domTrunc)res.domTruncated=true;
return JSON.stringify(res)})()"""
    }
}

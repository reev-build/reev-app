// SKELETON, not compiled (CI is the gate). Native WebView side of the browser extensions, command names as pinned
// by Main 4:22 PM. No addJavascriptInterface (host R6): page-side state (errors, perf timing, storage) is PULLED
// with evaluateJavascript from a page-side shim, so page errors are still captured.
package ai.reev.runtime

import android.webkit.*
import org.json.JSONArray
import org.json.JSONObject

class ReevBrowserExt(
    private val onUi: (() -> Any?) -> Any?,
    private val webOf: (String) -> WebView,
    private val evalJson: (String, String) -> JSONObject,
    private val viewportSet: (String, Int, Int) -> Unit,
    private val checkUrl: (String) -> String,
) {
    /** Bounded ring with monotonically increasing seq; `dropped` counts evicted entries. */
    class Ring(private val max: Int) {
        private val q = ArrayDeque<JSONObject>(); private var seq = 0L; var dropped = 0L; private set
        @Synchronized fun add(j: JSONObject) { j.put("seq", ++seq); q.addLast(j); while (q.size > max) { q.removeFirst(); dropped++ } }
        @Synchronized fun clear() { q.clear() }
        @Synchronized fun read(since: Long, limit: Int, keep: (JSONObject) -> Boolean): JSONObject {
            val out = JSONArray(); var last = since
            for (j in q) { if (j.getLong("seq") <= since || !keep(j)) continue; if (out.length() >= limit) break; out.put(j); last = j.getLong("seq") }
            return JSONObject().put("events", out).put("nextSeq", if (out.length() == 0) maxOf(since, seq) else last).put("dropped", dropped)
        }
    }
    class Throttle(val offline: Boolean, val latencyMs: Int, val downKbps: Int, val upKbps: Int)
    class TabExt {
        val net = Ring(500); val console = Ring(1000); val errors = Ring(1000)
        @Volatile var watching = false; @Volatile var bodyMax = 0; @Volatile var textOnly = true
        @Volatile var patterns: List<Regex> = emptyList(); var rawPatterns: List<String> = emptyList()
        @Volatile var preset = "none"; @Volatile var blockedCount = 0; @Volatile var throttle: Throttle? = null
        var defaultUa: String? = null; @Volatile var dpr = 1.0; @Volatile var touch = false; var shimOn = false
    }
    private val exts = HashMap<String, TabExt>()
    fun ext(key: String): TabExt = synchronized(exts) { exts.getOrPut(key) { TabExt() } }
    fun drop(key: String) { synchronized(exts) { exts.remove(key) } }
    fun blockedCount(key: String) = ext(key).blockedCount

    companion object {
        /** Tab capability ids advertised in the descriptor (host "capabilities"). */
        val CAPABILITIES = listOf("network", "blocking", "console", "cookies", "storage", "emulation", "throttle")
        const val MAX_PATTERNS = 200
        /** Page-side shim: collects errors/unhandled rejections in window.__reevErr (pulled by getPageErrors) + DPR/touch overrides. */
        const val SHIM_JS = """(()=>{try{if(window.__reevH)return;window.__reevH=1;window.__reevErr=[];window.__reevErrSeq=0;
const p=(t,m,s,l,c,st)=>{if(window.__reevErr.length>=1000)window.__reevErr.shift();window.__reevErr.push({type:t,message:String(m).slice(0,4000),source:s||'',line:l||0,col:c||0,stack:st?String(st).slice(0,4000):'',ts:Date.now(),pseq:++window.__reevErrSeq})};
addEventListener('error',e=>p('error',e.message,e.filename,e.lineno,e.colno,e.error&&e.error.stack));
addEventListener('unhandledrejection',e=>{const r=e.reason;p('unhandledrejection',r&&r.message||r,'',0,0,r&&r.stack)});
const d=window.__reevDpr;if(d)Object.defineProperty(window,'devicePixelRatio',{get:()=>d,configurable:true});
if(window.__reevTouch){Object.defineProperty(navigator,'maxTouchPoints',{get:()=>5,configurable:true});window.ontouchstart=null}}catch(e){}})()"""
        fun glob(g: String): Regex = Regex("^" + g.split("*").joinToString(".*") { Regex.escape(it) } + "$", RegexOption.IGNORE_CASE)
    }

    // ---- WebViewClient / WebChromeClient hooks (wire into ReevBrowserHost) ------------------------------
    /** First thing in shouldInterceptRequest (after checkUrl). Non-null replaces the network fetch. */
    fun intercept(key: String, r: WebResourceRequest): WebResourceResponse? {
        val e = ext(key); val url = r.url.toString()
        val hit = e.patterns.any { it.containsMatchIn(url) }
        if (e.watching) e.net.add(JSONObject().put("ts", System.currentTimeMillis()).put("url", url).put("method", r.method)
            .put("resourceType", typeOf(r)).put("mainFrame", r.isForMainFrame).put("headers", JSONObject(r.requestHeaders as Map<*, *>))
            .put("blocked", hit).put("hasGesture", r.hasGesture()))
        if (hit) { e.blockedCount++; return WebResourceResponse("text/plain", "utf-8", 204, "Blocked", mapOf("x-reev-blocked" to "1"), "".byteInputStream()) }
        val t = e.throttle ?: return null
        if (t.offline) return WebResourceResponse("text/plain", "utf-8", 503, "Offline", mapOf("x-reev-offline" to "1"), "".byteInputStream())
        if (t.latencyMs > 0) try { Thread.sleep(t.latencyMs.toLong().coerceAtMost(10_000)) } catch (x: InterruptedException) {}
        return null
    }
    fun onHttpError(key: String, r: WebResourceRequest, status: Int, headers: Map<String, String>?) {
        val e = ext(key); if (!e.watching) return
        e.net.add(JSONObject().put("ts", System.currentTimeMillis()).put("url", r.url.toString()).put("method", r.method).put("event", "response")
            .put("status", status).put("headers", JSONObject((headers ?: emptyMap()) as Map<*, *>)))
    }
    fun onNetError(key: String, r: WebResourceRequest, code: Int, desc: String) {
        val e = ext(key); if (!e.watching) return
        e.net.add(JSONObject().put("ts", System.currentTimeMillis()).put("url", r.url.toString()).put("event", "error").put("code", code).put("message", desc))
    }
    /** WebViewClient.onPageStarted: install the shim (before most page scripts; not guaranteed for inline head scripts). */
    fun onPageStarted(key: String, web: WebView) {
        val e = ext(key)
        web.evaluateJavascript("window.__reevDpr=${e.dpr};window.__reevTouch=${e.touch};" + SHIM_JS, null)
    }
    fun onConsole(key: String, m: ConsoleMessage) {
        ext(key).console.add(JSONObject().put("ts", System.currentTimeMillis()).put("level", lvl(m.messageLevel()))
            .put("message", m.message().take(4000)).put("source", m.sourceId() ?: "").put("line", m.lineNumber()))
    }
    private fun lvl(l: ConsoleMessage.MessageLevel) = when (l) { ConsoleMessage.MessageLevel.ERROR -> "error"; ConsoleMessage.MessageLevel.WARNING -> "warn"
        ConsoleMessage.MessageLevel.DEBUG -> "debug"; ConsoleMessage.MessageLevel.TIP -> "info"; else -> "log" }
    private fun typeOf(r: WebResourceRequest): String {
        if (r.isForMainFrame) return "document"
        val p = (r.url.path ?: "").lowercase(); val a = r.requestHeaders["Accept"] ?: ""
        return when {
            p.endsWith(".js") || p.endsWith(".mjs") -> "script"; p.endsWith(".css") -> "stylesheet"
            Regex("\\.(png|jpe?g|gif|webp|svg|ico|avif)$").containsMatchIn(p) || a.startsWith("image/") -> "image"
            Regex("\\.(woff2?|ttf|otf)$").containsMatchIn(p) -> "font"; Regex("\\.(mp4|webm|mp3|ogg|m3u8)$").containsMatchIn(p) -> "media"
            a.contains("json") || r.requestHeaders["X-Requested-With"] != null -> "xhr"; else -> "other"
        }
    }

    // ---- commands ---------------------------------------------------------------------------------------
    /** Null when `method` is not an extension command; otherwise the body merged into {ok:true,...}. Names as pinned. */
    fun handle(key: String, method: String, cmd: JSONObject): JSONObject? {
        val e = ext(key)
        return when (method) {
            "networkEnable" -> { e.watching = true; e.bodyMax = cmd.optInt("bodyMaxBytes", 0).coerceIn(0, 1_000_000); e.textOnly = cmd.optBoolean("textTypesOnly", true)
                JSONObject().put("watching", true).put("bodiesCaptured", false).put("note", "bodies are not captured on the WebView path; status/headers/timing only") }
            "networkDisable" -> { e.watching = false; JSONObject().put("watching", false) }
            "getNetworkEvents" -> { val g = cmd.optString("urlGlob").takeIf { it.isNotEmpty() }?.let { glob(it) }; val m = cmd.optString("httpMethod").uppercase(); val t = cmd.optString("resourceType")
                val r = e.net.read(cmd.optLong("sinceSeq", 0), cmd.optInt("limit", 100).coerceIn(1, 500)) { j ->
                    (g == null || g.containsMatchIn(j.optString("url"))) && (m.isEmpty() || j.optString("method") == m) && (t.isEmpty() || j.optString("resourceType") == t) }
                r.put("timing", perfTiming(key)) }
            "setBlockList" -> { val a = cmd.getJSONArray("patterns"); require(a.length() <= MAX_PATTERNS) { "too many patterns" }
                val raw = (0 until a.length()).map { a.getString(it) }; require(raw.all { it.isNotBlank() && it.length <= 500 }) { "bad pattern" }
                e.patterns = raw.map { glob(it).let { rx -> Regex(rx.pattern.removePrefix("^").removeSuffix("$"), RegexOption.IGNORE_CASE) } }; e.rawPatterns = raw
                JSONObject().put("patterns", JSONArray(raw)).put("blockedCount", e.blockedCount) }
            "getBlockList" -> JSONObject().put("patterns", JSONArray(e.rawPatterns)).put("blockedCount", e.blockedCount)
            "clearBlockList" -> { e.patterns = emptyList(); e.rawPatterns = emptyList(); JSONObject().put("patterns", JSONArray()) }
            "getConsoleLogs" -> { val lv = cmd.optJSONArray("levels")?.let { a -> (0 until a.length()).map { a.getString(it) }.toSet() }
                e.console.read(cmd.optLong("sinceSeq", 0), cmd.optInt("limit", 200).coerceIn(1, 1000)) { lv == null || it.optString("level") in lv } }
            "clearConsoleLogs" -> { e.console.clear(); e.errors.clear(); onUi { webOf(key).evaluateJavascript("window.__reevErr=[]", null) }; JSONObject() }
            "getPageErrors" -> { pullErrors(key, e); e.errors.read(cmd.optLong("sinceSeq", 0), cmd.optInt("limit", 200).coerceIn(1, 1000)) { true } }
            "getCookies" -> JSONObject().put("cookies", cookies(key, cmd)).put("note", "httpOnly/expiry/SameSite are not exposed by CookieManager")
            "setCookie" -> { val u = checkUrl(cmd.getString("url")); setCookie(u, cmd); onUi { CookieManager.getInstance().flush() }; JSONObject() }
            "clearCookies" -> { clearCookies(key, cmd); JSONObject() }
            "getStorage" -> JSONObject().put("items", storageGet(key, cmd.getString("area")))
            "setStorageItem" -> { storageOp(key, cmd.getString("area"), "setItem", cmd.getString("key"), cmd.getString("value")); JSONObject() }
            "removeStorageItem" -> { storageOp(key, cmd.getString("area"), "removeItem", cmd.getString("key"), null); JSONObject() }
            "clearStorage" -> { storageOp(key, cmd.getString("area"), "clear", null, null); JSONObject() }
            "exportSession" -> exportSession(key)
            "importSession" -> importSession(key, cmd)
            "setUserAgent" -> { val web = webOf(key); val ua = if (cmd.optBoolean("reset")) null else cmd.getString("userAgent").ifEmpty { null }
                onUi { if (e.defaultUa == null) e.defaultUa = web.settings.userAgentString; web.settings.userAgentString = ua ?: e.defaultUa }
                JSONObject().put("userAgent", ua ?: JSONObject.NULL).put("note", "applies from the next navigation") }
            "setDeviceMetrics" -> { if (cmd.optBoolean("reset")) { e.dpr = 1.0; e.touch = false; JSONObject().put("emulating", false).put("note", "viewport restored by browserViewportSet") }
                else { val w = cmd.getInt("width"); val h = cmd.getInt("height"); require(w in 320..3840 && h in 320..2160) { "viewport out of range" }
                    e.dpr = cmd.optDouble("deviceScaleFactor", 1.0).coerceIn(1.0, 4.0); e.touch = cmd.optBoolean("touch", cmd.optBoolean("mobile", false)); viewportSet(key, w, h); applyPageOverrides(key, e)
                    JSONObject().put("emulating", true).put("width", w).put("height", h).put("deviceScaleFactor", e.dpr).put("touch", e.touch)
                        .put("note", "dpr and touch are page-level JS overrides; 'mobile' only affects the UA the caller sets") } }
            "setTouchEmulation" -> { e.touch = cmd.optBoolean("enabled"); applyPageOverrides(key, e); JSONObject().put("touch", e.touch) }
            "setNetworkThrottle" -> { e.preset = cmd.optString("preset", "custom"); e.throttle = if (e.preset == "none" || (!cmd.has("offline") && !cmd.has("latencyMs"))) null
                    else Throttle(cmd.optBoolean("offline"), cmd.optInt("latencyMs", 0).coerceIn(0, 10_000), cmd.optInt("downKbps", 0), cmd.optInt("upKbps", 0)); throttleJson(e) }
            "getNetworkThrottle" -> throttleJson(e)
            else -> null
        }
    }
    private fun throttleJson(e: TabExt) = JSONObject().put("throttle", e.throttle?.let { JSONObject().put("preset", e.preset).put("offline", it.offline).put("latencyMs", it.latencyMs).put("downKbps", it.downKbps).put("upKbps", it.upKbps) } ?: JSONObject.NULL)
        .put("note", "offline blocks every request; latencyMs delays each intercepted request; throughput is not shaped")

    private fun applyPageOverrides(key: String, e: TabExt) { onUi { webOf(key).evaluateJavascript("window.__reevDpr=${e.dpr};window.__reevTouch=${e.touch};try{Object.defineProperty(window,'devicePixelRatio',{get:()=>${e.dpr},configurable:true})}catch(x){}", null) } }
    @Volatile private var lastPseq = HashMap<String, Long>()
    private fun pullErrors(key: String, e: TabExt) {
        val arr = try { evalJson(key, "JSON.stringify({e:window.__reevErr||[]})").optJSONArray("e") } catch (x: Exception) { null } ?: return
        val seen = synchronized(lastPseq) { lastPseq[key] ?: 0L }; var max = seen
        for (i in 0 until arr.length()) { val j = arr.getJSONObject(i); val p = j.optLong("pseq"); if (p <= seen) continue; max = maxOf(max, p); j.remove("pseq"); e.errors.add(j) }
        synchronized(lastPseq) { lastPseq[key] = max }
    }
    /** status/size/duration for finished resources (PerformanceResourceTiming), pulled with no bridge. */
    private fun perfTiming(key: String): JSONArray = try {
        evalJson(key, "JSON.stringify({t:performance.getEntriesByType('resource').slice(-300).map(r=>({url:r.name,status:r.responseStatus||0,initiator:r.initiatorType,startMs:Math.round(r.startTime),durationMs:Math.round(r.duration),transferSize:r.transferSize||0}))})").optJSONArray("t") ?: JSONArray()
    } catch (x: Exception) { JSONArray() }

    // ---- cookies + storage ------------------------------------------------------------------------------
    private fun cookies(key: String, cmd: JSONObject): JSONArray {
        val urls = when { cmd.has("url") -> listOf(checkUrl(cmd.getString("url"))); cmd.has("domain") -> listOf("https://" + cmd.getString("domain").trimStart('.')).map { checkUrl(it) }
            else -> listOf((onUi { webOf(key).url } as String?) ?: throw IllegalStateException("no page loaded")) }
        val out = JSONArray()
        for (u in urls) CookieManager.getInstance().getCookie(u)?.split(";")?.forEach { kv -> val i = kv.indexOf('=')
            if (i > 0) out.put(JSONObject().put("url", u).put("name", kv.substring(0, i).trim()).put("value", kv.substring(i + 1).trim())) }
        return out
    }
    private fun setCookie(u: String, c: JSONObject) {
        val name = c.getString("name"); val value = c.getString("value"); val bad = Regex("[;\\r\\n]")
        require(!bad.containsMatchIn(name) && !bad.containsMatchIn(value) && name.isNotEmpty()) { "illegal cookie chars" }
        val parts = arrayListOf("$name=$value", "Path=" + c.optString("path", "/").also { require(!bad.containsMatchIn(it)) { "bad path" } })
        if (c.optBoolean("secure")) parts.add("Secure"); if (c.optBoolean("httpOnly")) parts.add("HttpOnly")
        c.optString("sameSite").takeIf { it.matches(Regex("(?i)lax|strict|none")) }?.let { parts.add("SameSite=$it") }
        if (c.has("expires")) { val x = c.getDouble("expires"); val sec = if (x > 1e11) x / 1000 else x // epoch seconds (ms tolerated)
            parts.add("Max-Age=" + maxOf(0L, (sec - System.currentTimeMillis() / 1000.0).toLong())) }
        c.optString("domain").takeIf { it.matches(Regex("[\\w.-]+")) }?.let { parts.add("Domain=$it") }
        onUi { CookieManager.getInstance().setCookie(u, parts.joinToString("; ")) }
    }
    private fun clearCookies(key: String, cmd: JSONObject) {
        val cm = CookieManager.getInstance()
        if (!cmd.has("url") && !cmd.has("domain")) { onUi { cm.removeAllCookies(null); cm.flush() }; return }
        for (c in cookies(key, cmd)) { val u = c.getString("url")
            onUi { cm.setCookie(u, c.getString("name") + "=; Max-Age=0; Path=/") ; cm.setCookie(u, c.getString("name") + "=; Max-Age=0") }
        }
        onUi { cm.flush() }
    }
    private fun area(a: String): String = when (a) { "local" -> "localStorage"; "session" -> "sessionStorage"; else -> throw IllegalArgumentException("area must be local|session") }
    private fun storageGet(key: String, a: String): JSONObject = evalJson(key, "JSON.stringify(Object.assign({},${area(a)}))")
    private fun storageOp(key: String, a: String, op: String, k: String?, v: String?) {
        val args = listOfNotNull(k, v).joinToString(",") { JSONObject.quote(it) }
        onUi { webOf(key).evaluateJavascript("try{${area(a)}.$op($args)}catch(e){}", null) }
    }
    private fun exportSession(key: String): JSONObject {
        val url = (onUi { webOf(key).url } as String?) ?: throw IllegalStateException("no page loaded")
        val st = try { evalJson(key, "JSON.stringify({l:Object.assign({},localStorage),s:Object.assign({},sessionStorage)})") } catch (x: Exception) { JSONObject() }
        return JSONObject().put("version", 1).put("url", url).put("cookies", cookies(key, JSONObject().put("url", url)))
            .put("localStorage", st.optJSONObject("l") ?: JSONObject()).put("sessionStorage", st.optJSONObject("s") ?: JSONObject())
    }
    /** Cookies are set for the session url; storage is written only while the tab is on that same origin (navigates there first). */
    private fun importSession(key: String, cmd: JSONObject): JSONObject {
        val s = cmd.optJSONObject("session") ?: cmd; require(s.optInt("version") == 1) { "unsupported session version" }
        val url = checkUrl(s.getString("url")); val cs = s.optJSONArray("cookies") ?: JSONArray(); require(cs.length() <= 2000) { "too many cookies" }
        for (i in 0 until cs.length()) { val c = cs.getJSONObject(i); setCookie(checkUrl(c.optString("url", url)), c) }
        onUi { CookieManager.getInstance().flush() }
        val web = webOf(key); val origin = java.net.URI(url).let { "${it.scheme}://${it.authority}" }
        val here = (onUi { web.url } as String?) ?: ""
        var applied = false
        val l = s.optJSONObject("localStorage"); val ss = s.optJSONObject("sessionStorage")
        if ((l != null || ss != null) && here.startsWith(origin)) {
            val js = "(()=>{const L=JSON.parse(${JSONObject.quote((l ?: JSONObject()).toString())}),S=JSON.parse(${JSONObject.quote((ss ?: JSONObject()).toString())});" +
                "for(const k in L)localStorage.setItem(k,String(L[k]));for(const k in S)sessionStorage.setItem(k,String(S[k]))})()"
            onUi { web.evaluateJavascript(js, null) }; applied = true
        }
        return JSONObject().put("cookiesSet", cs.length()).put("storageApplied", applied)
            .put("note", if (!applied && (l != null || ss != null)) "storage skipped: tab is not on the session origin; navigate there and import again" else "")
    }
}

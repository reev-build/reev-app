// Live code: the JNI surface of backend/crates/reev-android/src/jni_glue.rs, called from ReevRuntimeService.kt
// (start, stop, state, browserAttach, browserReply, setNotifier).
package ai.reev.runtime

object ReevNative {
    /** False when libreev_android.so is missing or fails to link. The class stays loadable; external calls then throw
     *  UnsatisfiedLinkError, which the service guards (start-guard.patch), so the app degrades to the connect screen. */
    @Volatile var loaded = false
        private set
    init {
        loaded = try { System.loadLibrary("reev_android"); true }
        catch (t: Throwable) { android.util.Log.e("ReevNative", "loadLibrary(reev_android) failed: " + t.javaClass.simpleName); false }
    }
    /** cfgJson: {"filesDir","cacheDir","nativeDir","workspace","caBundle"?,"powerMode"?,"startNode"?}
     *  returns {"ok":true,"port":N,"token":"..."} or {"ok":false,"error":"..."} */
    external fun start(cfgJson: String): String
    external fun stop()
    /** {"state":"stopped|starting|ready|crashed","phase":"","detail":""} */
    external fun state(): String
    /** Attach the WebView host (null detaches): the engine calls host.handleLine(line) for each REEV_BROWSER_REQ line. */
    external fun browserAttach(host: ReevBrowserHost?)
    /** One `REEV_BROWSER_RES {...}` line from the host back to the engine. */
    external fun browserReply(line: String)
    /** Backgrounded-app notifications: l.onNotification(json) with {"kind":"approvalNeeded|runCompleted","sessionId","interactionId"?,"phase"?}. null detaches. Called on a worker thread. */
    external fun setNotifier(l: ReevNotifyListener?)
}

interface ReevNotifyListener { fun onNotification(json: String) }

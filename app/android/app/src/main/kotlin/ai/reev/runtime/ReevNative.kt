// Live code: the JNI surface of backend/crates/reev-android/src/jni_glue.rs, called from ReevRuntimeService.kt
// (start, stop, state, browserAttach, browserReply, setNotifier, answerInteraction).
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
    /** cfgJson: {"filesDir","cacheDir","nativeDir","workspace","caBundle"?,"powerMode"?,"startNode"?,"hubSecret"?}
     *  hubSecret: the Keystore-unwrapped cipher secret (ReevHubSecret.kt); when it is present Rust never reads or
     *  writes <files>/.zcode/hub-secret.
     *  returns {"ok":true,"port":N,"token":"..."} or {"ok":false,"error":"..."} */
    external fun start(cfgJson: String): String
    external fun stop()
    /** {"state":"stopped|starting|ready|crashed","phase":"","detail":""} */
    external fun state(): String
    /** Attach the WebView host (null detaches): the engine calls host.handleLine(line) for each REEV_BROWSER_REQ line. */
    external fun browserAttach(host: ReevBrowserHost?)
    /** One `REEV_BROWSER_RES {...}` line from the host back to the engine. */
    external fun browserReply(line: String)
    /** Answer one pending permission / user-input interaction with one of its own option ids:
     *  returns {"ok":true,"result":{}} or {"ok":false,"code","message"}. The only door the service has into the
     *  hub, and it is narrow on purpose - it cannot name a command. Goes through the same resolveInteraction the
     *  WebSocket uses, so an id that is not pending is refused (fault.session.interactionNotPending) rather than
     *  answering something else. */
    external fun answerInteraction(requestId: String, optionId: String): String
    /** Backgrounded-app notifications: l.onNotification(json) with {"kind":"approvalNeeded|runCompleted","sessionId","interactionId"?,"phase"?,"options"?} where options is [{optionId, kind}] for an approval - the request's own answer ids, never their labels. null detaches. Called on a worker thread. */
    external fun setNotifier(l: ReevNotifyListener?)
}

interface ReevNotifyListener { fun onNotification(json: String) }

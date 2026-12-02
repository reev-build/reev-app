// SKELETON, not compiled. Matches reev-android/src/jni_glue.rs.
package ai.reev.runtime

object ReevNative {
    init { System.loadLibrary("reev_android") }
    /** cfgJson: {"filesDir","cacheDir","nativeDir","workspace","caBundle"?,"powerMode"?,"startNode"?}
     *  returns {"ok":true,"port":N,"token":"..."} or {"ok":false,"error":"..."} */
    external fun start(cfgJson: String): String
    external fun stop()
    /** {"state":"stopped|starting|ready|crashed","phase":"","detail":""} */
    external fun state(): String
}

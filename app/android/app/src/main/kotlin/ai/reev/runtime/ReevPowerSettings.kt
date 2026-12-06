// Live code. Reads the stored power setting for the hub start config.
package ai.reev.runtime

import android.util.Log
import org.json.JSONObject
import java.io.File

/** The hub's start config takes a powerMode. Dart pushes the stored value over
 *  POST /api/mobile/power-settings as a correction, but the hub should never
 *  BOOT on a value the user did not choose: a refused POST, a token mismatch or
 *  a hub that is not up yet would otherwise leave the hub balanced while the
 *  setting says something else, with nothing reporting the disagreement.
 *
 *  The file name, the blob key and the two field names are a contract with the
 *  Dart writer, pinned by app/test/kv_prefs_contract_test.dart. If that test
 *  fails, this reader is what has to change with it - a renamed key would
 *  otherwise fall through to the balanced fallback and look like a missing
 *  file rather than a moved format.
 *
 *  This reads the same blob the Dart boot push reads - the app's kv file, key
 *  reev.settings.prefs.v2 - rather than keeping a second copy of the rules. The
 *  three accepted values match the engine's PowerMode::parse; anything else is
 *  balanced, and every fallback names the value it used and why in logcat. */
object ReevPowerSettings {
    private const val TAG = "ReevRuntime"
    private const val PREFS_FILE = "reev_prefs.json"
    private const val PREFS_KEY = "reev.settings.prefs.v2"
    private val MODES = setOf("performance", "balanced", "saver")

    fun mode(filesDir: File): String {
        val f = File(filesDir, PREFS_FILE)
        if (!f.exists()) {
            Log.i(TAG, "powerMode: no $PREFS_FILE yet, using balanced")
            return "balanced"
        }
        return try {
            val blob = JSONObject(f.readText()).optString(PREFS_KEY, "")
            if (blob.isEmpty()) {
                Log.i(TAG, "powerMode: no $PREFS_KEY entry, using balanced")
                return "balanced"
            }
            val m = JSONObject(blob).optString("powerMode", "")
            if (m in MODES) m else {
                Log.w(TAG, "powerMode: stored value '$m' is not one of $MODES, using balanced")
                "balanced"
            }
        } catch (t: Throwable) {
            Log.w(TAG, "powerMode: prefs unreadable (${t.javaClass.simpleName}), using balanced")
            "balanced"
        }
    }
}

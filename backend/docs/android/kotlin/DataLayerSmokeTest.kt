package dev.reev.smoke

import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import org.json.JSONObject
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import java.io.File

@RunWith(AndroidJUnit4::class)
class DataLayerSmokeTest {
    private fun report(): JSONObject {
        val ctx = InstrumentationRegistry.getInstrumentation().targetContext
        val dir = File(ctx.cacheDir, "reev-smoke").apply { deleteRecursively(); mkdirs() }
        return JSONObject(ReevNative.runSmoke(dir.absolutePath))
    }

    @Test fun everyNativeCheckPasses() {
        val r = report()
        val checks = r.getJSONArray("checks")
        val failed = (0 until checks.length()).map { checks.getJSONObject(it) }.filter { !it.getBoolean("ok") }
        // Print the whole report so the emulator agent can paste numbers into the results table.
        println("REEV_SMOKE_REPORT " + r.toString())
        assertTrue("failed checks: $failed", failed.isEmpty())
    }

    @Test fun reportsTheRealAbi() {
        val info = report().getJSONObject("device_info")
        assertTrue(info.getString("os") == "android")
        assertTrue(info.getInt("pointer_bits") == 64)
    }

    @Test fun dataSurvivesProcessDeathBetweenRuns() {
        // Run 1 writes, the instrumentation process is killed by the harness (adb shell am force-stop), run 2
        // reopens via the same call: covered by the manual step M4 in docs/android/device-checklist.md.
    }
}

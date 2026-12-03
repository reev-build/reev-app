package ai.reev.runtime

import java.io.File
import java.time.Instant
import java.time.ZoneId

/**
 * Publishes the device's UTC offset for the Rust scheduler (which has no tz database on purpose).
 *
 * File: <filesDir>/.zcode/tz_offset.json, rewritten atomically (tmp + rename):
 *   {"v":1,"zone":"Africa/Cairo","writtenAtMs":N,"offsetMin":120,
 *    "transitions":[{"atMs":N,"offsetMin":180}, ...up to 12 upcoming DST changes]}
 *
 * Reader rule (no tz db needed): offset at time T = offsetMin of the LAST transition with atMs <= T,
 * else the top-level offsetMin. The transition list means a DST boundary is correct even if the file
 * was written days earlier and no broadcast fired. Zone changes (travel, user setting) and clock
 * changes rewrite the file (see ReevTzOffset.register). A missing/unreadable file means "unknown":
 * the reader must refuse to schedule, not fall back to UTC.
 */
object ReevTzOffset {
    const val FILE = ".zcode/tz_offset.json"
    private const val MAX_TRANSITIONS = 12

    fun json(zone: ZoneId, nowMs: Long): String {
        val rules = zone.rules
        fun min(ms: Long) = Math.floorDiv(rules.getOffset(Instant.ofEpochMilli(ms)).totalSeconds, 60)
        val sb = StringBuilder()
        sb.append("{\"v\":1,\"zone\":\"").append(zone.id.replace("\"", "")).append("\",\"writtenAtMs\":").append(nowMs)
            .append(",\"offsetMin\":").append(min(nowMs)).append(",\"transitions\":[")
        var t = rules.nextTransition(Instant.ofEpochMilli(nowMs))
        var n = 0
        while (t != null && n < MAX_TRANSITIONS) {
            if (n > 0) sb.append(',')
            val at = t.instant.toEpochMilli()
            sb.append("{\"atMs\":").append(at).append(",\"offsetMin\":").append(Math.floorDiv(t.offsetAfter.totalSeconds, 60)).append('}')
            n++
            t = rules.nextTransition(t.instant)
        }
        return sb.append("]}").toString()
    }

    /** Rewrites the file for the CURRENT device zone. Never throws. */
    fun write(filesDir: File, nowMs: Long = System.currentTimeMillis()): Boolean = try {
        java.util.TimeZone.setDefault(null) // drop any cached default so the live system zone is read
        val f = File(filesDir, FILE)
        f.parentFile?.mkdirs()
        val tmp = File(f.parentFile, "tz_offset.json.tmp")
        tmp.writeText(json(java.util.TimeZone.getDefault().toZoneId(), nowMs))
        tmp.renameTo(f) || run { f.delete(); tmp.renameTo(f) }
    } catch (t: Throwable) { android.util.Log.w("ReevTz", "tz offset write failed: " + t.message); false }

    /** Registers a receiver that rewrites on timezone / clock / date change. Returns it for unregister. */
    fun register(ctx: android.content.Context, filesDir: File): android.content.BroadcastReceiver {
        val r = object : android.content.BroadcastReceiver() {
            override fun onReceive(c: android.content.Context?, i: android.content.Intent?) { write(filesDir) }
        }
        val f = android.content.IntentFilter().apply {
            addAction(android.content.Intent.ACTION_TIMEZONE_CHANGED)
            addAction(android.content.Intent.ACTION_TIME_CHANGED)
            addAction(android.content.Intent.ACTION_DATE_CHANGED)
        }
        ctx.registerReceiver(r, f) // system broadcasts, not exported to other apps' intents
        return r
    }
}

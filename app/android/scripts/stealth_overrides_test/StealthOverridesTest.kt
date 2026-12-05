import ai.reev.runtime.StealthOverrides

// JVM test for the native half of the stealth registry (StealthOverrides.kt).
// Compiled with kotlinc against no Android SDK on purpose: the file must stay Android-free.
// Vectors are identical to backend/crates/reev-agent-tools/src/browser/stealth.rs tests.

private var failures = 0
private var checks = 0

private fun check(name: String, cond: Boolean, detail: String = "") {
    checks++
    if (!cond) {
        failures++
        println("FAIL  $name${if (detail.isEmpty()) "" else "  ($detail)"}")
    } else {
        println("ok    $name")
    }
}

private const val WEBVIEW_13_120 =
    "Mozilla/5.0 (Linux; Android 13; SM-S918B Build/TP1A.220624.014; wv) " +
        "AppleWebKit/537.36 (KHTML, like Gecko) Version/4.0 Chrome/120.0.6099.144 Mobile Safari/537.36"
private const val CHROME_13_120 =
    "Mozilla/5.0 (Linux; Android 10; K) AppleWebKit/537.36 (KHTML, like Gecko) " +
        "Chrome/120.0.0.0 Mobile Safari/537.36"
private const val WEBVIEW_14_131 =
    "Mozilla/5.0 (Linux; Android 14; Pixel 8 Build/UQ1A.240105.002; wv) " +
        "AppleWebKit/537.36 (KHTML, like Gecko) Version/4.0 Chrome/131.0.6778.135 Mobile Safari/537.36"
private const val CHROME_14_131 =
    "Mozilla/5.0 (Linux; Android 10; K) AppleWebKit/537.36 (KHTML, like Gecko) " +
        "Chrome/131.0.0.0 Mobile Safari/537.36"

fun main() {
    check(
        "ua replaces webview tokens with chrome's reduced form (android 13 / chromium 120)",
        StealthOverrides.chromeUserAgent(WEBVIEW_13_120) == CHROME_13_120,
        StealthOverrides.chromeUserAgent(WEBVIEW_13_120) ?: "null",
    )
    check(
        "ua replaces webview tokens with chrome's reduced form (android 14 / chromium 131)",
        StealthOverrides.chromeUserAgent(WEBVIEW_14_131) == CHROME_14_131,
        StealthOverrides.chromeUserAgent(WEBVIEW_14_131) ?: "null",
    )

    val out13 = StealthOverrides.chromeUserAgent(WEBVIEW_13_120).orEmpty()
    check("ua keeps the device's real chromium major version", out13.contains("Chrome/120.0.0.0"), out13)
    check("ua carries no wv token", !out13.contains("wv"), out13)
    check("ua carries no Version/4.0", !out13.contains("Version/4.0"), out13)
    check("ua carries no build id", !out13.contains("Build/"), out13)

    val tablet = "Mozilla/5.0 (Linux; Android 14; SM-X710 Build/UP1A.231005.007; wv) " +
        "AppleWebKit/537.36 (KHTML, like Gecko) Version/4.0 Chrome/131.0.6778.135 Safari/537.36"
    val tabletOut = StealthOverrides.chromeUserAgent(tablet).orEmpty()
    check("tablet ua keeps the no-mobile form", !tabletOut.contains(" Mobile"), tabletOut)
    check("tablet ua ends with chrome's tablet tail", tabletOut.endsWith("Chrome/131.0.0.0 Safari/537.36"), tabletOut)

    check("already-chrome ua is left alone", StealthOverrides.chromeUserAgent(CHROME_13_120) == null)
    check("empty ua is left alone", StealthOverrides.chromeUserAgent("") == null)
    check("null ua is left alone", StealthOverrides.chromeUserAgent(null) == null)
    check("non-browser ua is left alone", StealthOverrides.chromeUserAgent("curl/8.0") == null)
    check(
        "a chrome token with no numeric major is left alone",
        StealthOverrides.chromeUserAgent("Mozilla/5.0 (Linux; Android 13; wv) Chrome/") == null,
    )
    check(
        "transform is idempotent (second pass is a no-op)",
        StealthOverrides.chromeUserAgent(out13) == null,
        out13,
    )

    check("ua is on by default", "ua" in StealthOverrides.enabled(null))
    check("unknown ids are dropped", StealthOverrides.enabled(listOf("ua", "no-such")) == setOf("ua"))
    check("an empty configured list means no overrides", StealthOverrides.enabled(emptyList()).isEmpty())

    println()
    println("kotlin stealth: $checks checks, $failures failed")
    if (failures != 0) kotlin.system.exitProcess(1)
}

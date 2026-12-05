package ai.reev.runtime

/**
 * Named, individually switchable anti-detection overrides - the native half.
 *
 * The registry (ids, defaults, reasons, and the list of properties we deliberately do not
 * spoof) lives in `backend/crates/reev-agent-tools/src/browser/stealth.rs`. This file owns the
 * mechanism the host needs: turning the system WebView user agent into the string Chrome
 * itself sends on Android. The ids and the transform are mirrored deliberately and both sides
 * are tested against the same vectors, because the Rust side cannot set a WebSettings value
 * and the Kotlin side cannot import a Rust constant.
 *
 * Keep this file free of Android imports: it is compiled and tested on the JVM.
 */
object StealthOverrides {
    /** Override id: the user agent string (native, `WebSettings.userAgentString`). */
    const val UA: String = "ua"

    /** Overrides that are on unless a caller turns them off. Mirrors `stealth.rs`. */
    val DEFAULT_ENABLED: List<String> = listOf(UA)

    /** The ids actually in force. Unknown ids are dropped, not an error: a setting saved by a
     *  newer build must not stop an older one from browsing. */
    fun enabled(configured: List<String>?): Set<String> {
        val known = setOf(UA)
        return (configured ?: DEFAULT_ENABLED).filter { it in known }.toSet()
    }

    /**
     * Chrome-on-Android's own user agent, derived from the WebView UA the device reports.
     *
     * Chrome reduced its Android UA in v110: model and build are gone and the Android version is
     * frozen at `10; K`, while the Chromium version stays real. So the honest Chrome UA for a
     * device running WebView 120 is `Chrome/120.0.0.0` - not a hand-written constant, and not the
     * WebView string with tokens shaved off.
     *
     * Returns null when the input is not a WebView user agent (already Chrome, empty, or
     * unrecognisable). Leaving the UA alone is the right failure: a UA we cannot derive
     * faithfully is a new tell rather than a fix.
     */
    fun chromeUserAgent(webViewUa: String?): String? {
        val ua = webViewUa?.trim().orEmpty()
        if (ua.isEmpty() || !ua.contains("Chrome/")) return null
        // Only a WebView UA is ours to rewrite: `wv` is what makes it one. An already-Chrome UA is
        // left alone so a second application cannot double-transform it.
        if (!ua.contains("; wv") && !ua.contains(";wv")) return null
        val major = chromiumMajor(ua) ?: return null
        val mobile = if (ua.contains(" Mobile ")) " Mobile" else ""
        return "Mozilla/5.0 (Linux; Android 10; K) AppleWebKit/537.36 (KHTML, like Gecko) " +
            "Chrome/$major.0.0.0$mobile Safari/537.36"
    }

    /** `Chrome/131.0.6778.135` -> `131`; null when the token is not a number. */
    private fun chromiumMajor(ua: String): String? {
        val rest = ua.split("Chrome/").getOrNull(1) ?: return null
        val major = rest.substringBefore('.')
        if (major.isEmpty() || !major.all { it.isDigit() }) return null
        return major
    }
}

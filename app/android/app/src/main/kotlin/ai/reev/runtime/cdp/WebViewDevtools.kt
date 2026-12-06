package ai.reev.runtime.cdp

import org.json.JSONArray

/**
 * Finds the WebView's DevTools server, and the page target inside it.
 *
 * Both halves are device facts rather than compile-time facts, so neither is assumed: the socket
 * name is scanned for in `/proc/net/unix` (the prefix has moved between WebView versions, and the
 * suffix carries the pid), and the target list comes from the server's own `GET /json/list`.
 */
object WebViewDevtools {
    data class Target(val id: String, val url: String)

    /** Abstract socket names the kernel currently has that look like a DevTools server. */
    fun socketNames(): List<String> = runCatching {
        java.io.File("/proc/net/unix").readLines()
            .mapNotNull { line -> line.substringAfterLast(' ', "").trim().ifEmpty { null } }
            .filter { it.contains("devtools_remote") }
            .distinct()
    }.getOrDefault(emptyList())

    /** This process's WebView socket, falling back to the only one the kernel reports. */
    fun socketName(pid: Int = android.os.Process.myPid()): String? {
        val names = socketNames()
        return names.firstOrNull { it.endsWith("_$pid") } ?: names.singleOrNull() ?: names.firstOrNull()
    }

    /**
     * The page target to attach to. A target whose URL matches the WebView's own URL wins; a single
     * page target is used as-is. With more than one WebView on the same URL this is a guess, which
     * is why the host keeps one tab per workspace and why multi-tab target mapping belongs with the
     * host's tab model rather than here.
     */
    fun targetFor(transport: CdpTransport, url: String): Target? {
        val all = targets(transport)
        return all.firstOrNull { url.isNotEmpty() && it.url == url } ?: all.singleOrNull() ?: all.firstOrNull()
    }

    /** `GET /json/list` over [transport], parsed. An unreachable or unparsable answer is an empty list. */
    fun targets(transport: CdpTransport): List<Target> {
        transport.write("GET /json/list HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n".toByteArray(Charsets.US_ASCII))
        val buf = java.io.ByteArrayOutputStream()
        val chunk = ByteArray(8192)
        try {
            while (buf.size() <= MAX_BODY) {
                val n = transport.read(chunk, 0, chunk.size)
                if (n <= 0) break
                buf.write(chunk, 0, n)
            }
        } catch (_: CdpClosed) {
            // Connection: close - the body ends when the server hangs up.
        }
        val text = buf.toString("UTF-8")
        val body = text.substringAfter("\r\n\r\n", "")
        val start = body.indexOf('[')
        if (start < 0) return emptyList()
        return runCatching {
            val arr = JSONArray(body.substring(start))
            (0 until arr.length()).mapNotNull { i ->
                val o = arr.optJSONObject(i) ?: return@mapNotNull null
                val id = o.optString("id")
                if (id.isEmpty()) null else Target(id, o.optString("url"))
            }
        }.getOrDefault(emptyList())
    }

    private const val MAX_BODY = 1 shl 20
}

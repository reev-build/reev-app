package ai.reev.runtime.cdp

/**
 * Finds the WebView's DevTools server, and the page target inside it.
 *
 * Both halves are device facts rather than compile-time facts, so neither is assumed: the socket
 * name is scanned for in `/proc/net/unix` (the prefix has moved between WebView versions, and the
 * suffix carries the pid), and the target list comes from the server's own `GET /json/list`.
 *
 * No Android SDK type is used here, on purpose: this file is in the JVM-tested set (linux-gates
 * kotlin-overrides compiles it with nothing but the JDK on the classpath), and `org.json` would
 * break that without being an `android.*` import. The little parsing it needs is the same shape as
 * [CdpEnvelope]'s: enough to read two fields, no more.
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

    /** The WebView socket for [pid], falling back to the only one the kernel reports. */
    fun socketName(pid: Int): String? {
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
    fun targets(transport: CdpTransport): List<Target> =
        elements(httpBody(transport)).mapNotNull { text ->
            val o = runCatching { CdpEnvelope.topLevel(text) }.getOrNull() ?: return@mapNotNull null
            val id = o["id"] as? String
            if (id.isNullOrEmpty()) null else Target(id, o["url"] as? String ?: "")
        }

    private fun httpBody(transport: CdpTransport): String {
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
        return buf.toString("UTF-8").substringAfter("\r\n\r\n", "")
    }

    /** The JSON array's top-level object texts, in order. Anything that is not an object is skipped. */
    private fun elements(json: String): List<String> {
        val start = json.indexOf('[')
        if (start < 0) return emptyList()
        val out = ArrayList<String>()
        var i = start + 1
        while (i < json.length) {
            when (json[i]) {
                ']' -> return out
                '{' -> {
                    val from = i
                    i = endOfObject(json, i)
                    if (i < 0) return out
                    out.add(json.substring(from, i))
                }
                else -> i++
            }
        }
        return out
    }

    /** Index just past the object starting at [from], or -1 when it never closes. */
    private fun endOfObject(json: String, from: Int): Int {
        var depth = 0
        var inString = false
        var escaped = false
        var i = from
        while (i < json.length) {
            val c = json[i]
            if (inString) {
                when {
                    escaped -> escaped = false
                    c == '\\' -> escaped = true
                    c == '"' -> inString = false
                }
            } else when (c) {
                '"' -> inString = true
                '{' -> depth++
                '}' -> {
                    depth--
                    if (depth == 0) return i + 1
                }
            }
            i++
        }
        return -1
    }

    private const val MAX_BODY = 1 shl 20
}

package ai.reev.runtime

import java.net.InetAddress

/**
 * Refuses a request whose *resolved* address is loopback or private, unless the target is on the
 * caller's allowlist.
 *
 * Why this exists: the host's `checkUrl` matches the host STRING. A public hostname that resolves
 * to 127.0.0.1 (DNS rebinding) passes it, so a browsed page could reach the hub's loopback
 * listener - the exact thing refusing loopback URLs was meant to stop. Refusing on the resolved
 * address closes that without changing what a legitimate page can reach.
 *
 * Allowlist entries are host or host:port, and they only ever narrow:
 *  - `example.com` admits that host on any port (a bare host is only valid outside the private
 *    ranges; see [parseEntry]).
 *  - `127.0.0.1:8765` admits exactly that host on exactly that port, compared as a number, so
 *    `127.0.0.1:8` cannot prefix-match 8765.
 *  - A bare `127.0.0.1` (or any bare loopback/private literal) is refused rather than read as
 *    "every port". A malformed entry is refused, never defaulted to a wildcard.
 *
 * Where it runs: `shouldInterceptRequest`, which Chromium calls on a background thread, so a
 * bounded DNS lookup is safe there. It is NOT called from `shouldOverrideUrlLoading` (UI thread);
 * a top-level navigation to a rebinding host is harmless once every subresource and fetch from it
 * is refused, and the WebSocket path cannot carry the hub's bearer token.
 *
 * Android-free on purpose: it compiles and runs on the JVM.
 */
object PrivateAddressPolicy {
    /** One parsed allowlist entry: a host, optionally pinned to one port. */
    data class Entry(val host: String, val port: Int?)

    /**
     * Parse one allowlist entry, or null when the entry is refused.
     *
     * Refused: empty host, a non-numeric or out-of-range port, a bracketed IPv6 with trailing junk,
     * and a bare loopback/private literal host. That last rule is what keeps the new shape narrower
     * than the old one: an entry of `127.0.0.1` used to admit every loopback port, and now it
     * admits nothing at all.
     */
    fun parseEntry(raw: String): Entry? {
        val s = raw.trim().lowercase()
        if (s.isEmpty()) return null
        val host: String
        var portText: String? = null
        if (s.startsWith("[")) {
            val close = s.indexOf(']')
            if (close < 0) return null
            host = s.substring(1, close)
            val rest = s.substring(close + 1)
            if (rest.isNotEmpty()) {
                if (!rest.startsWith(":")) return null
                portText = rest.substring(1)
            }
        } else if (s.contains(':')) {
            host = s.substringBefore(':')
            portText = s.substringAfter(':')
        } else {
            host = s
        }
        if (host.isEmpty()) return null
        val port: Int? = if (portText == null) null else {
            if (portText.isEmpty() || portText.any { it !in '0'..'9' }) return null
            val p = portText.toIntOrNull() ?: return null
            if (p !in 1..65535) return null
            p
        }
        if (port == null && isPrivateHostLiteral(host)) return null
        return Entry(host, port)
    }

    /** True when the host may be reached at [port] under this allowlist. */
    fun allows(host: String, port: Int, allowlist: Set<String>): Boolean {
        if (host.isEmpty()) return false
        val h = host.trim().lowercase().removeSurrounding("[", "]")
        for (raw in allowlist) {
            val e = parseEntry(raw) ?: continue
            if (e.host != h) continue
            if (e.port == null || e.port == port) return true
        }
        return false
    }

    /** Reasons a request is refused, or null when it may proceed. */
    fun refuseReason(host: String, port: Int, addresses: List<String>, allowlist: Set<String>): String? {
        if (host.isEmpty()) return "no host"
        if (allows(host, port, allowlist)) return null
        for (raw in addresses) {
            val addr = raw.substringBefore('%') // strip an IPv6 zone id
            if (isPrivate(addr)) return "resolves to private address $addr"
        }
        return null
    }

    /** True for loopback, link-local, private, CGNAT, unspecified and IPv6 unique-local. */
    fun isPrivate(addr: String): Boolean {
        val a = addr.trim().lowercase()
        if (a.isEmpty()) return true
        if (a.contains(':')) return isPrivateV6(a)
        val parts = a.split('.')
        if (parts.size != 4) return true // not an address we understand: refuse rather than guess
        val o = IntArray(4) { parts[it].toIntOrNull() ?: return true }
        if (o.any { it !in 0..255 }) return true
        return when {
            o[0] == 127 -> true                       // loopback
            o[0] == 10 -> true                        // private
            o[0] == 172 && o[1] in 16..31 -> true     // private
            o[0] == 192 && o[1] == 168 -> true        // private
            o[0] == 169 && o[1] == 254 -> true        // link-local
            o[0] == 100 && o[1] in 64..127 -> true    // CGNAT
            o[0] == 0 -> true                         // "this network"
            o[0] == 192 && o[1] == 0 && o[2] == 0 -> true
            o[0] >= 224 -> true                       // multicast + reserved
            else -> false
        }
    }

    /**
     * True when a host is written as an IP literal (or `localhost`) that is itself private. A bare
     * name such as `intranet.corp` is not judged here - its privacy is decided by resolution.
     */
    fun isPrivateHostLiteral(host: String): Boolean {
        val h = host.trim().lowercase().removeSurrounding("[", "]")
        if (h == "localhost") return true
        return isIpLiteral(h) && isPrivate(h)
    }

    private fun isIpLiteral(h: String): Boolean {
        if (h.contains(':')) return h.isNotEmpty() && h.all { it in '0'..'9' || it in 'a'..'f' || it == ':' || it == '.' }
        val parts = h.split('.')
        return parts.size == 4 && parts.all { p -> p.isNotEmpty() && p.all { it.isDigit() } && (p.toIntOrNull() ?: -1) in 0..255 }
    }

    private fun isPrivateV6(a: String): Boolean {
        val bare = a.trim('[', ']')
        if (bare == "::" || bare == "::1") return true
        // Unique-local fc00::/7, link-local fe80::/10, and IPv4-mapped ::ffff:a.b.c.d.
        if (bare.startsWith("fc") || bare.startsWith("fd")) return true
        if (bare.startsWith("fe8") || bare.startsWith("fe9") || bare.startsWith("fea") || bare.startsWith("feb")) return true
        if (bare.startsWith("::ffff:")) return isPrivate(bare.removePrefix("::ffff:"))
        return false
    }

    /**
     * Resolve a host with a bounded wait and cache the verdict, because `shouldInterceptRequest`
     * runs once per subresource and a page loads dozens.
     */
    class Resolver(
        private val ttlMs: Long = 60_000,
        private val clock: () -> Long = System::currentTimeMillis,
        private val lookup: (String) -> List<String> = { h ->
            InetAddress.getAllByName(h).map { it.hostAddress ?: "" }
        },
    ) {
        private class Entry2(val expiresAt: Long, val addresses: List<String>)
        private val cache = HashMap<String, Entry2>()

        /** Resolved addresses for [host], or null when the lookup failed. */
        fun addresses(host: String): List<String>? {
            val now = clock()
            cache[host]?.let { if (it.expiresAt > now) return it.addresses }
            val got = try {
                lookup(host)
            } catch (e: Exception) {
                return null // unresolvable: the network layer will fail it on its own
            }
            cache[host] = Entry2(now + ttlMs, got)
            return got
        }

        /**
         * Refusal reason, or null to proceed. [allowlist] comes from the host's own configuration
         * (a preview listener adds exactly one host:port entry). Membership is tested BEFORE the
         * cache and before any lookup, so an allowlisted preview request does no DNS at all; the
         * clock is the one this resolver was constructed with, so a TTL judged against two clocks
         * cannot happen by construction.
         */
        fun refuseReason(host: String, port: Int, allowlist: Set<String>): String? {
            if (PrivateAddressPolicy.allows(host, port, allowlist)) return null
            val addrs = addresses(host) ?: return null
            return PrivateAddressPolicy.refuseReason(host, port, addrs, allowlist)
        }
    }
}

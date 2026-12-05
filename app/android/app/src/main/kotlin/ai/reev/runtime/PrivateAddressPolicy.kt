package ai.reev.runtime

import java.net.InetAddress

/**
 * Refuses a request whose *resolved* address is loopback or private, unless the host is on the
 * caller's allowlist.
 *
 * Why this exists: the host's `checkUrl` matches the host STRING. A public hostname that resolves
 * to 127.0.0.1 (DNS rebinding) passes it, so a browsed page could reach the hub's loopback
 * listener - the exact thing refusing loopback URLs was meant to stop. Refusing on the resolved
 * address closes that without changing what a legitimate page can reach.
 *
 * Where it runs: `shouldInterceptRequest`, which Chromium calls on a background thread, so a
 * bounded DNS lookup is safe there. It is NOT called from `shouldOverrideUrlLoading` (UI thread);
 * a top-level navigation to a rebinding host is harmless once every subresource and fetch from it
 * is refused, and the WebSocket path cannot carry the hub's bearer token.
 *
 * Android-free on purpose: it compiles and runs on the JVM.
 */
object PrivateAddressPolicy {
    /** Reasons a request is refused, or null when it may proceed. */
    fun refuseReason(host: String, addresses: List<String>, allowlist: Set<String>): String? {
        if (host.isEmpty()) return "no host"
        if (allowlist.contains(host.lowercase())) return null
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
        private class Entry(val expiresAt: Long, val addresses: List<String>)
        private val cache = HashMap<String, Entry>()

        /** Resolved addresses for [host], or null when the lookup failed. */
        fun addresses(host: String): List<String>? {
            val now = clock()
            cache[host]?.let { if (it.expiresAt > now) return it.addresses }
            val got = try {
                lookup(host)
            } catch (e: Exception) {
                return null // unresolvable: the network layer will fail it on its own
            }
            cache[host] = Entry(now + ttlMs, got)
            return got
        }

        /**
         * Refusal reason, or null to proceed. [allowlist] is exact-match on the host and comes
         * from the host's own configuration (a preview listener will add exactly one entry); the
         * clock is the one this resolver was constructed with, so a TTL judged against two clocks
         * cannot happen by construction.
         */
        fun refuseReason(host: String, allowlist: Set<String>): String? {
            if (allowlist.contains(host.lowercase())) return null
            val addrs = addresses(host) ?: return null
            return PrivateAddressPolicy.refuseReason(host, addrs, allowlist)
        }
    }
}

import ai.reev.runtime.PrivateAddressPolicy

// JVM test for the DNS-rebinding refusal and its port-scoped allowlist (PrivateAddressPolicy.kt).
// Android-free by design. The allowlist rules under test: entries narrow, never broaden; ports
// compare as numbers; a malformed entry is refused rather than defaulted to a wildcard.

private var failures = 0
private var checks = 0

private fun check(name: String, cond: Boolean, detail: String = "") {
    checks++
    if (!cond) { failures++; println("FAIL  $name${if (detail.isEmpty()) "" else "  ($detail)"}") }
    else println("ok    $name")
}

fun main() {
    val p = PrivateAddressPolicy
    // The hole this closes: a public name resolving to loopback.
    check("rebinding host refused", p.refuseReason("evil.example", 443, listOf("127.0.0.1"), emptySet()) != null)
    check("rebinding host refused via 0.0.0.0", p.refuseReason("evil.example", 443, listOf("0.0.0.0"), emptySet()) != null)
    check("rebinding host refused via private 10/8", p.refuseReason("evil.example", 443, listOf("10.1.2.3"), emptySet()) != null)
    check("rebinding host refused via CGNAT", p.refuseReason("evil.example", 443, listOf("100.64.0.1"), emptySet()) != null)
    check("rebinding host refused via IPv6 loopback", p.refuseReason("evil.example", 443, listOf("::1"), emptySet()) != null)
    check("rebinding host refused via IPv4-mapped v6", p.refuseReason("evil.example", 443, listOf("::ffff:127.0.0.1"), emptySet()) != null)
    check("rebinding host refused via link-local v6", p.refuseReason("evil.example", 443, listOf("fe80::1"), emptySet()) != null)
    check("rebinding host refused via unique-local v6", p.refuseReason("evil.example", 443, listOf("fd00::1"), emptySet()) != null)
    check("public address allowed", p.refuseReason("example.com", 443, listOf("93.184.216.34"), emptySet()) == null)
    check("public address beside a private one still refused", p.refuseReason("example.com", 443, listOf("93.184.216.34", "127.0.0.1"), emptySet()) != null)
    check("empty host refused", p.refuseReason("", 443, listOf("93.184.216.34"), emptySet()) != null)
    check("garbage address refused", p.refuseReason("x", 443, listOf("not-an-ip"), emptySet()) != null)
    check("empty address list allowed (nothing to judge)", p.refuseReason("example.com", 443, emptyList(), emptySet()) == null)

    // ---- The port-scoped allowlist: the new boundary ----
    // A bare private literal is refused, so it cannot mean "every port" any more.
    check("bare 127.0.0.1 entry is refused", p.parseEntry("127.0.0.1") == null)
    check("bare 127.0.0.1 entry admits nothing", !p.allows("127.0.0.1", 8765, setOf("127.0.0.1")))
    check("bare localhost entry is refused", p.parseEntry("localhost") == null)
    check("bare ::1 entry is refused", p.parseEntry("[::1]") == null)
    check("bare 10/8 literal entry is refused", p.parseEntry("10.1.2.3") == null)
    // A bare public host keeps working, on any port.
    check("bare public host parses", p.parseEntry("example.com") == PrivateAddressPolicy.Entry("example.com", null))
    check("bare public host admits any port", p.allows("example.com", 8080, setOf("example.com")))

    // Exact port, compared as a number.
    val preview = setOf("127.0.0.1:8765")
    check("allowlisted port admitted", p.allows("127.0.0.1", 8765, preview))
    check("neighbouring port refused", !p.allows("127.0.0.1", 8766, preview))
    check("entry :8 admits exactly port 8", p.allows("127.0.0.1", 8, setOf("127.0.0.1:8")))
    check("longer port does not match", !p.allows("127.0.0.1", 87650, preview))
    check(":8 entry does not match 8080", !p.allows("127.0.0.1", 8080, setOf("127.0.0.1:8")))
    check("same port, different host refused", !p.allows("127.0.0.2", 8765, preview))
    check("host match is case-insensitive", p.allows("127.0.0.1", 8765, setOf("127.0.0.1:8765")))
    // Pinned public host.
    check("pinned public port admitted", p.allows("example.com", 8443, setOf("example.com:8443")))
    check("pinned public host other port refused", !p.allows("example.com", 443, setOf("example.com:8443")))
    // IPv6 with brackets.
    check("bracketed ipv6 with port parses", p.parseEntry("[::1]:9000") == PrivateAddressPolicy.Entry("::1", 9000))
    check("bracketed ipv6 with port admits that port", p.allows("::1", 9000, setOf("[::1]:9000")))
    check("bracketed ipv6 with port refuses another", !p.allows("::1", 9001, setOf("[::1]:9000")))
    // Malformed entries are refused, never defaulted.
    for (bad in listOf("127.0.0.1:0", "127.0.0.1:70000", "127.0.0.1:abc", "127.0.0.1:", "127.0.0.1:-1",
                       "example.com:65536", "example.com:80:90", "", "   ", "[::1", "[::1]junk", ":8765")) {
        check("malformed entry refused: '$bad'", p.parseEntry(bad) == null)
    }
    check("malformed entry admits nothing", !p.allows("127.0.0.1", 8765, setOf("127.0.0.1:87x5")))

    // The allowlist wins over resolution, and only for the pinned port.
    check("allowlisted preview port admitted despite loopback address",
        p.refuseReason("127.0.0.1", 8765, listOf("127.0.0.1"), preview) == null)
    check("other loopback port still refused with the same allowlist",
        p.refuseReason("127.0.0.1", 8766, listOf("127.0.0.1"), preview) != null)
    check("rebinding host refused even with a preview allowlist",
        p.refuseReason("evil.example", 8765, listOf("127.0.0.1"), preview) != null)

    // ---- Resolver: cache, clock, and the ordering that keeps the preview DNS-free ----
    var lookups = 0
    var fakeNow = 0L
    val r = PrivateAddressPolicy.Resolver(ttlMs = 1000, clock = { fakeNow }) { h ->
        lookups++; if (h == "boom.example") throw java.net.UnknownHostException(h) else listOf("127.0.0.1")
    }
    check("resolver refuses a rebinding host", r.refuseReason("evil.example", 443, emptySet()) != null)
    fakeNow = 500
    r.refuseReason("evil.example", 443, emptySet())
    check("resolver caches within the ttl", lookups == 1, "lookups=$lookups")
    fakeNow = 2000
    r.refuseReason("evil.example", 443, emptySet())
    check("resolver re-resolves after the ttl", lookups == 2, "lookups=$lookups")
    check("resolver fails open on UnknownHost", r.refuseReason("boom.example", 443, emptySet()) == null)

    val before = lookups
    check("allowlisted preview port admitted by the resolver", r.refuseReason("127.0.0.1", 8765, preview) == null)
    check("allowlisted preview port does zero DNS", lookups == before, "lookups=$lookups")
    check("a non-allowlisted loopback port is still refused", r.refuseReason("127.0.0.1", 8766, preview) != null)
    check("a different host is still refused", r.refuseReason("evil.example", 443, preview) != null)

    // Live lookups on this JVM, to prove the wiring sees what the platform sees.
    val live = PrivateAddressPolicy.Resolver()
    check("live: localhost resolves private", live.refuseReason("localhost", 443, emptySet()) != null)
    check("live: 127.0.0.1 resolves private", live.refuseReason("127.0.0.1", 8765, emptySet()) != null)
    check("live: 127.0.0.1 on an allowlisted port passes", live.refuseReason("127.0.0.1", 8765, preview) == null)

    println()
    println("private-address policy: $checks checks, $failures failed")
    if (failures != 0) kotlin.system.exitProcess(1)
}

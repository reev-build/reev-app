import ai.reev.runtime.PrivateAddressPolicy

// JVM test for the DNS-rebinding refusal (PrivateAddressPolicy.kt). Android-free by design.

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
    check("rebinding host refused", p.refuseReason("evil.example", listOf("127.0.0.1"), emptySet()) != null)
    check("rebinding host refused via 0.0.0.0", p.refuseReason("evil.example", listOf("0.0.0.0"), emptySet()) != null)
    check("rebinding host refused via private 10/8", p.refuseReason("evil.example", listOf("10.1.2.3"), emptySet()) != null)
    check("rebinding host refused via CGNAT", p.refuseReason("evil.example", listOf("100.64.0.1"), emptySet()) != null)
    check("rebinding host refused via IPv6 loopback", p.refuseReason("evil.example", listOf("::1"), emptySet()) != null)
    check("rebinding host refused via IPv4-mapped v6", p.refuseReason("evil.example", listOf("::ffff:127.0.0.1"), emptySet()) != null)
    check("rebinding host refused via link-local v6", p.refuseReason("evil.example", listOf("fe80::1"), emptySet()) != null)
    check("rebinding host refused via unique-local v6", p.refuseReason("evil.example", listOf("fd00::1"), emptySet()) != null)
    // A public address is not blocked: this must not become a second loopback-style hole in the
    // other direction.
    check("public address allowed", p.refuseReason("example.com", listOf("93.184.216.34"), emptySet()) == null)
    check("public address allowed even with a private one beside it? no", p.refuseReason("example.com", listOf("93.184.216.34", "127.0.0.1"), emptySet()) != null)
    // Allowlist is exact-match on the host and wins.
    check("allowlisted host with loopback address is allowed", p.refuseReason("127.0.0.1", listOf("127.0.0.1"), setOf("127.0.0.1")) == null)
    check("allowlist is case-insensitive", p.refuseReason("LocalHost", listOf("127.0.0.1"), setOf("localhost")) == null)
    check("allowlist does not cover a different host", p.refuseReason("other.example", listOf("127.0.0.1"), setOf("localhost")) != null)
    // Degenerate input never opens the door.
    check("empty host refused", p.refuseReason("", listOf("93.184.216.34"), emptySet()) != null)
    check("garbage address refused", p.refuseReason("x", listOf("not-an-ip"), emptySet()) != null)
    check("empty address list allowed (nothing to judge)", p.refuseReason("example.com", emptyList(), emptySet()) == null)

    // The resolver: caches, and fails open only when the lookup itself failed (the network layer
    // will then fail the request anyway). The clock is the resolver's own, so a TTL cannot be
    // judged against two different clocks.
    var lookups = 0
    var fakeNow = 0L
    val r = PrivateAddressPolicy.Resolver(ttlMs = 1000, clock = { fakeNow }) { h ->
        lookups++; if (h == "boom.example") throw java.net.UnknownHostException(h) else listOf("127.0.0.1")
    }
    check("resolver refuses a rebinding host", r.refuseReason("evil.example", emptySet()) != null)
    fakeNow = 500
    r.refuseReason("evil.example", emptySet())
    check("resolver caches within the ttl", lookups == 1, "lookups=$lookups")
    fakeNow = 2000
    r.refuseReason("evil.example", emptySet())
    check("resolver re-resolves after the ttl", lookups == 2, "lookups=$lookups")
    check("resolver fails open on UnknownHost", r.refuseReason("boom.example", emptySet()) == null)
    val allow = setOf("127.0.0.1")
    check("allowlisted host is admitted by the resolver", r.refuseReason("127.0.0.1", allow) == null)
    check("a different host is still refused", r.refuseReason("evil.example", allow) != null)

    // Live lookups on this JVM, to prove the wiring sees what the platform sees.
    val live = PrivateAddressPolicy.Resolver()
    check("live: localhost resolves private", live.refuseReason("localhost", emptySet()) != null)
    check("live: 127.0.0.1 resolves private", live.refuseReason("127.0.0.1", emptySet()) != null)

    println()
    println("private-address policy: $checks checks, $failures failed")
    if (failures != 0) kotlin.system.exitProcess(1)
}

import ai.reev.runtime.BrowserCapability
import ai.reev.runtime.BrowserDecision
import ai.reev.runtime.BrowserOutcome
import ai.reev.runtime.BrowserPermissionStore

// JVM test for the browser permission store: what a user's answer means, what the platform's own
// refusal means, and what survives a save/load. No Android here - the store has no Android imports,
// and the platform limits are passed in as facts rather than reached for.

private var failures = 0
private var checks = 0

private fun check(name: String, cond: Boolean, detail: String = "") {
    checks++
    if (!cond) { failures++; println("FAIL  $name${if (detail.isEmpty()) "" else "  ($detail)"}") }
    else println("ok    $name")
}

private fun checkThrows(name: String, expected: Class<out Throwable>, body: () -> Unit) {
    try {
        body(); check(name, false, "no exception")
    } catch (e: Throwable) {
        check(name, expected.isInstance(e), "got ${e::class.simpleName}: ${e.message}")
    }
}

fun main() {
    // ---- unasked, allowed, denied ---------------------------------------------------------------
    run {
        val s = BrowserPermissionStore()
        check("an unasked origin needs the user", s.outcome("https://example.com", BrowserCapability.Camera) == BrowserOutcome.NeedsUser)
        check("and reads as Ask", s.decision("https://example.com", BrowserCapability.Camera) == BrowserDecision.Ask)
        s.remember("https://example.com", BrowserCapability.Camera, BrowserDecision.Allow)
        check("a stored allow grants", s.outcome("https://example.com", BrowserCapability.Camera) == BrowserOutcome.Granted)
        s.remember("https://example.com", BrowserCapability.Microphone, BrowserDecision.Deny)
        check("a stored deny denies without asking", s.outcome("https://example.com", BrowserCapability.Microphone) == BrowserOutcome.DeniedByUser)
        check("one capability's answer is not another's", s.outcome("https://example.com", BrowserCapability.Geolocation) == BrowserOutcome.NeedsUser)
    }

    // ---- the platform's refusal outranks the user's answer --------------------------------------
    run {
        val s = BrowserPermissionStore()
        s.remember("https://example.com", BrowserCapability.Geolocation, BrowserDecision.Allow)
        // ReevBrowserHost.kt:158 sets setGeolocationEnabled(false): no prompt, no grant, ever.
        val o = s.outcome("https://example.com", BrowserCapability.Geolocation, platformCanGrant = false, refusalReason = "geolocation is disabled on this WebView")
        check("a stored allow cannot outrank the platform", o is BrowserOutcome.RefusedByPlatform, "$o")
        check("and the reason names the mechanism", (o as BrowserOutcome.RefusedByPlatform).reason.contains("geolocation"))
        // onPermissionRequest is not implemented (ReevBrowserHost.kt:602): camera and mic are refused first.
        check("camera is refused by the platform before the user is asked", s.outcome("https://example.com", BrowserCapability.Camera, platformCanGrant = false) is BrowserOutcome.RefusedByPlatform)
        check("so is the microphone", s.outcome("https://example.com", BrowserCapability.Microphone, platformCanGrant = false) is BrowserOutcome.RefusedByPlatform)
    }

    // ---- asking forgets ------------------------------------------------------------------------
    run {
        val s = BrowserPermissionStore()
        s.remember("https://a.test", BrowserCapability.Camera, BrowserDecision.Allow)
        check("one entry", s.size() == 1)
        s.remember("https://a.test", BrowserCapability.Camera, BrowserDecision.Ask)
        check("an ask answer forgets the entry rather than storing it", s.size() == 0, "${s.size()}")
        check("and the origin needs the user again", s.outcome("https://a.test", BrowserCapability.Camera) == BrowserOutcome.NeedsUser)
        check("forgetting an unknown origin removes nothing", s.forget("https://b.test") == 0)
        s.remember("https://a.test", BrowserCapability.Camera, BrowserDecision.Deny)
        s.remember("https://a.test", BrowserCapability.Microphone, BrowserDecision.Allow)
        check("forget removes every capability of the origin", s.forget("https://a.test") == 2, "${s.size()}")
    }

    // ---- origins -------------------------------------------------------------------------------
    run {
        check("case and path fold into one origin", BrowserPermissionStore.normalizeOrigin("HTTPS://Example.COM/Some/Path?q=1") == "https://example.com")
        check("a trailing slash is the same origin", BrowserPermissionStore.normalizeOrigin("https://example.com/") == "https://example.com")
        check("the default port is dropped", BrowserPermissionStore.normalizeOrigin("https://example.com:443") == "https://example.com")
        check("a non-default port is kept", BrowserPermissionStore.normalizeOrigin("http://example.com:8080/x") == "http://example.com:8080")
        checkThrows("a blank origin is refused", IllegalArgumentException::class.java) { BrowserPermissionStore.normalizeOrigin("  ") }
        checkThrows("an origin with no scheme is refused", IllegalArgumentException::class.java) { BrowserPermissionStore.normalizeOrigin("example.com") }
        checkThrows("a non-http scheme is refused", IllegalArgumentException::class.java) { BrowserPermissionStore.normalizeOrigin("file:///etc/passwd") }
        val s = BrowserPermissionStore()
        s.remember("https://example.com/a", BrowserCapability.Camera, BrowserDecision.Allow)
        check("a second page on the host inherits the answer", s.outcome("https://example.com/b", BrowserCapability.Camera) == BrowserOutcome.Granted)
    }

    // ---- persistence ---------------------------------------------------------------------------
    run {
        val s = BrowserPermissionStore()
        s.remember("https://b.test", BrowserCapability.Microphone, BrowserDecision.Deny)
        s.remember("https://a.test", BrowserCapability.Camera, BrowserDecision.Allow)
        val text = s.save()
        check("saved in a stable order", text == "https://a.test\tcamera\tallow\nhttps://b.test\tmicrophone\tdeny", text.replace("\t", "\\t").replace("\n", "\\n"))
        val back = BrowserPermissionStore.load(text)
        check("a round trip keeps the allow", back.outcome("https://a.test", BrowserCapability.Camera) == BrowserOutcome.Granted)
        check("and the deny", back.outcome("https://b.test", BrowserCapability.Microphone) == BrowserOutcome.DeniedByUser)
        check("and nothing else", back.size() == 2)
        check("an empty blob is an empty store", BrowserPermissionStore.load("").size() == 0)
        check("blank lines are skipped", BrowserPermissionStore.load("\n\nhttps://a.test\tcamera\tallow\n\n").size() == 1)
        checkThrows("an unreadable line is an error, not a skip", IllegalArgumentException::class.java) { BrowserPermissionStore.load("https://a.test\tcamera") }
        checkThrows("an unknown capability is an error", IllegalArgumentException::class.java) { BrowserPermissionStore.load("https://a.test\tnotifications\tallow") }
        checkThrows("an unknown decision is an error", IllegalArgumentException::class.java) { BrowserPermissionStore.load("https://a.test\tcamera\tmaybe") }
    }

    // ---- the file on disk ----------------------------------------------------------------------
    run {
        val dir = java.nio.file.Files.createTempDirectory("perm-store").toFile()
        val f = java.io.File(dir, "browser-permissions.txt")
        check("a missing file is a first run, not an error", BrowserPermissionStore.loadFrom(f).size() == 0)
        val s = BrowserPermissionStore()
        s.remember("https://a.test", BrowserCapability.Camera, BrowserDecision.Allow)
        s.saveTo(f)
        check("saved", f.isFile)
        check("no temp file is left behind", dir.listFiles()!!.none { it.name.endsWith(".tmp") }, dir.list()!!.joinToString())
        val back = BrowserPermissionStore.loadFrom(f)
        check("and it reads back", back.outcome("https://a.test", BrowserCapability.Camera) == BrowserOutcome.Granted)
        f.writeText("https://a.test\tcamera\tallow\nnot a real line\n")
        val thrown = try { BrowserPermissionStore.loadFrom(f); null } catch (e: IllegalArgumentException) { e }
        check("a corrupt file throws rather than reading as empty", thrown != null, "$thrown")
        check("and the message names the file", thrown?.message?.contains("browser-permissions.txt") == true, thrown?.message ?: "")
        checkThrows("a directory is not a store", java.io.IOException::class.java) { BrowserPermissionStore.loadFrom(dir) }
    }

    println(if (failures == 0) "all $checks checks passed" else "$failures of $checks checks FAILED")
    if (failures != 0) kotlin.system.exitProcess(1)
}

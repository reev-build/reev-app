package ai.reev.runtime

// The browser's permission answers, and what the platform can actually do with them.
//
// Three capabilities, each named with the Android API that grants or refuses it, because an id is
// only honest if there is a mechanism behind it that can say yes or no:
//
//   geolocation  android.webkit.GeolocationPermissions.Callback.invoke(origin, allow, retain),
//                reached from WebChromeClient.onGeolocationPermissionsShowPrompt.
//   camera       android.webkit.PermissionRequest.RESOURCE_VIDEO_CAPTURE, granted or denied by
//                PermissionRequest.grant/deny inside WebChromeClient.onPermissionRequest.
//   microphone   android.webkit.PermissionRequest.RESOURCE_AUDIO_CAPTURE, same call.
//
// The platform can refuse independently of the user's choice, and that is the case this file exists
// to keep visible. Geolocation is wired now (ReevBrowserHost: the WebView setting follows the
// manifest, and the app's own grant is asked for before the page is answered), so its refusal is
// named by the caller when the build declares no location permission. Camera and microphone are
// still refused before a user is asked: onPermissionRequest is not implemented in the host. A store
// that returned "allowed" there would be telling the page something untrue.
//
// No Android imports: this is decided and tested on the JVM.

/** A capability the browser can ask for, and the API that answers it. */
enum class BrowserCapability(val id: String, val platformApi: String) {
    Geolocation("geolocation", "GeolocationPermissions.Callback.invoke(origin, allow, retain)"),
    Camera("camera", "PermissionRequest.RESOURCE_VIDEO_CAPTURE (PermissionRequest.grant/deny)"),
    Microphone("microphone", "PermissionRequest.RESOURCE_AUDIO_CAPTURE (PermissionRequest.grant/deny)");

    companion object {
        fun byId(id: String): BrowserCapability? = entries.firstOrNull { it.id == id }
    }
}

/** What the user has said about one origin and one capability. */
enum class BrowserDecision(val wire: String) {
    /** Never asked, or the answer was forgotten: the host must prompt. */
    Ask("ask"),
    Allow("allow"),
    Deny("deny");

    companion object {
        fun byWire(w: String): BrowserDecision? = entries.firstOrNull { it.wire == w }
    }
}

/**
 * What the host should actually do, which is not the same question as what the user said.
 */
sealed class BrowserOutcome {
    /** Grant the request: the user allowed it and the platform can honour it. */
    object Granted : BrowserOutcome()

    /** Deny without asking: the user already said no for this origin. */
    object DeniedByUser : BrowserOutcome()

    /** Ask the user: no decision is stored for this origin and capability. */
    object NeedsUser : BrowserOutcome()

    /**
     * Refuse no matter what the user said, because the platform cannot grant it. [reason] names the
     * mechanism, so a caller can log it instead of reporting a permission failure that was never a
     * user's fault. A stored Allow does not override this: the page gets nothing either way, and
     * pretending otherwise is the silent wrongness this type exists to stop.
     */
    data class RefusedByPlatform(val reason: String) : BrowserOutcome()
}

/**
 * Per-origin permission decisions, persisted by the host as a small text blob.
 *
 * The format is one entry per line: `origin<TAB>capability<TAB>decision`. Lines that do not parse
 * are refused by [load] rather than skipped: a store that quietly drops an unreadable entry turns a
 * remembered "deny" into a fresh prompt, or worse, a remembered "allow" into silence.
 */
class BrowserPermissionStore private constructor(
    private val decisions: MutableMap<Pair<String, BrowserCapability>, BrowserDecision>,
) {
    constructor() : this(LinkedHashMap())

    /** What the user has said about [origin] and [capability]. Unasked reads as [BrowserDecision.Ask]. */
    fun decision(origin: String, capability: BrowserCapability): BrowserDecision =
        decisions[normalizeOrigin(origin) to capability] ?: BrowserDecision.Ask

    /**
     * Record an answer. [BrowserDecision.Ask] forgets the entry: "never asked" and "asked and
     * answered ask" are the same state, and keeping a row for it would grow the file forever.
     */
    fun remember(origin: String, capability: BrowserCapability, decision: BrowserDecision) {
        val key = normalizeOrigin(origin) to capability
        if (decision == BrowserDecision.Ask) decisions.remove(key) else decisions[key] = decision
    }

    /** Forget every answer for [origin], all capabilities. Returns how many entries went. */
    fun forget(origin: String): Int {
        val o = normalizeOrigin(origin)
        val before = decisions.size
        decisions.keys.removeAll { it.first == o }
        return before - decisions.size
    }

    fun clear() = decisions.clear()

    fun size(): Int = decisions.size

    /**
     * The answer the host should act on, with the platform's own limits applied first.
     *
     * [platformCanGrant] is false for a capability the platform refuses regardless of the user, with
     * the reason named. It is checked before the stored decision, because a stored Allow for a
     * capability the platform will not grant is not a grant.
     */
    fun outcome(
        origin: String,
        capability: BrowserCapability,
        platformCanGrant: Boolean = true,
        refusalReason: String = "${capability.platformApi} is not wired on this build",
    ): BrowserOutcome {
        if (!platformCanGrant) return BrowserOutcome.RefusedByPlatform(refusalReason)
        return when (decision(origin, capability)) {
            BrowserDecision.Allow -> BrowserOutcome.Granted
            BrowserDecision.Deny -> BrowserOutcome.DeniedByUser
            BrowserDecision.Ask -> BrowserOutcome.NeedsUser
        }
    }

    /** The text the host persists. Sorted, so the same answers always write the same bytes. */
    fun save(): String = decisions.entries
        .sortedWith(compareBy({ it.key.first }, { it.key.second.id }))
        .joinToString("\n") { (k, v) -> "${k.first}\t${k.second.id}\t${v.wire}" }

    /**
     * Write the answers to [file].
     *
     * Written beside the target and renamed over it, so a process that dies mid-write leaves the
     * previous file intact rather than a truncated one that reads as "no answers remembered".
     */
    fun saveTo(file: java.io.File) {
        val dir = file.absoluteFile.parentFile ?: throw IllegalArgumentException("no parent directory for $file")
        if (!dir.isDirectory && !dir.mkdirs()) throw java.io.IOException("cannot create $dir")
        val tmp = java.io.File(dir, file.name + ".tmp")
        tmp.writeText(save())
        if (!tmp.renameTo(file)) {
            // A rename that fails would leave the new answers in a file nothing reads.
            val kept = tmp.delete()
            throw java.io.IOException("cannot replace $file (temp file ${if (kept) "removed" else "left at $tmp"})")
        }
    }

    companion object {
        /**
         * Read what [save] wrote. An unreadable line is an error, not a skip; an unknown capability
         * id is an error too, because a store that forgets a capability silently is how a "deny"
         * turns into a prompt.
         */
        /**
         * Read the answers written by [saveTo].
         *
         * A missing file is a first run and reads as an empty store. Everything else throws, and the
         * message names the file: an unreadable or corrupt store that came back empty would turn
         * every remembered deny into a fresh prompt, which looks like a bug in the prompt.
         */
        fun loadFrom(file: java.io.File): BrowserPermissionStore {
            if (!file.exists()) return BrowserPermissionStore()
            if (!file.isFile) throw java.io.IOException("permission store $file is not a file")
            val text = try {
                file.readText()
            } catch (e: java.io.IOException) {
                throw java.io.IOException("cannot read permission store $file: ${e.message}", e)
            }
            try {
                return load(text)
            } catch (e: IllegalArgumentException) {
                throw IllegalArgumentException("permission store $file is corrupt: ${e.message}", e)
            }
        }

        fun load(text: String): BrowserPermissionStore {
            val m = LinkedHashMap<Pair<String, BrowserCapability>, BrowserDecision>()
            for ((i, line) in text.split("\n").withIndex()) {
                if (line.isBlank()) continue
                val parts = line.split("\t")
                if (parts.size != 3) throw IllegalArgumentException("permission store line ${i + 1}: expected 3 fields, got ${parts.size}")
                val origin = normalizeOrigin(parts[0])
                val cap = BrowserCapability.byId(parts[1]) ?: throw IllegalArgumentException("permission store line ${i + 1}: unknown capability '${parts[1]}'")
                val d = BrowserDecision.byWire(parts[2]) ?: throw IllegalArgumentException("permission store line ${i + 1}: unknown decision '${parts[2]}'")
                if (d == BrowserDecision.Ask) continue
                m[origin to cap] = d
            }
            return BrowserPermissionStore(m)
        }

        /**
         * The origin an answer is keyed by: scheme and host, lowercased, no path, no trailing slash,
         * default ports dropped. Two pages on one host share one answer, which is what a permission
         * prompt is about; a path would make every page its own prompt.
         */
        fun normalizeOrigin(origin: String): String {
            val t = origin.trim()
            if (t.isEmpty()) throw IllegalArgumentException("empty origin")
            val schemeEnd = t.indexOf("://")
            if (schemeEnd <= 0) throw IllegalArgumentException("origin '$origin' has no scheme")
            val scheme = t.substring(0, schemeEnd).lowercase()
            if (scheme != "http" && scheme != "https") throw IllegalArgumentException("origin '$origin' is not http(s)")
            var rest = t.substring(schemeEnd + 3)
            rest = rest.substringBefore('/').substringBefore('?').substringBefore('#')
            val host = rest.substringBefore(':').lowercase()
            val port = rest.substringAfter(':', "")
            if (host.isEmpty()) throw IllegalArgumentException("origin '$origin' has no host")
            val keepPort = port.isNotEmpty() && !((scheme == "http" && port == "80") || (scheme == "https" && port == "443"))
            return if (keepPort) "$scheme://$host:$port" else "$scheme://$host"
        }
    }
}

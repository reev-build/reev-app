package ai.reev.runtime

// The prompt channel's logic, with no Android in it.
//
// A page asks the browser for geolocation, camera or microphone. The store already knows what the
// user said and what the platform can do; this turns that into the one instruction the host acts on:
// grant, deny, refuse because the platform will not, or show a prompt and wait. The host's job is
// then only to show a dialog and hand the answer back, which is the part that needs a device and
// cannot be decided here.

/**
 * The origin a page's request is about, or null when WebView handed over nothing that is one.
 *
 * The host's callbacks come straight from WebView, which passes an empty string for a document with
 * no origin and the four characters `null` for an opaque one (a data: or srcdoc frame). Neither is
 * an origin, and both reach [BrowserPermissionStore.normalizeOrigin], which throws: inside the
 * WebView callback that throw has nowhere to go and the page's request is never answered at all.
 * The guard lives here, next to the normalization it protects, so the JVM harness can hold it.
 */
fun browserOriginOrNull(origin: String?): String? {
    val o = origin?.trim().orEmpty()
    return if (o.isEmpty() || o == "null") null else o
}

/**
 * The words one permission dialog shows, read from res/values/strings.xml by the caller.
 *
 * The host cannot read them itself: it typechecks with android.jar and no generated R class, and the
 * tree's rule is that no user-visible string is a literal in Kotlin. So the text arrives as text,
 * and [message] keeps its one placeholder, which the host fills with the origin.
 */
data class BrowserPromptStrings(val title: String, val message: String, val allow: String, val deny: String)

/** A question the host must put to the user. [id] is what the answer comes back with. */
data class BrowserPermissionPrompt(val id: String, val origin: String, val capability: BrowserCapability)

/** What the host does with one request from a page. */
sealed class BrowserPromptResult {
    /** Grant the page's request now. */
    object Granted : BrowserPromptResult()

    /** Refuse the page's request now. */
    object Denied : BrowserPromptResult()

    /** Show [prompt] and call [BrowserPermissionPrompter.answer] with the user's choice. */
    data class Show(val prompt: BrowserPermissionPrompt) : BrowserPromptResult()

    /** Refuse, and no prompt: the platform cannot grant this whatever the user says. */
    data class RefusedByPlatform(val reason: String) : BrowserPromptResult()
}

/**
 * Turns a page's request into a host instruction, keeping at most one prompt open per origin and
 * capability.
 *
 * One open prompt, not one per request: a page that asks twice while the dialog is up must not stack
 * a second dialog on top of the first, or the user answers a question twice and the second answer
 * silently wins.
 */
class BrowserPermissionPrompter(
    private val store: BrowserPermissionStore,
    private val newId: () -> String = sequentialIds(),
) {
    private val pending = LinkedHashMap<String, BrowserPermissionPrompt>()

    /**
     * The instruction for a page's request.
     *
     * The platform's refusal is checked before the store's answer, by the store itself, so a stored
     * allow on a host that never prompts cannot come back as a grant.
     */
    fun request(
        origin: String,
        capability: BrowserCapability,
        platformCanGrant: Boolean = true,
        refusalReason: String = "${capability.platformApi} is not wired on this build",
    ): BrowserPromptResult {
        val o = BrowserPermissionStore.normalizeOrigin(origin)
        return when (val out = store.outcome(o, capability, platformCanGrant, refusalReason)) {
            is BrowserOutcome.RefusedByPlatform -> BrowserPromptResult.RefusedByPlatform(out.reason)
            BrowserOutcome.Granted -> BrowserPromptResult.Granted
            BrowserOutcome.DeniedByUser -> BrowserPromptResult.Denied
            BrowserOutcome.NeedsUser -> {
                val open = pending.values.firstOrNull { it.origin == o && it.capability == capability }
                if (open != null) {
                    BrowserPromptResult.Show(open)
                } else {
                    val p = BrowserPermissionPrompt(newId(), o, capability)
                    pending[p.id] = p
                    BrowserPromptResult.Show(p)
                }
            }
        }
    }

    /** The prompts a host is showing right now, oldest first. */
    fun pendingPrompts(): List<BrowserPermissionPrompt> = pending.values.toList()

    /**
     * The user's answer to [promptId]. False when no such prompt is open: an answer to a question
     * that is no longer being asked must not be applied to whatever is on screen now.
     *
     * [remember] false answers this request only; the origin is asked again next time.
     */
    fun answer(promptId: String, allow: Boolean, remember: Boolean = true): Boolean {
        val p = pending.remove(promptId) ?: return false
        if (remember) store.remember(p.origin, p.capability, if (allow) BrowserDecision.Allow else BrowserDecision.Deny)
        return true
    }

    /** The dialog went away without an answer (a navigation, a closed tab). The next request asks again. */
    fun cancel(promptId: String): Boolean = pending.remove(promptId) != null

    private companion object {
        fun sequentialIds(): () -> String {
            var n = 0
            return { n += 1; "perm-$n" }
        }
    }
}

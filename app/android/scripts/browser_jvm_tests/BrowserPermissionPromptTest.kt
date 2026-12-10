import ai.reev.runtime.BrowserCapability
import ai.reev.runtime.BrowserDecision
import ai.reev.runtime.BrowserPermissionPrompter
import ai.reev.runtime.BrowserPermissionStore
import ai.reev.runtime.BrowserPromptResult
import ai.reev.runtime.browserOriginOrNull

// JVM test for the prompt channel's logic: which requests become prompts, which are answered from the
// store, which the platform refuses outright, and what an answer does to the next request.
// What this cannot cover, stated rather than implied: the dialog itself, and the WebView callbacks
// that would call in here. Those need a device and a compiled host.

private var failures = 0
private var checks = 0

private fun check(name: String, cond: Boolean, detail: String = "") {
    checks++
    if (!cond) { failures++; println("FAIL  $name${if (detail.isEmpty()) "" else "  ($detail)"}") }
    else println("ok    $name")
}

fun main() {
    // ---- a first request becomes a prompt, and only one --------------------------------------
    run {
        val p = BrowserPermissionPrompter(BrowserPermissionStore())
        val r1 = p.request("https://example.com/page", BrowserCapability.Geolocation)
        check("a first request asks the user", r1 is BrowserPromptResult.Show, "$r1")
        val prompt = (r1 as BrowserPromptResult.Show).prompt
        check("the prompt carries the normalized origin", prompt.origin == "https://example.com", prompt.origin)
        check("and the capability", prompt.capability == BrowserCapability.Geolocation)
        val r2 = p.request("https://example.com/other", BrowserCapability.Geolocation)
        check("a second request while the dialog is up reuses it", (r2 as? BrowserPromptResult.Show)?.prompt?.id == prompt.id, "$r2")
        check("so only one prompt is open", p.pendingPrompts().size == 1, "${p.pendingPrompts()}")
    }

    // ---- the answer is what gets stored -------------------------------------------------------
    run {
        val store = BrowserPermissionStore()
        val p = BrowserPermissionPrompter(store)
        val prompt = (p.request("https://example.com", BrowserCapability.Camera) as BrowserPromptResult.Show).prompt
        check("answering a prompt that is open works", p.answer(prompt.id, allow = true))
        check("the prompt is closed", p.pendingPrompts().isEmpty())
        check("the allow is stored", store.decision("https://example.com", BrowserCapability.Camera) == BrowserDecision.Allow)
        check("the next request is granted without a prompt", p.request("https://example.com", BrowserCapability.Camera) == BrowserPromptResult.Granted)

        val p2 = BrowserPermissionPrompter(store)
        val prompt2 = (p2.request("https://example.com", BrowserCapability.Microphone) as BrowserPromptResult.Show).prompt
        p2.answer(prompt2.id, allow = false)
        check("a deny is stored too", store.decision("https://example.com", BrowserCapability.Microphone) == BrowserDecision.Deny)
        check("and the next request is denied without a prompt", p2.request("https://example.com", BrowserCapability.Microphone) == BrowserPromptResult.Denied)
    }

    // ---- an answer that is not remembered asks again ------------------------------------------
    run {
        val store = BrowserPermissionStore()
        val p = BrowserPermissionPrompter(store)
        val prompt = (p.request("https://example.com", BrowserCapability.Camera) as BrowserPromptResult.Show).prompt
        p.answer(prompt.id, allow = true, remember = false)
        check("nothing was stored", store.decision("https://example.com", BrowserCapability.Camera) == BrowserDecision.Ask)
        check("so the next request asks again", p.request("https://example.com", BrowserCapability.Camera) is BrowserPromptResult.Show)
    }

    // ---- the platform's refusal comes first, and no prompt is created -------------------------
    run {
        val p = BrowserPermissionPrompter(BrowserPermissionStore())
        val r = p.request("https://example.com", BrowserCapability.Geolocation, platformCanGrant = false, refusalReason = "geolocation is disabled on this WebView")
        check("the platform refuses without asking", r is BrowserPromptResult.RefusedByPlatform, "$r")
        check("and the reason is the mechanism's", (r as BrowserPromptResult.RefusedByPlatform).reason.contains("geolocation"))
        check("no prompt was left open", p.pendingPrompts().isEmpty(), "${p.pendingPrompts()}")
    }

    // ---- answers to questions nobody is asking ------------------------------------------------
    run {
        val p = BrowserPermissionPrompter(BrowserPermissionStore())
        check("an unknown prompt id is refused", !p.answer("nope", allow = true))
        val prompt = (p.request("https://a.test", BrowserCapability.Camera) as BrowserPromptResult.Show).prompt
        check("cancelling an open prompt works", p.cancel(prompt.id))
        check("the second cancel finds nothing", !p.cancel(prompt.id))
        check("and the answer that arrives late is refused", !p.answer(prompt.id, allow = true))
        val again = p.request("https://a.test", BrowserCapability.Camera)
        check("a new request gets a new prompt", (again as BrowserPromptResult.Show).prompt.id != prompt.id, "$again")
    }

    // ---- an origin that is not one never reaches the store --------------------------------------
    run {
        // WebView passes "" for a document with no origin and "null" for an opaque one. Both throw
        // inside normalizeOrigin, and the host answers from a callback where a throw answers nothing.
        check("a null origin is not an origin", browserOriginOrNull(null) == null)
        check("an empty origin is not an origin", browserOriginOrNull("") == null)
        check("whitespace is not an origin", browserOriginOrNull("   \t ") == null)
        check("the string null is not an origin", browserOriginOrNull("null") == null)
        check("and it survives padding", browserOriginOrNull("  null ") == null)
        check("a real origin is passed through", browserOriginOrNull("https://example.com/page") == "https://example.com/page")
        // The guard is only worth having if the thing it guards actually throws.
        val threw = try { BrowserPermissionPrompter(BrowserPermissionStore()).request("null", BrowserCapability.Geolocation); false }
                    catch (e: IllegalArgumentException) { true }
        check("the store throws on the origin the guard refuses", threw)
    }

    println("browser permission prompt: $checks checks, $failures failed")
    if (failures != 0) kotlin.system.exitProcess(1)
}

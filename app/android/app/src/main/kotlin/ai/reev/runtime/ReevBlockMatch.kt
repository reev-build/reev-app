package ai.reev.runtime

/**
 * Block-list patterns (BROWSER_EXTENSIONS.md): a glob over the full URL (`*` and `**` match anything, incl. `/`)
 * when the pattern contains `/`; otherwise a domain/host rule: `ads.example.com` (that host and its subdomains),
 * `*.tracker.net` (subdomains of tracker.net and tracker.net itself), or a host glob with other wildcards.
 * Pure Kotlin so it runs on a JVM.
 */
object ReevBlockMatch {
    class Rule(val raw: String, val full: Regex?, val host: Regex?, val domain: String?)

    private fun globToRegex(g: String): Regex =
        Regex("^" + g.split(Regex("\\*+")).joinToString(".*") { Regex.escape(it) } + "$", RegexOption.IGNORE_CASE)

    fun parse(p: String): Rule {
        val t = p.trim()
        if (t.contains("/")) return Rule(t, globToRegex(t), null, null)
        if (t.startsWith("*.") && !t.substring(2).contains("*")) return Rule(t, null, null, t.substring(2).lowercase())
        if (t.contains("*")) return Rule(t, null, globToRegex(t), null)
        return Rule(t, null, null, t.lowercase())
    }

    fun host(url: String): String = try { java.net.URI(url).host?.lowercase() ?: "" } catch (e: Exception) { "" }

    fun blocked(rules: List<Rule>, url: String): Boolean {
        if (rules.isEmpty()) return false
        val h = host(url)
        return rules.any { r ->
            when {
                r.full != null -> r.full.matches(url)
                r.host != null -> h.isNotEmpty() && r.host.matches(h)
                r.domain != null -> h == r.domain || h.endsWith("." + r.domain)
                else -> false
            }
        }
    }
}

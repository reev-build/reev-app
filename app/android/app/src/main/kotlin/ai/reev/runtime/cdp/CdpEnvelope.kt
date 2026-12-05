package ai.reev.runtime.cdp

/**
 * The smallest JSON reader that can route a CDP message: the top-level keys, with nested values
 * kept as their raw text.
 *
 * Why not a real parser: the Rust engine already has serde and is the only thing that needs to
 * understand a result. The Kotlin side only has to answer "which id is this, is it an event, did
 * it carry an error", so a full DOM here would be a second, worse parser to keep in sync.
 */
object CdpEnvelope {
    /** Parses one top-level object; throws [CdpMalformed] when it is not one. */
    fun topLevel(text: String): Map<String, Any?> {
        val p = Cursor(text)
        p.skipSpace()
        if (p.peek() != '{') throw CdpMalformed("envelope is not an object: ${text.take(40)}")
        return p.objectBody()
    }

    fun id(text: String): Long? = when (val v = topLevel(text)["id"]) {
        is Long -> v
        is Double -> v.toLong()
        else -> null
    }

    fun method(text: String): String? = topLevel(text)["method"] as? String

    fun isError(text: String): Boolean = topLevel(text).containsKey("error")

    /** The `result` member as raw JSON text, or null when the message carries none. */
    fun result(text: String): String? = topLevel(text)["result"] as? String

    /** The `error` member as raw JSON text, or null. */
    fun error(text: String): String? = topLevel(text)["error"] as? String

    private class Cursor(val s: String) {
        var i = 0
        fun peek(): Char = if (i < s.length) s[i] else '\u0000'
        fun skipSpace() { while (i < s.length && s[i].isWhitespace()) i++ }

        fun objectBody(): Map<String, Any?> {
            val out = LinkedHashMap<String, Any?>()
            i++ // '{'
            skipSpace()
            if (peek() == '}') { i++; return out }
            while (true) {
                skipSpace()
                val key = string()
                skipSpace()
                if (peek() != ':') throw CdpMalformed("expected ':' after key at $i")
                i++
                skipSpace()
                out[key] = value()
                skipSpace()
                when (peek()) {
                    ',' -> { i++ }
                    '}' -> { i++; return out }
                    else -> throw CdpMalformed("expected ',' or '}' at $i")
                }
            }
        }

        fun value(): Any? = when (peek()) {
            '"' -> string()
            '{' -> raw { objectBody() }
            '[' -> raw { arrayBody() }
            't' -> literal("true", true)
            'f' -> literal("false", false)
            'n' -> literal("null", null)
            else -> number()
        }

        private inline fun raw(skip: () -> Unit): String {
            val start = i
            skip()
            return s.substring(start, i)
        }

        fun arrayBody() {
            i++ // '['
            skipSpace()
            if (peek() == ']') { i++; return }
            while (true) {
                skipSpace(); value(); skipSpace()
                when (peek()) {
                    ',' -> i++
                    ']' -> { i++; return }
                    else -> throw CdpMalformed("expected ',' or ']' at $i")
                }
            }
        }

        private fun literal(word: String, v: Any?): Any? {
            if (!s.startsWith(word, i)) throw CdpMalformed("bad literal at $i")
            i += word.length
            return v
        }

        private fun number(): Any {
            val start = i
            if (peek() == '-') i++
            while (i < s.length && (s[i].isDigit() || s[i] == '.' || s[i] == 'e' || s[i] == 'E' || s[i] == '+' || s[i] == '-')) i++
            val raw = s.substring(start, i)
            if (raw.isEmpty()) throw CdpMalformed("expected a value at $start")
            return raw.toLongOrNull() ?: raw.toDoubleOrNull() ?: throw CdpMalformed("bad number: $raw")
        }

        fun string(): String {
            if (peek() != '"') throw CdpMalformed("expected a string at $i")
            i++
            val sb = StringBuilder()
            while (true) {
                if (i >= s.length) throw CdpMalformed("unterminated string")
                when (val c = s[i++]) {
                    '"' -> return sb.toString()
                    '\\' -> {
                        when (val e = s[i++]) {
                            '"', '\\', '/' -> sb.append(e)
                            'b' -> sb.append('\b')
                            'f' -> sb.append('\u000c')
                            'n' -> sb.append('\n')
                            'r' -> sb.append('\r')
                            't' -> sb.append('\t')
                            'u' -> {
                                val hex = s.substring(i, i + 4)
                                i += 4
                                sb.append(hex.toInt(16).toChar())
                            }
                            else -> throw CdpMalformed("bad escape \\$e")
                        }
                    }
                    else -> sb.append(c)
                }
            }
        }
    }
}

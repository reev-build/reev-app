// Live code: called by ReevRuntimeService before ReevNative.start, and its result is handed to the hub as `caBundle`.
// Builds one PEM bundle from the system trust store for the hub's TLS (rustls/ureq roots).
// Android keeps CA certs as one PEM file per cert under /system/etc/security/cacerts (hash-named, may have trailing
// text after END CERTIFICATE) and user-added ones under /data/misc/user/0/cacerts-added (not readable by apps: skipped).
package ai.reev.runtime

import java.io.File

object ReevCaBundle {
    /** Returns the bundle file, or null when the store is unreadable (the hub then falls back to its built-in roots). */
    fun build(srcDir: File, out: File): File? {
        val files = srcDir.listFiles { f -> f.isFile } ?: return null
        val sb = StringBuilder()
        for (f in files.sortedBy { it.name }) {
            val text = try { f.readText() } catch (e: Exception) { continue }
            var i = 0
            while (true) { // keep only the BEGIN..END blocks
                val a = text.indexOf("-----BEGIN CERTIFICATE-----", i); if (a < 0) break
                val e = text.indexOf("-----END CERTIFICATE-----", a); if (e < 0) break
                sb.append(text, a, e + "-----END CERTIFICATE-----".length).append('\n'); i = e + 1
            }
        }
        if (sb.isEmpty()) return null
        // atomic: write a temp file then rename, so a crash never leaves a half bundle
        val tmp = File(out.parentFile, out.name + ".tmp")
        tmp.writeText(sb.toString())
        return if (tmp.renameTo(out)) out else null
    }
}

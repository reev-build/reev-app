// Live code: called by ReevRuntimeService before ReevNative.start, and its result is handed to the hub as `caBundle`.
// Builds one PEM bundle from the system trust store for the hub's TLS (rustls/ureq roots).
// Android keeps CA certs as one PEM file per cert under /system/etc/security/cacerts (hash-named, may have trailing
// text after END CERTIFICATE) and user-added ones under /data/misc/user/0/cacerts-added (not readable by apps: skipped).
package ai.reev.runtime

import java.io.File

object ReevCaBundle {
    /**
     * Returns the bundle file, or null when the store is unreadable or the bundle cannot be written (the hub then
     * falls back to its built-in roots). A failed write is never silent: [log] gets the real cause, and a full disk
     * is named as a full disk. The half-written temp file is always removed, so a failed write does not keep
     * holding space on the disk that just ran out of it.
     */
    fun build(srcDir: File, out: File, log: (String) -> Unit = {}): File? {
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
        try {
            tmp.writeText(sb.toString())
            if (tmp.renameTo(out)) return out
            log("CA bundle not published: rename of ${tmp.name} to ${out.name} failed; the hub uses its built-in roots")
            return null
        } catch (e: java.io.IOException) {
            val full = e.message?.let { it.contains("No space left", ignoreCase = true) || it.contains("ENOSPC") } == true
            log(
                (if (full) "CA bundle not written: the disk is full (" else "CA bundle not written (") +
                    e.javaClass.simpleName + ": " + e.message + "); the hub uses its built-in roots"
            )
            return null
        } finally {
            tmp.delete() // gone after a successful rename; the partial file after a failed write
        }
    }
}

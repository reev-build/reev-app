package ai.reev.runtime

import java.io.File
import java.util.zip.ZipFile

/**
 * Seeds the bundled official plugin trees out of the APK into
 * `<filesDir>/.zcode/assets/builtin_plugins`, where the Rust seeder
 * (`reev_extensions::plugins_seed`) copies them into the plugin cache.
 *
 * Same shape as [ReevBuiltinSkills], with one difference that comes from the payload: a plugin tree has
 * no index.json to publish last. So the "is this already current" question is answered by a manifest of
 * the archive itself - every entry under the prefix with its size and CRC - written after the bodies.
 * Sizes and CRCs come from the zip central directory, so deciding costs no decompression.
 *
 * Ordering is the contract, as it is for skills: bodies first through a scratch file renamed over the
 * target, manifest last, prune only after the manifest is in place. A reader therefore never sees a
 * half-written tree, and a failed rename leaves the previous bundle exactly as it was rather than
 * mixing two publishes.
 *
 * The Rust side owns the copy into the plugin cache, the seed marker and the enabled state; this class
 * only puts the shipped trees where that seeder looks.
 */
object ReevBuiltinPlugins {
    private const val PREFIX = "assets/builtin_plugins/"
    private const val MANIFEST = ".reev-seed.json"

    /** @return number of files written, 0 when already current, null when the APK carries no bundle or
     *  the publish could not complete. */
    fun seed(apk: File, filesDir: File): Int? {
        ZipFile(apk).use { zip ->
            val entries = zip.entries().toList().filter { !it.isDirectory && it.name.startsWith(PREFIX) }
            if (entries.isEmpty()) return null
            // The identity of this bundle: path, size and CRC of every body. Sorted, so the manifest is
            // the same string for the same APK whatever order the zip lists entries in.
            val manifest = entries
                .map { "${it.name.substring(PREFIX.length)}:${it.size}:${it.crc}" }
                .sorted()
                .joinToString("\n")
            val dest = File(filesDir, ".zcode/assets/builtin_plugins")
            val current = File(dest, MANIFEST)
            if (current.isFile && current.readText() == manifest) return 0
            if (!dest.exists() && !dest.mkdirs()) return null
            val root = dest.canonicalPath + File.separator
            var n = 0
            val keep = HashSet<String>()
            for (e in entries) {
                val rel = e.name.substring(PREFIX.length)
                val out = File(dest, rel)
                // Zip-slip guard: never write outside the bundle root.
                if (!out.canonicalPath.startsWith(root)) continue
                keep.add(rel.substringBefore('/'))
                out.parentFile?.mkdirs()
                val tmp = File(out.parentFile, out.name + ".tmp")
                zip.getInputStream(e).use { i -> tmp.outputStream().use { o -> i.copyTo(o) } }
                if (!tmp.renameTo(out)) {
                    // A failed rename is a failed publish: keep the previous bundle rather than writing
                    // into the live tree, which is what the ordering exists to prevent.
                    tmp.delete()
                    return null
                }
                n++
            }
            if (!writeAtomically(dest, MANIFEST, manifest.toByteArray())) return null
            pruneRemoved(dest, keep)
            return n
        }
    }

    /** Removes what this publish did not carry, so a plugin dropped in an update does not survive as a
     *  directory the seeder would happily install. Never prunes on an empty keep-set. */
    private fun pruneRemoved(dest: File, keep: Set<String>) {
        if (keep.isEmpty()) return
        for (f in dest.listFiles() ?: return) {
            val name = f.name
            if (name == MANIFEST || keep.contains(name)) continue
            if (name.endsWith(".tmp")) f.delete() else if (f.isDirectory) f.deleteRecursively()
        }
    }

    private fun writeAtomically(dir: File, name: String, bytes: ByteArray): Boolean {
        val tmp = File(dir, "$name.tmp")
        return try {
            tmp.outputStream().use { it.write(bytes) }
            val out = File(dir, name)
            if (out.exists()) out.delete()
            tmp.renameTo(out)
        } catch (t: Throwable) {
            tmp.delete()
            false
        }
    }
}

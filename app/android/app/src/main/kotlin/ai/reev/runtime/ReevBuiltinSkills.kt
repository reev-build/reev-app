package ai.reev.runtime

import java.io.File
import java.util.zip.ZipFile

/**
 * Seeds the builtin skills bundle out of the APK into `<filesDir>/.zcode/assets/builtin_skills`.
 *
 * Reads the APK as a plain zip (no AssetManager) so it is testable on a JVM with a real zip.
 * Never throws for a missing bundle: returns null so the caller can log and carry on.
 *
 * Ordering is the contract: every body is written before the index that names it, each file through a
 * scratch file renamed over its target, and index.json is swapped last. A reader that opens index.json
 * therefore never finds a skill whose SKILL.md is missing or half-written. The previous shape deleted
 * the live tree and renamed a staged one over it, and when the rename failed it copied into the live
 * tree file by file - both of which leave a reader looking at a directory that is not a bundle.
 */
object ReevBuiltinSkills {
    private const val PREFIX = "assets/builtin_skills/"
    private const val INDEX = "index.json"

    /** @return number of files written, 0 when already current, null when the APK has no bundle or the
     *  publish could not complete (the previous bundle is then left exactly as it was). */
    fun seed(apk: File, filesDir: File): Int? {
        ZipFile(apk).use { zip ->
            val index = zip.getEntry(PREFIX + INDEX) ?: return null
            val fresh = zip.getInputStream(index).use { it.readBytes() }
            val dest = File(filesDir, ".zcode/assets/builtin_skills")
            val current = File(dest, INDEX)
            // An index that matches the APK is proof the bodies were written: they land before it.
            if (current.isFile && current.readBytes().contentEquals(fresh)) return 0
            if (!dest.exists() && !dest.mkdirs()) return null
            val root = dest.canonicalPath + File.separator
            var n = 0
            // The names this publish carries, taken from the zip itself: the builder names each directory
            // after the skill id (scripts/build-builtin-skills.mjs), so the entries are the keep-set and no
            // JSON parsing is needed to prune. Nothing here decides completeness - the index does that.
            val keep = HashSet<String>()
            for (e in zip.entries()) {
                if (e.isDirectory || !e.name.startsWith(PREFIX)) continue
                val rel = e.name.substring(PREFIX.length)
                if (rel == INDEX) continue
                val out = File(dest, rel)
                // Zip-slip guard: never write outside the bundle root.
                if (!out.canonicalPath.startsWith(root)) continue
                keep.add(rel.substringBefore('/'))
                out.parentFile?.mkdirs()
                val tmp = File(out.parentFile, out.name + ".tmp")
                zip.getInputStream(e).use { i -> tmp.outputStream().use { o -> i.copyTo(o) } }
                if (!tmp.renameTo(out)) {
                    // A failed rename is a failed publish. Writing into the live tree instead would put a
                    // half-written body in front of a reader, which is the thing this ordering exists to
                    // prevent; leave the previous bundle untouched and report it.
                    tmp.delete()
                    return null
                }
                n++
            }
            if (!writeAtomically(dest, INDEX, fresh)) return null
            pruneRemoved(dest, keep)
            return n
        }
    }

    /**
     * Removes what this publish did not carry: a skill dropped in an app update must not survive as a
     * directory, because the host's `skills/list` walks the bundle root rather than reading the index.
     * Called only after the index is in place, so nothing the readable index names can disappear, and it
     * prunes nothing when the keep-set is empty - a publish that carried no bodies is not a licence to
     * wipe the bundle.
     */
    private fun pruneRemoved(dest: File, keep: Set<String>) {
        if (keep.isEmpty()) return
        for (f in dest.listFiles() ?: return) {
            val name = f.name
            if (name == INDEX || keep.contains(name)) continue
            if (name.endsWith(".tmp")) f.delete() else if (f.isDirectory) f.deleteRecursively()
        }
    }

    /**
     * Writes `bytes` to a scratch file beside `name` and renames it over the target, which is atomic on
     * the filesystems Android uses. On failure the scratch file is removed and the previous file stays.
     */
    private fun writeAtomically(dir: File, name: String, bytes: ByteArray): Boolean {
        val tmp = File(dir, "$name.tmp")
        tmp.outputStream().use { it.write(bytes) }
        if (tmp.renameTo(File(dir, name))) return true
        tmp.delete()
        return false
    }
}

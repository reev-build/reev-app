package ai.reev.runtime

import java.io.File
import java.util.zip.ZipFile

/**
 * Seeds the built-in skills bundle from the APK onto the device filesystem.
 *
 * The bundle ships as APK assets (`assets/builtin_skills/`, packaged by the gradle
 * `syncBuiltinSkills` task from `backend/assets/builtin_skills`, the one source of truth).
 * The skill registry reads `<filesDir>/.zcode/assets/builtin_skills`, so the first launch
 * (and every launch after an app update that changed the bundle) copies it there.
 *
 * Reads the APK as a plain zip (no AssetManager) so it is testable on a JVM with a real zip.
 * Never throws for a missing bundle: returns null so the caller can log and carry on.
 */
object ReevBuiltinSkills {
    private const val PREFIX = "assets/builtin_skills/"

    /** @return number of files written, 0 when already current, null when the APK has no bundle. */
    fun seed(apk: File, filesDir: File): Int? {
        ZipFile(apk).use { zip ->
            val index = zip.getEntry(PREFIX + "index.json") ?: return null
            val fresh = zip.getInputStream(index).use { it.readBytes() }
            val dest = File(filesDir, ".zcode/assets/builtin_skills")
            val current = File(dest, "index.json")
            // Index equal AND the tree is complete (marker written last): already seeded.
            val marker = File(dest, ".seeded")
            if (current.isFile && marker.isFile && current.readBytes().contentEquals(fresh)) return 0
            val tmp = File(dest.parentFile, "builtin_skills.tmp")
            tmp.deleteRecursively()
            tmp.mkdirs()
            val root = tmp.canonicalPath + File.separator
            var n = 0
            for (e in zip.entries()) {
                if (e.isDirectory || !e.name.startsWith(PREFIX)) continue
                val rel = e.name.substring(PREFIX.length)
                val out = File(tmp, rel)
                // Zip-slip guard: never write outside the staging dir.
                if (!out.canonicalPath.startsWith(root)) continue
                out.parentFile?.mkdirs()
                zip.getInputStream(e).use { i -> out.outputStream().use { o -> i.copyTo(o) } }
                n++
            }
            File(tmp, ".seeded").writeText("1")
            // Swap in: remove the old tree only after the new one is fully written.
            dest.deleteRecursively()
            if (!tmp.renameTo(dest)) {
                tmp.copyRecursively(dest, overwrite = true)
                tmp.deleteRecursively()
            }
            return n
        }
    }
}

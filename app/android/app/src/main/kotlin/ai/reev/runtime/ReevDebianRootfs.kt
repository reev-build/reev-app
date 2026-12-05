package ai.reev.runtime

import java.io.File
import java.security.MessageDigest
import java.util.zip.ZipFile

/**
 * Copies the bundled Debian rootfs archive out of the APK.
 *
 * The archive ships as the APK asset `assets/rootfs/debian-rootfs.tar.xz`, packaged by the gradle
 * `syncDebianRootfs` task from `backend/assets/rootfs/debian-rootfs.tar.xz` (fetched and verified by
 * `scripts/fetch-rootfs.sh`). The Rust boot path reads `<filesDir>/debian-rootfs.tar.xz`, checks it
 * against the same sha256, and extracts it on first boot.
 *
 * Copy-once: the archive is ~90 MB, so an already-installed copy with the right digest is left
 * alone - it is only replaced when the shipped rootfs changes (new digest). The digest is computed
 * while copying; a mismatch deletes the partial copy and returns null, so boot reports "no archive"
 * instead of extracting something corrupt. Never throws: the local shell works without Debian.
 *
 * Reads the APK as a plain zip (no AssetManager), the same way [ReevBuiltinSkills] does, so it stays
 * testable on a JVM with a real zip.
 */
object ReevDebianRootfs {
    private const val PREFIX = "assets/rootfs/"

    /** Where the Rust side looks for it inside filesDir (EXEC_ROOTFS_ASSET in reev-android). */
    const val FILE_NAME = "debian-rootfs.tar.xz"

    /** Must equal ROOTFS_SHA256 in backend/crates/reev-supervisor/src/rootfs.rs. */
    const val EXPECTED_SHA256 = "534dfa7b43f6a222c7d88645a9a866769f3b4065b21f230fd72660642ceb6e6f"

    /** Bytes of the archive this build ships (90357752); a cheap guard before hashing 90 MB. */
    const val EXPECTED_BYTES = 90357752L

    /**
     * @return the installed archive, or null when the APK carries no archive or the copy did not
     *   match [EXPECTED_SHA256].
     */
    fun install(apk: File, filesDir: File): File? {
        val dest = File(filesDir, FILE_NAME)
        // Fast path: a marker written after a verified copy, so later launches do not hash 90 MB on
        // the way to engine start. The marker is deleted with the archive it describes.
        val stamp = File(filesDir, "$FILE_NAME.sha256")
        if (dest.isFile && dest.length() == EXPECTED_BYTES && stamp.isFile &&
            stamp.readText().trim() == EXPECTED_SHA256
        ) return dest
        if (dest.isFile && dest.length() == EXPECTED_BYTES && sha256(dest) == EXPECTED_SHA256) {
            stamp.writeText(EXPECTED_SHA256)
            return dest
        }
        ZipFile(apk).use { zip ->
            val entry = zip.getEntry(PREFIX + FILE_NAME) ?: return null
            val part = File(filesDir, "$FILE_NAME.part")
            part.delete()
            val digest = MessageDigest.getInstance("SHA-256")
            zip.getInputStream(entry).use { input ->
                part.outputStream().use { out ->
                    val buf = ByteArray(1 shl 16)
                    while (true) {
                        val n = input.read(buf)
                        if (n < 0) break
                        digest.update(buf, 0, n)
                        out.write(buf, 0, n)
                    }
                }
            }
            val got = digest.digest().joinToString("") { "%02x".format(it) }
            if (got != EXPECTED_SHA256) {
                part.delete()
                return null
            }
            if (dest.exists()) dest.delete()
            stamp.delete()
            if (!part.renameTo(dest)) {
                part.copyTo(dest, overwrite = true)
                part.delete()
            }
            stamp.writeText(EXPECTED_SHA256)
            return dest
        }
    }

    private fun sha256(f: File): String {
        val digest = MessageDigest.getInstance("SHA-256")
        f.inputStream().use { input ->
            val buf = ByteArray(1 shl 16)
            while (true) {
                val n = input.read(buf)
                if (n < 0) break
                digest.update(buf, 0, n)
            }
        }
        return digest.digest().joinToString("") { "%02x".format(it) }
    }
}

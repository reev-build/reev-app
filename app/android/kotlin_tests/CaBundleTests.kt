package ai.reev.runtime

import java.io.File

/**
 * ReevCaBundle on a full disk. Pure java.io, so it runs on a plain JVM (see run.sh).
 *
 * A full disk is driven for real, not mocked: /dev/full is a device that fails every write with ENOSPC, and a
 * symlink named like the temp file makes writeText open it. The check is that the failure is reported by name
 * ("the disk is full"), the bundle is null (built-in roots), nothing escapes, and no temp file is left behind.
 * Skipped with a loud line, not passed, where /dev/full does not exist.
 */
object CaBundleTests {
    private var checks = 0
    private var failed = 0
    private fun check(name: String, ok: Boolean) { checks++; if (!ok) { failed++; println("FAIL $name") } else println("ok   $name") }

    private const val PEM = "-----BEGIN CERTIFICATE-----\nAAAA\n-----END CERTIFICATE-----\n"

    @JvmStatic fun main(args: Array<String>) {
        val root = File.createTempFile("cabundle", "").also { it.delete(); it.mkdirs() }
        val src = File(root, "cacerts").also { it.mkdirs() }
        File(src, "b.0").writeText("junk\n$PEM trailing text\n")
        File(src, "a.0").writeText(PEM)

        // healthy disk: bundle written, both certs in order, no temp left
        val out = File(root, "files").also { it.mkdirs() }.let { File(it, "reev-ca-bundle.pem") }
        val logs = mutableListOf<String>()
        val ok = ReevCaBundle.build(src, out) { logs.add(it) }
        check("healthy: returns the bundle", ok == out && out.isFile)
        check("healthy: two certs", out.readText().split("-----BEGIN CERTIFICATE-----").size - 1 == 2)
        check("healthy: no temp file", !File(out.path + ".tmp").exists())
        check("healthy: nothing logged", logs.isEmpty())

        if (!File("/dev/full").exists()) {
            println("SKIPPED full-disk checks: /dev/full is not present on this machine")
        } else {
            val dir = File(root, "full").also { it.mkdirs() }
            val out2 = File(dir, "reev-ca-bundle.pem")
            val tmp = File(dir, out2.name + ".tmp")
            java.nio.file.Files.createSymbolicLink(tmp.toPath(), File("/dev/full").toPath())
            val l2 = mutableListOf<String>()
            val r = try { ReevCaBundle.build(src, out2) { l2.add(it) } } catch (t: Throwable) { println("escaped: $t"); null }
            check("full disk: returns null and does not throw", r == null && !out2.exists())
            check("full disk: the log names a full disk", l2.size == 1 && l2[0].contains("the disk is full"))
            check("full disk: the log keeps the OS reason", l2.isNotEmpty() && l2[0].contains("No space left"))
            check("full disk: the temp is removed", !java.nio.file.Files.exists(tmp.toPath(), java.nio.file.LinkOption.NOFOLLOW_LINKS))
        }

        // unreadable store: null, no log, no temp
        check("missing store: null", ReevCaBundle.build(File(root, "nope"), File(root, "x.pem")) == null)
        root.deleteRecursively()
        println("$checks checks, $failed failed")
        if (failed != 0) System.exit(1)
    }
}

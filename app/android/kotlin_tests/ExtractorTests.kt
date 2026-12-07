package ai.reev.runtime

import java.io.File
import java.util.zip.ZipEntry
import java.util.zip.ZipOutputStream

/**
 * Behaviour tests for the two APK asset extractors: ReevBuiltinSkills and ReevBuiltinPlugins.
 *
 * Both are pure java.io + java.util.zip with no android.* import, so they can be compiled and run on a
 * plain JVM with no Android SDK. That is the point of this file: the classes were compiled by the
 * android-kotlin-compile gate job from the day they were written, but neither had a behavioural test
 * until this one, so everything below is new coverage rather than a regression suite.
 *
 * Run with `app/android/kotlin_tests/run.sh`. It compiles the two extractors plus this file with
 * kotlinc and runs the resulting jar; a failure exits non-zero.
 *
 * What it pins, per class:
 *  - every entry lands on disk with its bytes, and the scratch files are gone;
 *  - a second run over the same archive writes nothing (the manifest/index check);
 *  - a changed byte republishes, and the new content is what a reader sees;
 *  - a tree the new bundle dropped is pruned, and nothing else is;
 *  - an entry that would escape the destination is refused (zip slip);
 *  - a publish that cannot complete leaves the previous bundle exactly as it was.
 */
object ExtractorTests {
    private var failures = 0

    @JvmStatic
    fun main(args: Array<String>) {
        val tmp = File(System.getProperty("java.io.tmpdir"), "reev-extractor-tests-${System.nanoTime()}")
        tmp.mkdirs()
        try {
            pluginTests(tmp)
            skillTests(tmp)
            bundleTest(tmp)
        } finally {
            tmp.deleteRecursively()
        }
        if (failures > 0) {
            System.err.println("FAILED: $failures")
            System.exit(1)
        }
        println("OK: all extractor tests passed")
    }

    // ---------------------------------------------------------------- plugins

    private fun pluginTests(root: File) {
        // 1. Every entry lands on disk, scratch files are gone, count matches.
        run("plugins: extracts every entry") {
            val apk = zip(root, "p1.apk", mapOf(
                "assets/builtin_plugins/documents-plugin/.zcode-plugin/plugin.json" to "{\"name\":\"documents\"}",
                "assets/builtin_plugins/documents-plugin/skills/docx/SKILL.md" to "# docx",
                "assets/builtin_plugins/zcode-guide/zcode-plugin/plugin.json" to "{\"name\":\"zcode-guide\"}",
            ))
            val files = dir(root, "p1")
            val n = ReevBuiltinPlugins.seed(apk, files)
            eq(3, n, "files written")
            val dest = File(files, ".zcode/assets/builtin_plugins")
            eq("# docx", File(dest, "documents-plugin/skills/docx/SKILL.md").readText(), "body written")
            ok(File(dest, "zcode-guide/zcode-plugin/plugin.json").isFile, "bare-named tree written")
            ok(dest.walkTopDown().none { it.name.endsWith(".tmp") }, "no scratch files left")
        }

        // 2. Same archive again: nothing written.
        run("plugins: unchanged archive is a no-op") {
            val apk = zip(root, "p2.apk", mapOf("assets/builtin_plugins/a-plugin/p.json" to "v1"))
            val files = dir(root, "p2")
            eq(1, ReevBuiltinPlugins.seed(apk, files), "first publish")
            eq(0, ReevBuiltinPlugins.seed(apk, files), "second publish")
        }

        // 3. One byte changed: republishes, and the reader sees the new bytes.
        run("plugins: a changed body republishes") {
            val files = dir(root, "p3")
            val v1 = zip(root, "p3a.apk", mapOf("assets/builtin_plugins/a-plugin/p.json" to "v1"))
            ReevBuiltinPlugins.seed(v1, files)
            val v2 = zip(root, "p3b.apk", mapOf("assets/builtin_plugins/a-plugin/p.json" to "v2!"))
            ok((ReevBuiltinPlugins.seed(v2, files) ?: 0) > 0, "republished")
            eq("v2!", File(files, ".zcode/assets/builtin_plugins/a-plugin/p.json").readText(), "new bytes")
        }

        // 4. A tree the new bundle dropped is pruned; a tree it carries stays.
        run("plugins: prunes only what the new bundle dropped") {
            val files = dir(root, "p4")
            val v1 = zip(root, "p4a.apk", mapOf(
                "assets/builtin_plugins/keep-plugin/p.json" to "k",
                "assets/builtin_plugins/old-plugin/p.json" to "o",
            ))
            ReevBuiltinPlugins.seed(v1, files)
            val v2 = zip(root, "p4b.apk", mapOf(
                "assets/builtin_plugins/keep-plugin/p.json" to "k",
                "assets/builtin_plugins/new-plugin/p.json" to "n",
            ))
            ReevBuiltinPlugins.seed(v2, files)
            val dest = File(files, ".zcode/assets/builtin_plugins")
            ok(!File(dest, "old-plugin").exists(), "dropped tree pruned")
            ok(File(dest, "keep-plugin/p.json").isFile, "carried tree kept")
            ok(File(dest, "new-plugin/p.json").isFile, "new tree written")
        }

        // 5. Zip slip: an entry that resolves outside the destination is refused. Two levels up from
        //    the destination is filesDir/.zcode, which is still inside the test root, so the assertion
        //    walks the whole root: a guard that is off by a directory fails here too, and the escaped
        //    file cannot land somewhere the check does not look.
        run("plugins: refuses an entry that escapes the destination") {
            val apk = zip(root, "p5.apk", mapOf(
                "assets/builtin_plugins/a-plugin/p.json" to "ok",
                "assets/builtin_plugins/../../escaped.txt" to "no",
            ))
            val files = dir(root, "p5")
            ReevBuiltinPlugins.seed(apk, files)
            val landed = root.walkTopDown().filter { it.name == "escaped.txt" }.toList()
            ok(landed.isEmpty(), "escaped entry refused, but found at $landed")
            eq("ok", File(files, ".zcode/assets/builtin_plugins/a-plugin/p.json").readText(), "the in-tree entry still landed")
        }

        // 6. A publish that cannot complete leaves the previous bundle untouched. A rename over a
        //    non-empty directory fails on Linux, which is the cheapest faithful way to break it.
        run("plugins: a failed publish leaves the previous bundle alone") {
            val files = dir(root, "p6")
            val dest = File(files, ".zcode/assets/builtin_plugins/a-plugin/p.json")
            dest.mkdirs()
            File(dest, "blocker").writeText("x")
            val apk = zip(root, "p6.apk", mapOf("assets/builtin_plugins/a-plugin/p.json" to "new"))
            val n = ReevBuiltinPlugins.seed(apk, files)
            eq(null, n, "publish reported as failed")
            ok(File(dest, "blocker").isFile, "previous content untouched")
        }

        // 7. No bundle in the APK: null, not a crash, and nothing created.
        run("plugins: an APK with no bundle is not an error") {
            val apk = zip(root, "p7.apk", mapOf("assets/other/x.txt" to "x"))
            val files = dir(root, "p7")
            eq(null, ReevBuiltinPlugins.seed(apk, files), "no bundle")
            ok(!File(files, ".zcode/assets/builtin_plugins").exists(), "nothing created")
        }
    }

    // ---------------------------------------------------------------- skills

    private fun skillTests(root: File) {
        run("skills: extracts, then skips when the index is unchanged") {
            val apk = zip(root, "s1.apk", mapOf(
                "assets/builtin_skills/index.json" to "[{\"id\":\"a\"}]",
                "assets/builtin_skills/a/SKILL.md" to "# a",
            ))
            val files = dir(root, "s1")
            // index.json is published last and is not counted as a body.
            eq(1, ReevBuiltinSkills.seed(apk, files), "files written")
            eq(0, ReevBuiltinSkills.seed(apk, files), "second publish")
            eq("# a", File(files, ".zcode/assets/builtin_skills/a/SKILL.md").readText(), "body")
        }

        run("skills: prunes a skill the new bundle dropped") {
            val files = dir(root, "s2")
            val v1 = zip(root, "s2a.apk", mapOf(
                "assets/builtin_skills/index.json" to "[a,b]",
                "assets/builtin_skills/a/SKILL.md" to "# a",
                "assets/builtin_skills/b/SKILL.md" to "# b",
            ))
            ReevBuiltinSkills.seed(v1, files)
            val v2 = zip(root, "s2b.apk", mapOf(
                "assets/builtin_skills/index.json" to "[a]",
                "assets/builtin_skills/a/SKILL.md" to "# a",
            ))
            ReevBuiltinSkills.seed(v2, files)
            val dest = File(files, ".zcode/assets/builtin_skills")
            ok(!File(dest, "b").exists(), "dropped skill pruned")
            ok(File(dest, "a/SKILL.md").isFile, "carried skill kept")
        }

        run("skills: no bundle in the APK is not an error") {
            val apk = zip(root, "s3.apk", mapOf("assets/other/x.txt" to "x"))
            val files = dir(root, "s3")
            eq(null, ReevBuiltinSkills.seed(apk, files), "no bundle")
        }
    }

    // ---------------------------------------------------------------- the shipped bundle

    /**
     * The real trees the APK ships, not a synthetic archive.
     *
     * The ten cases above and this one answer different questions and neither replaces the other: a
     * synthetic zip proves the extractor handles the shapes that can break, while only the shipped
     * bundle proves the bundle itself is complete - thirteen trees, each with its manifest, each
     * satisfying the seeder's required-path check once extracted. A build can pass every synthetic
     * case and still install plugins with no runtime behind them. Do not delete this case as
     * redundant with the ones above.
     *
     * The source is backend/assets/builtin_plugins: app/android/app/src/main/assets/builtin_plugins
     * is written by the SyncBuiltinPlugins Gradle task at build time and does not exist in a plain
     * checkout, which is why this test can run without Gradle. Override with -Dreev.bundleDir.
     */
    private fun bundleTest(root: File) {
        run("bundle: the shipped trees seed completely") {
            val bundle = File(System.getProperty("reev.bundleDir")
                ?: File(root, "nonexistent").path)
            ok(bundle.isDirectory, "bundle dir $bundle is missing; pass -Dreev.bundleDir")
            val trees = bundle.listFiles()!!.filter { it.isDirectory }.map { it.name }.sorted()
            eq(13, trees.size, "trees in the bundle")

            val files = dir(root, "bundle")
            val apk = zipTree(root, "bundle.apk", bundle)
            val total = bundle.walkTopDown().count { it.isFile }
            eq(total, ReevBuiltinPlugins.seed(apk, files), "files written")

            val dest = File(files, ".zcode/assets/builtin_plugins")
            eq(trees, dest.listFiles()!!.filter { it.isDirectory }.map { it.name }.sorted(),
                "trees extracted")
            eq(total + 1, dest.walkTopDown().count { it.isFile }, "extracted files plus the manifest")

            for (t in trees) {
                val src = File(bundle, "$t/.zcode-plugin/plugin.json")
                ok(src.isFile, "$t carries .zcode-plugin/plugin.json in the bundle")
                val out = File(dest, "$t/.zcode-plugin/plugin.json")
                ok(out.isFile, "$t manifest extracted")
                ok(out.readBytes().contentEquals(src.readBytes()), "$t manifest bytes match")
                // A faithful copy of a broken manifest is still a broken plugin: the manifest has to
                // name the plugin it sits in.
                val text = out.readText()
                val name = t.removeSuffix("-plugin")
                ok(text.contains("\"name\""), "$t manifest has a name field")
                ok(text.contains(name), "$t manifest names $name")
            }

            // The seeder's own gate (plugins_seed.rs DOC_PATHS): a document plugin is only seeded
            // when its visual judge is there, so its entry point cannot exist without what it calls.
            for (t in listOf("documents-plugin", "pdf-plugin", "presentations-plugin", "spreadsheets-plugin")) {
                ok(File(dest, "$t/agents/visual-judge.md").isFile, "$t satisfies agents/visual-judge.md")
            }

            // image-search is default-enabled in the definitions but ships no tree; the extractor must
            // not invent one.
            ok(!File(dest, "image-search-plugin").exists(), "no image-search tree")
            ok(!File(dest, "image-search").exists(), "no bare image-search tree")
        }
    }

    // ---------------------------------------------------------------- helpers

    private fun run(name: String, body: () -> Unit) {
        try {
            body()
            println("ok   $name")
        } catch (t: Throwable) {
            failures++
            println("FAIL $name: ${t.message}")
        }
    }

    private fun ok(cond: Boolean, what: String) {
        if (!cond) throw AssertionError(what)
    }

    private fun eq(want: Any?, got: Any?, what: String) {
        if (want != got) throw AssertionError("$what: want=$want got=$got")
    }

    private fun dir(root: File, name: String): File {
        val d = File(root, name)
        d.mkdirs()
        return d
    }

    private fun zip(root: File, name: String, entries: Map<String, String>): File {
        val f = File(root, name)
        ZipOutputStream(f.outputStream()).use { z ->
            for ((path, body) in entries) {
                z.putNextEntry(ZipEntry(path))
                z.write(body.toByteArray())
                z.closeEntry()
            }
        }
        return f
    }

    /** Zips a real directory tree under the APK prefix the extractors read from. */
    private fun zipTree(root: File, name: String, dir: File): File {
        val f = File(root, name)
        val base = dir.toPath()
        ZipOutputStream(f.outputStream()).use { z ->
            for (file in dir.walkTopDown().filter { it.isFile }) {
                val rel = base.relativize(file.toPath()).toString().replace(File.separatorChar, '/')
                z.putNextEntry(ZipEntry("assets/builtin_plugins/$rel"))
                file.inputStream().use { it.copyTo(z) }
                z.closeEntry()
            }
        }
        return f
    }
}

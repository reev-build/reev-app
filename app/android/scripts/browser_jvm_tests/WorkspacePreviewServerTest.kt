import ai.reev.runtime.WorkspacePreviewServer
import java.io.File
import java.net.Socket
import java.nio.file.Files
import java.nio.file.Path

// JVM test for the per-session preview listener: what it serves, what it refuses, and the one
// allowlist entry it publishes. Traversal is tested through the resolved path, which is the whole
// point of the class - a ".." string check is what gets walked around.

private var failures = 0
private var checks = 0

private fun check(name: String, cond: Boolean, detail: String = "") {
    checks++
    if (!cond) { failures++; println("FAIL  $name${if (detail.isEmpty()) "" else "  ($detail)"}") }
    else println("ok    $name")
}

private fun request(port: Int, method: String, path: String): Pair<Int, String> {
    Socket("127.0.0.1", port).use { s ->
        s.soTimeout = 3000
        s.getOutputStream().write("$method $path HTTP/1.1\r\nHost: 127.0.0.1:$port\r\nConnection: close\r\n\r\n".toByteArray())
        s.getOutputStream().flush()
        val all = s.getInputStream().readBytes().toString(Charsets.UTF_8)
        val status = all.lineSequence().first().split(' ')[1].toInt()
        return status to all
    }
}

fun main() {
    val root: Path = Files.createTempDirectory("preview-root")
    Files.writeString(root.resolve("index.html"), "<h1>hello</h1>")
    Files.createDirectories(root.resolve("sub"))
    Files.writeString(root.resolve("sub/app.js"), "console.log(1)")
    val outside: Path = Files.createTempFile("outside", ".txt")
    Files.writeString(outside, "secret")
    // A symlink inside the workspace pointing outside it: the escape a string check cannot see.
    val link = root.resolve("escape.txt")
    val symlinks = runCatching { Files.createSymbolicLink(link, outside) }.isSuccess

    val server = WorkspacePreviewServer(root)
    try {
        check("port is assigned by the OS", server.port > 0)
        check("allowlist entry is exact host and port", server.allowlistEntry == "127.0.0.1:${server.port}", server.allowlistEntry)

        val (okStatus, okBody) = request(server.port, "GET", "/")
        check("serves index.html at /", okStatus == 200 && okBody.contains("<h1>hello</h1>"), "status=$okStatus")
        check("index.html carries its content type", okBody.contains("Content-Type: text/html"))

        val (jsStatus, jsBody) = request(server.port, "GET", "/sub/app.js")
        check("serves a nested file", jsStatus == 200 && jsBody.contains("console.log(1)"))
        check("js carries javascript content type", jsBody.contains("text/javascript"))

        check("missing file is 404", request(server.port, "GET", "/nope.txt").first == 404)
        check("directory without index is 404", request(server.port, "GET", "/sub").first == 404)
        check("POST is refused", request(server.port, "POST", "/index.html").first == 405)

        // Traversal, four ways. Each must be 403 or 404, never 200.
        check("plain .. escape refused", request(server.port, "GET", "/../outside.txt").first != 200)
        check("deep .. escape refused", request(server.port, "GET", "/sub/../../outside.txt").first != 200)
        check("encoded %2e%2e escape refused", request(server.port, "GET", "/%2e%2e/outside.txt").first != 200)
        check("encoded slash escape refused", request(server.port, "GET", "/..%2foutside.txt").first != 200)
        if (symlinks) {
            val (symStatus, _) = request(server.port, "GET", "/escape.txt")
            check("symlink out of the workspace refused", symStatus == 403, "status=$symStatus")
        } else {
            println("skip  symlink escape (filesystem does not support symlinks here)")
        }

        // HEAD returns headers and no body.
        val (headStatus, headBody) = request(server.port, "HEAD", "/index.html")
        check("HEAD returns headers", headStatus == 200 && headBody.contains("Content-Length"))
        check("HEAD has no body", !headBody.contains("<h1>hello</h1>"))

        // A second listener is a second random port, and closing one does not touch the other.
        val other = WorkspacePreviewServer(root)
        check("a second session gets a different port", other.port != server.port)
        other.close()
        check("closing one listener leaves the other serving", request(server.port, "GET", "/").first == 200)
        check("closed listener refuses connections", runCatching { request(other.port, "GET", "/") }.isFailure)
    } finally {
        server.close()
    }
    check("after close, the port is gone", runCatching { request(server.port, "GET", "/") }.isFailure)

    println()
    println("preview listener: $checks checks, $failures failed")
    if (failures != 0) kotlin.system.exitProcess(1)
}

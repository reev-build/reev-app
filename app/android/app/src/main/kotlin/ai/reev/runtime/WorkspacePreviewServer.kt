package ai.reev.runtime

import java.io.BufferedOutputStream
import java.io.InputStream
import java.net.InetAddress
import java.net.ServerSocket
import java.net.Socket
import java.nio.file.Files
import java.nio.file.Path
import java.util.concurrent.atomic.AtomicBoolean

/**
 * A per-session development preview: one HTTP listener, created with the session and destroyed with
 * it, on a random loopback port, serving exactly one directory tree - that session's workspace.
 *
 * NOT the artifact preview server. The app's own second preview server on 127.0.0.2 was removed
 * deliberately on Dec 5, 2026 (decision 3) and HTML artifacts now render in an isolated WebView with
 * a random per-preview origin. This is a different thing with a different job: it exists so the agent
 * can look at a page it just built or at a dev server's static output, and it is never the app's
 * artifact surface. Do not merge the two, and do not start from the removed server's code.
 *
 * Why a listener of our own rather than allowing loopback generally: the allowlist entry it
 * publishes is exact - `127.0.0.1:<port>` - so the browser gains exactly one reachable local port
 * and the hub's port stays unreachable. The port is chosen by the OS, never fixed, never the hub's.
 *
 * Traversal is refused on the RESOLVED path: the request path is decoded, resolved against the root
 * and normalized, and a real path that escapes the root (including through a symlink) is refused.
 * String matching on ".." is not enough, because percent-encoding and symlinks both walk around it.
 *
 * Android-free on purpose: it compiles and runs on the JVM, so the refusals are tested.
 */
class WorkspacePreviewServer(
    root: Path,
    private val maxBytes: Long = 64L * 1024 * 1024,
) : AutoCloseable {
    private val rootReal: Path = root.toRealPath()
    private val server: ServerSocket = ServerSocket(0, 32, InetAddress.getByName("127.0.0.1"))
    private val running = AtomicBoolean(true)
    private val acceptThread: Thread

    /** The port the OS gave us. Random per session, never the hub's. */
    val port: Int = server.localPort

    /** The one allowlist entry this listener publishes: exact host and port, nothing else. */
    val allowlistEntry: String get() = "$LOOPBACK_HOST:$port"

    init {
        acceptThread = Thread({ acceptLoop() }, "workspace-preview-$port").also {
            it.isDaemon = true
            it.start()
        }
    }

    private fun acceptLoop() {
        while (running.get()) {
            val socket = try {
                server.accept()
            } catch (e: Exception) {
                return // closed
            }
            try {
                socket.use { handle(it) }
            } catch (e: Exception) {
                // One bad connection must not stop the listener.
            }
        }
    }

    private fun handle(socket: Socket) {
        socket.soTimeout = 5_000
        val input = socket.getInputStream()
        val out = BufferedOutputStream(socket.getOutputStream())
        val requestLine = readLine(input) ?: return
        var line: String?
        do { line = readLine(input) } while (!line.isNullOrEmpty()) // drain headers

        val parts = requestLine.split(' ')
        if (parts.size < 2) return refuse(out, 400, "bad request")
        val method = parts[0].uppercase()
        if (method != "GET" && method != "HEAD") return refuse(out, 405, "method not allowed")

        val target = parts[1].substringBefore('#').substringBefore('?')
        val path = try {
            java.net.URLDecoder.decode(target, "UTF-8")
        } catch (e: Exception) {
            return refuse(out, 400, "bad path encoding")
        }

        val resolved = resolveInsideRoot(path) ?: return refuse(out, 403, "path escapes the workspace")
        if (!Files.exists(resolved)) return refuse(out, 404, "not found")
        val real = try { resolved.toRealPath() } catch (e: Exception) { return refuse(out, 403, "unresolvable path") }
        if (!real.startsWith(rootReal)) return refuse(out, 403, "path escapes the workspace") // symlink
        if (Files.isDirectory(real)) {
            val index = real.resolve("index.html")
            if (!Files.isRegularFile(index)) return refuse(out, 404, "no index.html in that directory")
            return send(out, method, index)
        }
        if (!Files.isRegularFile(real)) return refuse(out, 404, "not a file")
        send(out, method, real)
    }

    /** Decodes, resolves and normalizes; null when the result leaves the root. */
    private fun resolveInsideRoot(path: String): Path? {
        val relative = path.trimStart('/')
        if (relative.isEmpty()) return rootReal.resolve("index.html")
        val candidate = try {
            rootReal.resolve(relative).normalize()
        } catch (e: Exception) {
            return null
        }
        return if (candidate.startsWith(rootReal)) candidate else null
    }

    private fun send(out: BufferedOutputStream, method: String, file: Path) {
        val size = Files.size(file)
        if (size > maxBytes) return refuse(out, 413, "file too large")
        val head = buildString {
            append("HTTP/1.1 200 OK\r\n")
            append("Content-Type: ${contentType(file)}\r\n")
            append("Content-Length: $size\r\n")
            append("Cache-Control: no-store\r\n")
            append("X-Content-Type-Options: nosniff\r\n")
            append("Connection: close\r\n\r\n")
        }
        out.write(head.toByteArray())
        if (method == "GET") Files.newInputStream(file).use { it.copyTo(out) }
        out.flush()
    }

    private fun refuse(out: BufferedOutputStream, code: Int, reason: String) {
        val body = "$code $reason\n".toByteArray()
        out.write(
            ("HTTP/1.1 $code ${statusText(code)}\r\nContent-Type: text/plain; charset=utf-8\r\n" +
                "Content-Length: ${body.size}\r\nConnection: close\r\n\r\n").toByteArray(),
        )
        out.write(body)
        out.flush()
    }

    private fun statusText(code: Int) = when (code) {
        400 -> "Bad Request"; 403 -> "Forbidden"; 404 -> "Not Found"
        405 -> "Method Not Allowed"; 413 -> "Payload Too Large"; else -> "Error"
    }

    private fun contentType(file: Path): String = when (file.fileName.toString().substringAfterLast('.', "").lowercase()) {
        "html", "htm" -> "text/html; charset=utf-8"
        "css" -> "text/css; charset=utf-8"
        "js", "mjs" -> "text/javascript; charset=utf-8"
        "json" -> "application/json"
        "svg" -> "image/svg+xml"
        "png" -> "image/png"
        "jpg", "jpeg" -> "image/jpeg"
        "webp" -> "image/webp"
        "gif" -> "image/gif"
        "woff2" -> "font/woff2"
        "wasm" -> "application/wasm"
        else -> "application/octet-stream"
    }

    private fun readLine(input: InputStream): String? {
        val sb = StringBuilder()
        while (true) {
            val b = input.read()
            if (b < 0) return if (sb.isEmpty()) null else sb.toString()
            if (b == '\n'.code) return sb.toString().trimEnd('\r')
            sb.append(b.toChar())
            if (sb.length > 8 * 1024) return null
        }
    }

    override fun close() {
        running.set(false)
        runCatching { server.close() }
        runCatching { acceptThread.join(1000) }
    }

    companion object {
        const val LOOPBACK_HOST = "127.0.0.1"
    }
}

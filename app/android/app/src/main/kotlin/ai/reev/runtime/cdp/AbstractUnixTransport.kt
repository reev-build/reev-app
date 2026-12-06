package ai.reev.runtime.cdp

import android.net.LocalSocket
import android.net.LocalSocketAddress

/**
 * The production transport this package's doc comment has been pointing at: the WebView's DevTools
 * server listens on an abstract-namespace unix socket, so the client reaches it with [LocalSocket]
 * and never needs a TCP port or an `adb forward`.
 *
 * [soTimeoutMs] bounds a read, because a socket that never answers must fail the caller's request
 * instead of hanging the browser command that asked for a screenshot. 0 keeps the old
 * block-forever behaviour for callers that want it.
 */
class AbstractUnixTransport(
    private val name: String,
    private val soTimeoutMs: Int = 0,
) : CdpTransport {
    private var socket: LocalSocket? = null
    private lateinit var input: java.io.InputStream
    private lateinit var output: java.io.OutputStream

    override fun connect() {
        val s = LocalSocket()
        if (soTimeoutMs > 0) s.soTimeout = soTimeoutMs
        s.connect(LocalSocketAddress(name, LocalSocketAddress.Namespace.ABSTRACT))
        socket = s
        input = s.inputStream
        output = s.outputStream
    }

    override fun read(buffer: ByteArray, offset: Int, length: Int): Int {
        val n = input.read(buffer, offset, length)
        if (n < 0) throw CdpClosed("end of stream")
        return n
    }

    override fun write(buffer: ByteArray) {
        output.write(buffer)
        output.flush()
    }

    override fun close() {
        val s = socket ?: return
        socket = null
        runCatching { s.close() }
    }
}

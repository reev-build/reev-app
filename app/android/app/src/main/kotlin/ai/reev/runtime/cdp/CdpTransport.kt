package ai.reev.runtime.cdp

import java.io.InputStream
import java.io.OutputStream

/**
 * Byte pipe to the WebView's DevTools server. The rest of the client never learns which one it got.
 *
 * Production is [AbstractUnixTransport], over a pipe the host opens (on Android a `LocalSocket` in
 * the abstract namespace, handed in as its Connector so this package stays Android-free and
 * JVM-testable); the harness uses [StreamTransport] over a loopback TCP socket, because the
 * WebSocket and session layers above this interface do not care what carries the bytes.
 */
interface CdpTransport {
    fun connect()

    /** Reads up to [len] bytes; returns -1 at end of stream. */
    fun read(buffer: ByteArray, offset: Int, length: Int): Int

    fun write(buffer: ByteArray)

    fun close()
}

/** End of stream or a closed socket, as its own class so callers can tell it from a protocol error. */
class CdpClosed(message: String) : Exception(message)

/** Anything that is not a well-formed frame or envelope. */
class CdpMalformed(message: String) : Exception(message)

/** The server answered with a CDP error object. [raw] is the error object as it arrived. */
class CdpProtocolError(val raw: String) : Exception(raw)

/** No answer within the deadline. */
class CdpTimeout(val method: String, val timeoutMs: Long) : Exception("timeout after ${timeoutMs}ms: $method")

/** A transport over two streams. Used by tests and by any byte pipe that is not a unix socket. */
class StreamTransport(private val input: InputStream, private val output: OutputStream) : CdpTransport {
    override fun connect() = Unit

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
        runCatching { input.close() }
        runCatching { output.close() }
    }
}

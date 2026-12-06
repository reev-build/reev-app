package ai.reev.runtime.cdp

import java.io.InputStream
import java.io.OutputStream

/**
 * The production transport: the byte pipe to the WebView's DevTools server, which on Android is an
 * abstract-namespace unix socket.
 *
 * The socket itself is Android's, so it is not opened here - the caller supplies a [Connector].
 * That keeps this file pure Kotlin, which is what lets the JVM harness drive it over a loopback
 * pair: a transport that can only run on a device is a transport nobody runs. The Android half is
 * one function in ReevBrowserHost.kt.
 */
class AbstractUnixTransport(
    private val name: String,
    private val connector: Connector,
    private val soTimeoutMs: Int = 0,
) : CdpTransport {

    /** Opens the pipe to [name]. Android's implementation is a LocalSocket; the harness uses TCP. */
    fun interface Connector {
        fun connect(name: String, soTimeoutMs: Int): Pipe
    }

    /** A connected pipe, plus the one thing its streams cannot do: close the socket itself. */
    class Pipe(
        val input: InputStream,
        val output: OutputStream,
        val closeSocket: () -> Unit = {},
    )

    private var pipe: Pipe? = null

    override fun connect() {
        pipe = connector.connect(name, soTimeoutMs)
    }

    override fun read(buffer: ByteArray, offset: Int, length: Int): Int {
        val p = pipe ?: throw CdpClosed("transport is not connected")
        val n = p.input.read(buffer, offset, length)
        if (n < 0) throw CdpClosed("end of stream")
        return n
    }

    override fun write(buffer: ByteArray) {
        val p = pipe ?: throw CdpClosed("transport is not connected")
        p.output.write(buffer)
        p.output.flush()
    }

    override fun close() {
        val p = pipe ?: return
        pipe = null
        runCatching { p.input.close() }
        runCatching { p.output.close() }
        runCatching { p.closeSocket() }
    }
}

package ai.reev.runtime.cdp

import java.io.ByteArrayOutputStream
import java.security.MessageDigest
import java.util.Base64
import java.util.Random

/**
 * The WebSocket layer the DevTools server requires: an HTTP upgrade with a `Host: localhost` header
 * (the server rejects any other host) and RFC 6455 framing with client-side masking.
 *
 * Text messages carry CDP JSON. Continuation, ping, pong and close are handled here so the session
 * layer only ever sees whole messages or a clean close.
 */
class CdpWebSocket(
    private val transport: CdpTransport,
    private val path: String,
    private val host: String = "localhost",
    private val random: Random = Random(),
) {
    private val handshakeKey: String = ByteArray(16).also { random.nextBytes(it) }.let {
        Base64.getEncoder().encodeToString(it)
    }

    /** Sends the upgrade request and reads the response head. Throws [CdpMalformed] on a bad accept. */
    fun handshake() {
        val request = buildString {
            append("GET $path HTTP/1.1\r\n")
            append("Host: $host\r\n")
            append("Upgrade: websocket\r\n")
            append("Connection: Upgrade\r\n")
            append("Sec-WebSocket-Key: $handshakeKey\r\n")
            append("Sec-WebSocket-Version: 13\r\n")
            append("\r\n")
        }
        transport.write(request.toByteArray(Charsets.US_ASCII))
        val head = readHttpHead()
        val status = head.lineSequence().firstOrNull() ?: throw CdpMalformed("empty handshake response")
        if (!status.contains(" 101")) throw CdpMalformed("upgrade refused: $status")
        val accept = head.lineSequence()
            .firstOrNull { it.lowercase().startsWith("sec-websocket-accept:") }
            ?.substringAfter(':')?.trim()
            ?: throw CdpMalformed("no Sec-WebSocket-Accept in handshake")
        if (accept != expectedAccept(handshakeKey)) throw CdpMalformed("bad Sec-WebSocket-Accept: $accept")
    }

    fun sendText(text: String) = writeFrame(OP_TEXT, text.toByteArray(Charsets.UTF_8))

    fun sendClose(code: Int = 1000) {
        val payload = byteArrayOf(((code shr 8) and 0xff).toByte(), (code and 0xff).toByte())
        runCatching { writeFrame(OP_CLOSE, payload) }
    }

    /** Next whole text/binary message, or null once the peer has closed. */
    fun readMessage(): String? {
        val payload = ByteArrayOutputStream()
        var first = true
        while (true) {
            val frame = readFrame()
            when (frame.opcode) {
                OP_PING -> { writeFrame(OP_PONG, frame.payload); continue }
                OP_PONG -> continue
                OP_CLOSE -> { runCatching { writeFrame(OP_CLOSE, frame.payload) }; return null }
                OP_TEXT, OP_BINARY -> {
                    if (!first) throw CdpMalformed("new data frame inside a fragmented message")
                    payload.write(frame.payload)
                    if (frame.fin) return payload.toString("UTF-8")
                    first = false
                }
                OP_CONTINUATION -> {
                    if (first) throw CdpMalformed("continuation frame with nothing to continue")
                    payload.write(frame.payload)
                    if (frame.fin) return payload.toString("UTF-8")
                }
                else -> throw CdpMalformed("unknown opcode ${frame.opcode}")
            }
        }
    }

    private class Frame(val fin: Boolean, val opcode: Int, val payload: ByteArray)

    private fun readFrame(): Frame {
        val b0 = readByte()
        val b1 = readByte()
        val b0i = b0.toInt() and 0xff
        val b1i = b1.toInt() and 0xff
        val fin = (b0i and 0x80) != 0
        val opcode = b0i and 0x0f
        if ((b0i and 0x70) != 0) throw CdpMalformed("reserved bits set")
        val masked = (b1i and 0x80) != 0
        var len = (b1i and 0x7f).toLong()
        if (len == 126L) {
            len = ((readByte().toLong() shl 8) or readByte().toLong())
        } else if (len == 127L) {
            len = 0
            repeat(8) { len = (len shl 8) or readByte().toLong() }
        }
        if (len < 0 || len > MAX_FRAME) throw CdpMalformed("frame too large: $len")
        val mask = if (masked) ByteArray(4).also { readFully(it) } else null
        val payload = ByteArray(len.toInt())
        readFully(payload)
        if (mask != null) for (i in payload.indices) payload[i] = (payload[i].toInt() xor mask[i % 4].toInt()).toByte()
        return Frame(fin, opcode, payload)
    }

    private fun writeFrame(opcode: Int, payload: ByteArray) {
        val out = ByteArrayOutputStream()
        out.write(0x80 or opcode) // FIN + opcode
        // The mask bit lives IN the length byte (RFC 6455 5.2). Writing it as its own byte shifts
        // every masked byte by one - the fake server caught exactly that.
        when {
            payload.size < 126 -> out.write(0x80 or payload.size)
            payload.size <= 0xffff -> {
                out.write(0x80 or 126)
                out.write((payload.size shr 8) and 0xff); out.write(payload.size and 0xff)
            }
            else -> {
                out.write(0x80 or 127)
                for (shift in 56 downTo 0 step 8) out.write(((payload.size.toLong() shr shift) and 0xff).toInt())
            }
        }
        val mask = ByteArray(4).also { random.nextBytes(it) }
        out.write(mask)
        for (i in payload.indices) out.write((payload[i].toInt() xor mask[i % 4].toInt()) and 0xff)
        transport.write(out.toByteArray())
    }

    private fun readHttpHead(): String {
        val sb = StringBuilder()
        while (!sb.endsWith("\r\n\r\n")) {
            if (sb.length > 16 * 1024) throw CdpMalformed("handshake head too large")
            sb.append(readByte().toInt().toChar())
        }
        return sb.toString()
    }

    private fun readByte(): Byte {
        val one = ByteArray(1)
        readFully(one)
        return one[0]
    }

    private fun readFully(into: ByteArray) {
        var off = 0
        while (off < into.size) {
            val n = transport.read(into, off, into.size - off)
            if (n <= 0) throw CdpClosed("stream ended mid-frame")
            off += n
        }
    }

    companion object {
        private const val OP_CONTINUATION = 0x0
        private const val OP_TEXT = 0x1
        private const val OP_BINARY = 0x2
        private const val OP_CLOSE = 0x8
        private const val OP_PING = 0x9
        private const val OP_PONG = 0xa
        private const val MAX_FRAME = 32L * 1024 * 1024
        private const val GUID = "258EAFA5-E914-47DA-95CA-C5AB0DC85B11"

        /** RFC 6455 accept value, exposed so a fake server in tests can answer correctly. */
        fun expectedAccept(key: String): String {
            val sha1 = MessageDigest.getInstance("SHA-1").digest((key + GUID).toByteArray(Charsets.US_ASCII))
            return Base64.getEncoder().encodeToString(sha1)
        }
    }
}

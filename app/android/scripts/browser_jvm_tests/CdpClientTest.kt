import ai.reev.runtime.cdp.*
import java.io.ByteArrayOutputStream
import java.net.ServerSocket
import java.net.Socket
import java.util.concurrent.CountDownLatch
import java.util.concurrent.TimeUnit

// JVM test for the CDP client: envelope parsing, WebSocket framing and the session, against a fake
// server that speaks the same framing over loopback TCP. The abstract unix socket itself is the
// only part this cannot cover, and that is stated rather than implied.

private var failures = 0
private var checks = 0

private fun check(name: String, cond: Boolean, detail: String = "") {
    checks++
    if (!cond) { failures++; println("FAIL  $name${if (detail.isEmpty()) "" else "  ($detail)"}") }
    else println("ok    $name")
}

private fun checkThrows(name: String, expected: Class<out Throwable>, body: () -> Unit) {
    try {
        body(); check(name, false, "no exception")
    } catch (e: Throwable) {
        check(name, expected.isInstance(e), "got ${e::class.simpleName}: ${e.message}")
    }
}

// ---- fake server ------------------------------------------------------------------------------

private class FakeServer(val onConnected: (Conn) -> Unit) : AutoCloseable {
    private val server = ServerSocket(0)
    val port: Int get() = server.localPort
    private val done = CountDownLatch(1)

    fun start() {
        Thread({
            try {
                server.accept().use { s -> Conn(s).use { onConnected(it) } }
            } catch (e: Exception) {
                // the client closing first is a normal end for several scenarios
            } finally { done.countDown() }
        }, "fake-server").also { it.isDaemon = true; it.start() }
    }

    fun await() { done.await(5, TimeUnit.SECONDS) }
    override fun close() { runCatching { server.close() } }
}

private class Conn(private val s: Socket) : AutoCloseable {
    private val input = s.getInputStream()
    private val output = s.getOutputStream()

    fun readHandshake(): String {
        val sb = StringBuilder()
        while (!sb.endsWith("\r\n\r\n")) {
            val b = input.read()
            if (b < 0) break
            sb.append(b.toChar())
        }
        return sb.toString()
    }

    fun acceptHandshake(): String {
        val head = readHandshake()
        val key = head.lineSequence().first { it.lowercase().startsWith("sec-websocket-key:") }
            .substringAfter(':').trim()
        val accept = CdpWebSocket.expectedAccept(key)
        output.write((
            "HTTP/1.1 101 Switching Protocols\r\n" +
                "Upgrade: websocket\r\nConnection: Upgrade\r\n" +
                "Sec-WebSocket-Accept: $accept\r\n\r\n").toByteArray())
        output.flush()
        return head
    }

    /** One client frame, unmasked. */
    fun readFrame(): Pair<Int, ByteArray> {
        val b0 = input.read(); val b1 = input.read()
        var len = b1 and 0x7f
        if (len == 126) len = (input.read() shl 8) or input.read()
        val mask = ByteArray(4)
        var mo = 0
        while (mo < 4) { val n = input.read(mask, mo, 4 - mo); if (n < 0) break; mo += n }
        val payload = ByteArray(len)
        var off = 0
        while (off < len) { val n = input.read(payload, off, len - off); if (n < 0) break; off += n }
        for (i in payload.indices) payload[i] = (payload[i].toInt() xor mask[i % 4].toInt()).toByte()
        return (b0 and 0x0f) to payload
    }

    fun sendText(text: String) {
        val p = text.toByteArray()
        val out = ByteArrayOutputStream()
        out.write(0x81)
        when {
            p.size < 126 -> out.write(p.size)
            else -> { out.write(126); out.write((p.size shr 8) and 0xff); out.write(p.size and 0xff) }
        }
        out.write(p)
        output.write(out.toByteArray()); output.flush()
    }

    /** Deliberately invalid: reserved bits set. */
    fun sendMalformed() {
        output.write(byteArrayOf((0xF1).toByte(), 0x00)); output.flush()
    }

    /** Answer a plain HTTP request (the /json/list probe) and hang up, as the DevTools server does. */
    fun sendHttp(body: String) {
        val bytes = body.toByteArray()
        output.write(("HTTP/1.1 200 OK\r\nContent-Type: application/json\r\n" +
            "Content-Length: ${bytes.size}\r\nConnection: close\r\n\r\n").toByteArray())
        output.write(bytes); output.flush()
    }

    override fun close() = s.close()
}

private fun connect(port: Int): CdpSession {
    val sock = Socket("127.0.0.1", port)
    val t = StreamTransport(sock.getInputStream(), sock.getOutputStream())
    val ws = CdpWebSocket(t, "/devtools/page/test")
    ws.handshake()
    val session = CdpSession(ws, timeoutMs = 2000, listener = events)
    session.start()
    return session
}

private val seenEvents = mutableListOf<String>()
private val events = object : CdpSession.Listener {
    override fun onEvent(method: String, text: String) { synchronized(seenEvents) { seenEvents.add(method) } }
}

fun main() {
    // ---- envelope ---------------------------------------------------------------------------
    val resp = """{"id":7,"result":{"frameTree":{"frame":{"id":"x"}}}}"""
    check("envelope id", CdpEnvelope.id(resp) == 7L)
    check("envelope method is null for a response", CdpEnvelope.method(resp) == null)
    check("envelope keeps result raw", CdpEnvelope.result(resp)!!.contains("\"frameTree\""))
    val evt = """{"method":"Page.loadEventFired","params":{"timestamp":12.5}}"""
    check("envelope method for an event", CdpEnvelope.method(evt) == "Page.loadEventFired")
    check("envelope id is null for an event", CdpEnvelope.id(evt) == null)
    check("envelope detects an error", CdpEnvelope.isError("""{"id":1,"error":{"code":-32000,"message":"nope"}}"""))
    check("envelope escapes", CdpEnvelope.topLevel("""{"m":"a\"b\\c\u0041"}""")["m"] == "a\"b\\cA")
    check("nested id does not win", CdpEnvelope.id("""{"method":"X","params":{"id":99}}""") == null)
    checkThrows("envelope rejects a non-object", CdpMalformed::class.java) { CdpEnvelope.topLevel("[1,2]") }

    // ---- 1. normal round trip ---------------------------------------------------------------
    val s1 = FakeServer { c ->
        c.acceptHandshake()
        val (op, payload) = c.readFrame()
        check("client frame is text", op == 0x1, "opcode=$op")
        check("request carries the method", String(payload).contains("\"method\":\"Page.enable\""), "payload=" + String(payload))
        c.sendText("""{"id":1,"result":{"ok":true}}""")
        c.readFrame() // the close frame
    }
    s1.start()
    run {
        val session = connect(s1.port)
        val result = session.call("Page.enable")
        check("round trip returns the result", result.contains("\"ok\":true"), result)
        session.close()
    }
    s1.await(); s1.close()

    // ---- 2. an event arrives between the request and its response ---------------------------
    val s2 = FakeServer { c ->
        c.acceptHandshake()
        c.readFrame()
        c.sendText("""{"method":"Page.loadEventFired","params":{}}""")
        c.sendText("""{"id":1,"result":{"value":2}}""")
        c.readFrame()
    }
    s2.start()
    run {
        synchronized(seenEvents) { seenEvents.clear() }
        val session = connect(s2.port)
        val result = session.call("Page.navigate")
        check("event between request and response does not steal it", result.contains("\"value\":2"), result)
        check("the event reached the listener", synchronized(seenEvents) { seenEvents.contains("Page.loadEventFired") })
        session.close()
    }
    s2.await(); s2.close()

    // ---- 3. the server closes mid-request ---------------------------------------------------
    val s3 = FakeServer { c ->
        c.acceptHandshake()
        c.readFrame()
        c.close() // no answer at all
    }
    s3.start()
    run {
        val session = connect(s3.port)
        checkThrows("close mid-request surfaces as CdpClosed", CdpClosed::class.java) { session.call("Page.enable") }
        session.close()
    }
    s3.await(); s3.close()

    // ---- 4. a malformed frame ---------------------------------------------------------------
    val s4 = FakeServer { c ->
        c.acceptHandshake()
        c.readFrame()
        c.sendMalformed()
        Thread.sleep(100)
        c.close()
    }
    s4.start()
    run {
        val session = connect(s4.port)
        checkThrows("malformed frame surfaces as CdpMalformed", CdpMalformed::class.java) { session.call("Page.enable") }
        session.close()
    }
    s4.await(); s4.close()

    // ---- 5. a protocol error is not a transport error ---------------------------------------
    val s5 = FakeServer { c ->
        c.acceptHandshake()
        c.readFrame()
        c.sendText("""{"id":1,"error":{"code":-32601,"message":"'Foo.bar' wasn't found"}}""")
        c.readFrame()
    }
    s5.start()
    run {
        val session = connect(s5.port)
        checkThrows("protocol error surfaces as CdpProtocolError", CdpProtocolError::class.java) { session.call("Foo.bar") }
        session.close()
    }
    s5.await(); s5.close()

    // ---- 6. a timeout is its own class ------------------------------------------------------
    val s6 = FakeServer { c ->
        c.acceptHandshake()
        c.readFrame()
        Thread.sleep(3000) // longer than the session timeout
        runCatching { c.close() }
    }
    s6.start()
    run {
        val session = connect(s6.port)
        checkThrows("no answer surfaces as CdpTimeout", CdpTimeout::class.java) { session.call("Page.enable") }
        session.close()
    }
    s6.await(); s6.close()

    // ---- 7. the production transport is a seam, so it can be driven from here ----------------
    // AbstractUnixTransport cannot open an Android LocalSocket on a plain JVM, which is why the
    // socket is injected rather than created inside it: this exercises the real class over a
    // loopback pipe, including the close that has to reach the socket rather than just the streams.
    val s7 = FakeServer { c ->
        c.acceptHandshake()
        c.readFrame()
        c.sendText("""{"id":1,"result":{"via":"connector"}}""")
        c.readFrame()
    }
    s7.start()
    run {
        val sock = Socket("127.0.0.1", s7.port)
        val transport = AbstractUnixTransport(
            "unused-by-the-fake-server",
            AbstractUnixTransport.Connector { _, _ ->
                AbstractUnixTransport.Pipe(sock.getInputStream(), sock.getOutputStream()) { sock.close() }
            },
        )
        transport.connect()
        val ws = CdpWebSocket(transport, "/devtools/page/test")
        ws.handshake()
        val session = CdpSession(ws, timeoutMs = 2000)
        session.start()
        val result = session.call("Page.enable")
        check("AbstractUnixTransport carries a session over an injected pipe",
            result.contains("\"via\":\"connector\""), result)
        session.close()
        // session.close() sends the close frame; it is the transport's close that has to reach the
        // socket itself, which is the part a streams-only transport cannot do.
        transport.close()
        check("closing the transport closes the socket the connector opened", sock.isClosed)
    }
    s7.await(); s7.close()

    // ---- 8. target discovery: /json/list, parsed without Android's org.json ------------------
    // WebViewDevtools is in the JVM-tested set, so it has to work with nothing but the JDK. That
    // is the property this covers: the parsing is CdpEnvelope's, not org.json's.
    val list = """[{"id":"AA11","url":"https://a.example/","title":"A","type":"page"},""" +
        """{"id":"BB22","url":"https://b.example/x","title":"B","type":"page"}]"""
    val s8 = FakeServer { c ->
        c.readHandshake()
        c.sendHttp(list)
    }
    s8.start()
    run {
        val sock = Socket("127.0.0.1", s8.port)
        val t = StreamTransport(sock.getInputStream(), sock.getOutputStream())
        val targets = WebViewDevtools.targets(t)
        check("devtools list parses every target", targets.size == 2, targets.toString())
        check("devtools target ids and urls",
            targets[0].id == "AA11" && targets[1].id == "BB22" && targets[1].url == "https://b.example/x",
            targets.toString())
        runCatching { t.close() }
        runCatching { sock.close() }
    }
    s8.await(); s8.close()

    // ---- 9. targetFor picks by url, and falls back to the only target ------------------------
    val s9 = FakeServer { c ->
        c.readHandshake()
        c.sendHttp(list)
    }
    s9.start()
    run {
        val sock = Socket("127.0.0.1", s9.port)
        val t = StreamTransport(sock.getInputStream(), sock.getOutputStream())
        val picked = WebViewDevtools.targetFor(t, "https://b.example/x")
        check("targetFor picks the target whose url matches", picked?.id == "BB22", picked.toString())
        runCatching { t.close() }
        runCatching { sock.close() }
    }
    s9.await(); s9.close()

    println()
    println("cdp client: $checks checks, $failures failed")
    if (failures != 0) kotlin.system.exitProcess(1)
}

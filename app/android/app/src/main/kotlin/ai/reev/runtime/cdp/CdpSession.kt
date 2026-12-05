package ai.reev.runtime.cdp

import java.util.concurrent.ArrayBlockingQueue
import java.util.concurrent.ConcurrentHashMap
import java.util.concurrent.TimeUnit
import java.util.concurrent.atomic.AtomicLong

/**
 * Request/response correlation and event demux over one [CdpWebSocket].
 *
 * Each error class is distinct on purpose: a caller that cannot tell a protocol error from a dead
 * socket ends up retrying the wrong thing. [CdpProtocolError] means the page or the engine said no;
 * [CdpClosed] means the transport is gone; [CdpTimeout] means nobody answered; [CdpMalformed] means
 * we could not read what came back.
 *
 * Results are handed back as raw JSON text: the Rust engine owns the serde types, this side only
 * routes.
 */
class CdpSession(
    private val ws: CdpWebSocket,
    private val timeoutMs: Long = 15_000,
    private val listener: Listener? = null,
) {
    interface Listener {
        fun onEvent(method: String, text: String)
    }

    private val nextId = AtomicLong(1)
    private val pending = ConcurrentHashMap<Long, ArrayBlockingQueue<Any>>()

    @Volatile private var failure: Exception? = null
    @Volatile private var closed = false
    private var reader: Thread? = null

    /** Starts the reader thread. Safe to call once. */
    fun start() {
        if (reader != null) return
        reader = Thread({ readLoop() }, "cdp-reader").also { it.isDaemon = true; it.start() }
    }

    /**
     * Sends one command and waits for its answer. Returns the `result` member as JSON text (or
     * "{}" when the command legitimately has no result).
     */
    fun call(method: String, paramsJson: String = "{}"): String {
        failure?.let { throw it }
        if (closed) throw CdpClosed("session closed")
        val id = nextId.getAndIncrement()
        val slot = ArrayBlockingQueue<Any>(1)
        pending[id] = slot
        try {
            ws.sendText("""{"id":$id,"method":"$method","params":$paramsJson}""")
            val outcome = slot.poll(timeoutMs, TimeUnit.MILLISECONDS)
                ?: throw CdpTimeout(method, timeoutMs)
            return when (outcome) {
                is String -> outcome
                is Exception -> throw outcome
                else -> "{}"
            }
        } finally {
            pending.remove(id)
        }
    }

    fun close() {
        closed = true
        runCatching { ws.sendClose() }
    }

    private fun readLoop() {
        try {
            while (true) {
                val text = ws.readMessage() ?: break
                dispatch(text)
            }
            // A clean close is still a close: anything waiting must not hang.
            failure = CdpClosed("devtools server closed the connection")
        } catch (e: Exception) {
            failure = when (e) {
                is CdpMalformed, is CdpClosed -> e
                // A reset or a broken pipe is the transport dying, not a bad frame: reporting it
                // as malformed would send the caller looking for a protocol bug that is not there.
                is java.io.IOException -> CdpClosed("transport failed: ${e.message}")
                else -> CdpMalformed("reader failed: ${e.message}")
            }
        } finally {
            closed = true
            val err = failure ?: CdpClosed("connection closed")
            for ((_, slot) in pending) slot.offer(err)
        }
    }

    private fun dispatch(text: String) {
        val id = CdpEnvelope.id(text)
        if (id != null) {
            val slot = pending[id] ?: return // answer to a call that already timed out
            if (CdpEnvelope.isError(text)) slot.offer(CdpProtocolError(CdpEnvelope.error(text) ?: text))
            else slot.offer(CdpEnvelope.result(text) ?: "{}")
            return
        }
        val method = CdpEnvelope.method(text) ?: return // neither a response nor an event
        listener?.onEvent(method, text)
    }
}

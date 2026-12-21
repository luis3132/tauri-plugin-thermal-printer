package com.luis3132.thermal_printer

/**
 * Reads the real-time status (`DLE EOT 1` to `4`) over any connection. The answers are
 * interpreted in Rust (see `src/status.rs`).
 */
internal object PrinterStatusReader {

    /** Takes the place of an answer that did not arrive. */
    const val NO_REPLY = -1
    private const val REQUESTS = 4
    private const val REPLY_TIMEOUT_MS = 1500L
    private const val POLL_INTERVAL_MS = 10L

    /**
     * [send] writes a request and [receive] returns what has arrived, empty if nothing.
     * The answers do not say which request they belong to, so they go one at a time.
     */
    fun read(
        replyTimeoutMs: Long = REPLY_TIMEOUT_MS,
        send: (ByteArray) -> Unit,
        receive: () -> ByteArray
    ): List<Int> = (1..REQUESTS).map { request ->
        send(byteArrayOf(0x10, 0x04, request.toByte()))
        waitForReply(replyTimeoutMs, receive)
    }

    private fun waitForReply(timeoutMs: Long, receive: () -> ByteArray): Int {
        val deadline = System.nanoTime() + timeoutMs * 1_000_000
        while (System.nanoTime() < deadline) {
            val reply = receive().map { it.toInt() and 0xFF }.firstOrNull(::isReply)
            if (reply != null) return reply
            Thread.sleep(POLL_INTERVAL_MS)
        }
        return NO_REPLY
    }

    /** Every answer has these bits fixed, which tells it from other data. */
    private fun isReply(byte: Int) = byte and 0b1001_0011 == 0b0001_0010
}

package com.luis3132.thermal_printer

import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertEquals
import org.junit.Test

class PrinterStatusReaderTest {

    private fun bytes(vararg values: Int) = values.map { it.toByte() }.toByteArray()

    /** A printer that answers each request with what [answers] has for it. */
    private fun read(answers: Map<Int, ByteArray>): List<Int> {
        var pending = ByteArray(0)
        return PrinterStatusReader.read(
            replyTimeoutMs = 50,
            send = { request ->
                assertArrayEquals(bytes(0x10, 0x04), request.copyOf(2))
                pending = answers[request[2].toInt()] ?: ByteArray(0)
            },
            receive = { pending.also { pending = ByteArray(0) } }
        )
    }

    @Test
    fun returnsTheAnswersInOrder() {
        val answers = mapOf(
            1 to bytes(0x16), 2 to bytes(0x12), 3 to bytes(0x12), 4 to bytes(0x72)
        )
        assertEquals(listOf(0x16, 0x12, 0x12, 0x72), read(answers))
    }

    @Test
    fun unansweredRequestsDoNotStopTheRest() {
        val none = PrinterStatusReader.NO_REPLY
        assertEquals(listOf(0x12, none, none, 0x1E), read(mapOf(1 to bytes(0x12), 4 to bytes(0x1E))))
    }

    @Test
    fun ignoresOtherDataFromThePrinter() {
        // XON and the start of an automatic status report come first.
        val answers = (1..4).associateWith { bytes(0x11, 0x14, 0x00, 0x12) }
        assertEquals(listOf(0x12, 0x12, 0x12, 0x12), read(answers))
    }
}

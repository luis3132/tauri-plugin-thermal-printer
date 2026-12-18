package com.luis3132.thermal_printer

import java.io.ByteArrayOutputStream
import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertEquals
import org.junit.Assert.assertThrows
import org.junit.Test

class UsbPrinterTest {

    private val data = ByteArray(UsbPrinter.CHUNK_SIZE * 2 + 100) { it.toByte() }

    @Test
    fun sendsEverythingInOrder() {
        val sizes = mutableListOf<Int>()
        val received = ByteArrayOutputStream()
        UsbPrinter.sendInChunks(data) { chunk ->
            sizes += chunk.size
            received.write(chunk)
            chunk.size
        }
        assertEquals(listOf(UsbPrinter.CHUNK_SIZE, UsbPrinter.CHUNK_SIZE, 100), sizes)
        assertArrayEquals(data, received.toByteArray())
    }

    @Test
    fun partialTransfersContinueWhereTheyStopped() {
        val received = ByteArrayOutputStream()
        UsbPrinter.sendInChunks(data) { chunk ->
            val accepted = minOf(chunk.size, 1000)
            received.write(chunk, 0, accepted)
            accepted
        }
        assertArrayEquals(data, received.toByteArray())
    }

    @Test(timeout = 5_000)
    fun aTransferWithoutProgressFailsInsteadOfLooping() {
        for (result in listOf(0, -1)) {
            var calls = 0
            val error = assertThrows(IllegalStateException::class.java) {
                UsbPrinter.sendInChunks(data) { chunk -> if (calls++ == 0) chunk.size else result }
            }
            assertEquals(2, calls)
            assertEquals(
                "USB transfer failed after ${UsbPrinter.CHUNK_SIZE} of ${data.size} bytes (result $result)",
                error.message
            )
        }
    }
}

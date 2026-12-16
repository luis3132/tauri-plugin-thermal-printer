package com.luis3132.thermal_printer

import org.junit.Assert.assertEquals
import org.junit.Test

class BluetoothPrinterTest {

    @Test
    fun smallJobsWaitTheMinimum() {
        assertEquals(BluetoothPrinter.MIN_DRAIN_MS, BluetoothPrinter.drainTimeoutMs(0))
    }

    @Test
    fun waitGrowsWithJobSize() {
        // 1 s base + 1 ms per 5 bytes (5 000 bytes/s), linear.
        assertEquals(1_999L, BluetoothPrinter.drainTimeoutMs(4_999))
        assertEquals(2_000L, BluetoothPrinter.drainTimeoutMs(5_000))
        assertEquals(11_000L, BluetoothPrinter.drainTimeoutMs(50_000))
    }

    @Test
    fun waitIsCapped() {
        assertEquals(BluetoothPrinter.MAX_DRAIN_MS, BluetoothPrinter.drainTimeoutMs(95_000))
        assertEquals(BluetoothPrinter.MAX_DRAIN_MS, BluetoothPrinter.drainTimeoutMs(10_000_000))
    }
}

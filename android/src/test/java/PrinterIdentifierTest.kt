package com.luis3132.thermal_printer

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertThrows
import org.junit.Assert.assertTrue
import org.junit.Test

class PrinterIdentifierTest {

    // ── route ────────────────────────────────────────────────────

    @Test
    fun routesUsbIdentifiers() {
        assertEquals(
            PrinterIdentifier.Target.Usb("VID:1155/PID:22339"),
            PrinterIdentifier.route("VID:1155/PID:22339")
        )
    }

    @Test
    fun routesMacAddressesToBluetooth() {
        assertEquals(
            PrinterIdentifier.Target.BluetoothMac("00:11:22:AA:bb:CC"),
            PrinterIdentifier.route("00:11:22:AA:bb:CC")
        )
    }

    @Test
    fun routesAnythingElseToBluetoothByName() {
        assertEquals(
            PrinterIdentifier.Target.BluetoothName("PT-210"),
            PrinterIdentifier.route("PT-210")
        )
    }

    @Test
    fun onlyBluetoothTargetsNeedTheBluetoothPermission() {
        assertTrue(PrinterIdentifier.isBluetooth("00:11:22:33:44:55"))
        assertTrue(PrinterIdentifier.isBluetooth("PT-210"))
        assertFalse(PrinterIdentifier.isBluetooth("VID:1/PID:2"))
    }

    // ── parseUsb ─────────────────────────────────────────────────

    @Test
    fun parsesUsbVendorAndProductIds() {
        assertEquals(1155 to 22339, PrinterIdentifier.parseUsb("VID:1155/PID:22339"))
        assertEquals(1 to 2, PrinterIdentifier.parseUsb("VID: 1 /PID: 2 "))
    }

    @Test
    fun rejectsMalformedUsbIdentifiers() {
        for (bad in listOf("VID:1155", "VID:abc/PID:1", "VID:1/PID:", "")) {
            val error = assertThrows(IllegalArgumentException::class.java) {
                PrinterIdentifier.parseUsb(bad)
            }
            assertEquals("Invalid USB identifier: $bad", error.message)
        }
    }

    // ── network ──────────────────────────────────────────────────

    @Test
    fun networkIdentifiersBracketIpv6Addresses() {
        assertEquals("192.168.1.50:9100", PrinterIdentifier.network("192.168.1.50", 9100))
        assertEquals("[fe80::1%wlan0]:9100", PrinterIdentifier.network("fe80::1%wlan0", 9100))
    }
}

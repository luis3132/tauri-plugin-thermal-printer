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
    fun routesIpv4WithPortToNetwork() {
        assertEquals(
            PrinterIdentifier.Target.Network("192.168.1.50:9100"),
            PrinterIdentifier.route("192.168.1.50:9100")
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
        // Not a valid network identifier (no port, hostname): treated as a device name.
        assertEquals(
            PrinterIdentifier.Target.BluetoothName("192.168.1.50"),
            PrinterIdentifier.route("192.168.1.50")
        )
        assertEquals(
            PrinterIdentifier.Target.BluetoothName("printer.local:9100"),
            PrinterIdentifier.route("printer.local:9100")
        )
    }

    @Test
    fun onlyBluetoothTargetsNeedTheBluetoothPermission() {
        assertTrue(PrinterIdentifier.isBluetooth("00:11:22:33:44:55"))
        assertTrue(PrinterIdentifier.isBluetooth("PT-210"))
        assertFalse(PrinterIdentifier.isBluetooth("VID:1/PID:2"))
        assertFalse(PrinterIdentifier.isBluetooth("10.0.0.7:9100"))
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

    // ── parseNetwork ─────────────────────────────────────────────

    @Test
    fun parsesNetworkHostAndPort() {
        assertEquals("192.168.1.50" to 9100, PrinterIdentifier.parseNetwork("192.168.1.50:9100"))
    }

    @Test
    fun rejectsNetworkIdentifiersWithoutANumericPort() {
        for (bad in listOf("192.168.1.50", "192.168.1.50:", "host:port")) {
            assertThrows(IllegalArgumentException::class.java) {
                PrinterIdentifier.parseNetwork(bad)
            }
        }
    }
}

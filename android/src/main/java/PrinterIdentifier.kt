package com.luis3132.thermal_printer

/**
 * Pure parsing of the printer identifiers produced by [PrinterDiscovery], kept free of
 * Android APIs so it can be unit-tested on the JVM.
 *
 * Formats: `"VID:<vendorId>/PID:<productId>"` (USB, decimal), `"<ipv4>:<port>"` (network)
 * and a MAC address or a paired device's name (Bluetooth).
 */
internal object PrinterIdentifier {

    private val macRegex = Regex("^([0-9A-Fa-f]{2}:){5}[0-9A-Fa-f]{2}$")
    private val networkRegex = Regex("^\\d{1,3}(\\.\\d{1,3}){3}:\\d+$")

    /** Transport an identifier is routed to. */
    sealed class Target {
        data class Usb(val identifier: String) : Target()
        data class Network(val identifier: String) : Target()
        data class BluetoothMac(val address: String) : Target()
        /** Not a MAC: resolved against the paired devices by name when printing. */
        data class BluetoothName(val name: String) : Target()
    }

    fun route(identifier: String): Target = when {
        identifier.startsWith("VID:") -> Target.Usb(identifier)
        networkRegex.matches(identifier) -> Target.Network(identifier)
        macRegex.matches(identifier) -> Target.BluetoothMac(identifier)
        else -> Target.BluetoothName(identifier)
    }

    /** Anything that is neither USB nor network is handled as Bluetooth. */
    fun isBluetooth(identifier: String): Boolean = when (route(identifier)) {
        is Target.BluetoothMac, is Target.BluetoothName -> true
        else -> false
    }

    /** `"VID:1234/PID:5678"` → `(1234, 5678)`. */
    fun parseUsb(identifier: String): Pair<Int, Int> {
        try {
            val parts = identifier.removePrefix("VID:").split("/PID:")
            return parts[0].trim().toInt() to parts[1].trim().toInt()
        } catch (e: Exception) {
            throw IllegalArgumentException("Invalid USB identifier: $identifier")
        }
    }

    /** `"192.168.1.50:9100"` → `("192.168.1.50", 9100)`. */
    fun parseNetwork(identifier: String): Pair<String, Int> {
        val host = identifier.substringBeforeLast(':')
        val port = identifier.substringAfterLast(':').toIntOrNull()
            ?: throw IllegalArgumentException("Invalid network identifier: $identifier")
        return host to port
    }
}

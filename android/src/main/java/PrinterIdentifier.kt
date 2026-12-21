package com.luis3132.thermal_printer

/**
 * Pure parsing of the printer identifiers produced by [PrinterDiscovery], kept free of
 * Android APIs so it can be unit-tested on the JVM.
 *
 * Formats: `"VID:<vendorId>/PID:<productId>"` (USB, decimal) and a MAC address or a paired
 * device's name (Bluetooth). Network printers (`"<host>:<port>"`) are only discovered here:
 * the Rust side prints to them directly (see `src/network.rs`).
 */
internal object PrinterIdentifier {

    private val macRegex = Regex("^([0-9A-Fa-f]{2}:){5}[0-9A-Fa-f]{2}$")

    /** Transport an identifier is routed to. */
    sealed class Target {
        data class Usb(val identifier: String) : Target()
        data class BluetoothMac(val address: String) : Target()
        /** Not a MAC: resolved against the paired devices by name when printing. */
        data class BluetoothName(val name: String) : Target()
    }

    fun route(identifier: String): Target = when {
        identifier.startsWith("VID:") -> Target.Usb(identifier)
        macRegex.matches(identifier) -> Target.BluetoothMac(identifier)
        else -> Target.BluetoothName(identifier)
    }

    /** Anything that is not USB is handled as Bluetooth. */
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

    /**
     * `host:port`, with IPv6 addresses in brackets as the Rust side expects them: without
     * them the port could not be told from the address.
     */
    fun network(host: String, port: Int): String =
        if (host.contains(':')) "[$host]:$port" else "$host:$port"
}

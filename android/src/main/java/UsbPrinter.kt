package com.luis3132.thermal_printer

import android.app.PendingIntent
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.content.IntentFilter
import android.hardware.usb.UsbConstants
import android.hardware.usb.UsbDevice
import android.hardware.usb.UsbDeviceConnection
import android.hardware.usb.UsbEndpoint
import android.hardware.usb.UsbInterface
import android.hardware.usb.UsbManager
import android.os.Build
import android.util.Log
import androidx.core.content.ContextCompat
import java.util.concurrent.CountDownLatch
import java.util.concurrent.TimeUnit

/**
 * Sends a raw ESC/POS payload to a USB printer, or reads its status.
 *
 * The [identifier] must be the one produced by [PrinterDiscovery] for USB devices:
 * `"VID:<vendorId>/PID:<productId>"` (decimal). The only manual step Android cannot
 * skip is the one-time system permission dialog, which is handled here at runtime.
 */
class UsbPrinter(private val context: Context) {

    private val TAG = "UsbPrinter"

    private val usbManager: UsbManager
        get() = context.getSystemService(Context.USB_SERVICE) as UsbManager

    fun printRawData(identifier: String, data: ByteArray) =
        withConnection(identifier) { connection, _, output ->
            Log.d(TAG, "Sending ${data.size} bytes over USB to $identifier")
            sendInChunks(data) { chunk ->
                connection.bulkTransfer(output, chunk, chunk.size, TRANSFER_TIMEOUT_MS)
            }
            Log.d(TAG, "USB print complete")
        }

    /** Answers to the status requests (see [PrinterStatusReader]). */
    fun readStatus(identifier: String): List<Int> =
        withConnection(identifier) { connection, usbInterface, output ->
            val input = bulkEndpoint(usbInterface, UsbConstants.USB_DIR_IN)
                ?: throw IllegalStateException("This USB printer cannot report its status")
            val buffer = ByteArray(input.maxPacketSize)
            PrinterStatusReader.read(
                send = { request ->
                    sendInChunks(request) { chunk ->
                        connection.bulkTransfer(output, chunk, chunk.size, TRANSFER_TIMEOUT_MS)
                    }
                },
                receive = {
                    val count =
                        connection.bulkTransfer(input, buffer, buffer.size, READ_TIMEOUT_MS)
                    buffer.copyOf(count.coerceAtLeast(0))
                }
            )
        }

    /** [use] receives the open connection, its claimed interface and the bulk-OUT endpoint. */
    private fun <T> withConnection(
        identifier: String,
        use: (UsbDeviceConnection, UsbInterface, UsbEndpoint) -> T
    ): T {
        val (vendorId, productId) = PrinterIdentifier.parseUsb(identifier)

        val device = usbManager.deviceList.values.firstOrNull {
            it.vendorId == vendorId && it.productId == productId
        } ?: throw IllegalStateException("USB printer not connected: $identifier")

        if (!usbManager.hasPermission(device)) {
            Log.d(TAG, "Requesting USB permission for $identifier")
            requestPermissionBlocking(device)
        }
        if (!usbManager.hasPermission(device)) {
            throw SecurityException("USB permission denied for $identifier")
        }

        val (usbInterface, endpoint) = findPrinterEndpoint(device)
            ?: throw IllegalStateException("No USB printer bulk-OUT endpoint found on $identifier")

        val connection = usbManager.openDevice(device)
            ?: throw IllegalStateException("Cannot open USB device $identifier")

        try {
            if (!connection.claimInterface(usbInterface, true)) {
                throw IllegalStateException("Cannot claim USB interface on $identifier")
            }

            return use(connection, usbInterface, endpoint)
        } finally {
            try { connection.releaseInterface(usbInterface) } catch (_: Exception) {}
            connection.close()
        }
    }

    private fun findPrinterEndpoint(device: UsbDevice): Pair<UsbInterface, UsbEndpoint>? {
        // Prefer a real printer-class interface (class 7), then any bulk-OUT interface.
        for (preferPrinterClass in listOf(true, false)) {
            for (i in 0 until device.interfaceCount) {
                val usbInterface = device.getInterface(i)
                if (preferPrinterClass && usbInterface.interfaceClass != USB_CLASS_PRINTER) continue
                val endpoint = bulkEndpoint(usbInterface, UsbConstants.USB_DIR_OUT)
                if (endpoint != null) return usbInterface to endpoint
            }
        }
        return null
    }

    private fun bulkEndpoint(usbInterface: UsbInterface, direction: Int): UsbEndpoint? {
        for (e in 0 until usbInterface.endpointCount) {
            val endpoint = usbInterface.getEndpoint(e)
            if (endpoint.type == UsbConstants.USB_ENDPOINT_XFER_BULK &&
                endpoint.direction == direction
            ) {
                return endpoint
            }
        }
        return null
    }

    private fun requestPermissionBlocking(device: UsbDevice) {
        val latch = CountDownLatch(1)
        val receiver = object : BroadcastReceiver() {
            override fun onReceive(ctx: Context, intent: Intent) {
                if (intent.action == ACTION_USB_PERMISSION) latch.countDown()
            }
        }

        val filter = IntentFilter(ACTION_USB_PERMISSION)
        // On API 33+ a receiver must declare its exported state explicitly.
        ContextCompat.registerReceiver(
            context, receiver, filter, ContextCompat.RECEIVER_NOT_EXPORTED
        )

        try {
            val piFlags =
                if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) {
                    PendingIntent.FLAG_MUTABLE or PendingIntent.FLAG_UPDATE_CURRENT
                } else {
                    PendingIntent.FLAG_UPDATE_CURRENT
                }
            // Explicit (package-scoped) intent so the PendingIntent is not treated as implicit.
            val intent = Intent(ACTION_USB_PERMISSION).setPackage(context.packageName)
            val pendingIntent = PendingIntent.getBroadcast(context, 0, intent, piFlags)

            usbManager.requestPermission(device, pendingIntent)
            latch.await(PERMISSION_TIMEOUT_SECONDS, TimeUnit.SECONDS)
        } finally {
            try { context.unregisterReceiver(receiver) } catch (_: Exception) {}
        }
    }

    internal companion object {
        internal const val CHUNK_SIZE = 16384
        private const val USB_CLASS_PRINTER = 7
        private const val TRANSFER_TIMEOUT_MS = 5000
        private const val READ_TIMEOUT_MS = 100
        private const val PERMISSION_TIMEOUT_SECONDS = 30L
        private const val ACTION_USB_PERMISSION = "com.luis3132.thermal_printer.USB_PERMISSION"

        /**
         * Sends [data] through [transfer], which returns how many bytes it accepted. A
         * partial transfer continues from where it stopped. Zero is a failure like a
         * negative result: no progress was made, and retrying could loop forever.
         */
        internal fun sendInChunks(data: ByteArray, transfer: (ByteArray) -> Int) {
            var offset = 0
            while (offset < data.size) {
                val end = minOf(offset + CHUNK_SIZE, data.size)
                val sent = transfer(data.copyOfRange(offset, end))
                if (sent <= 0) {
                    throw IllegalStateException(
                        "USB transfer failed after $offset of ${data.size} bytes (result $sent)"
                    )
                }
                offset += sent
            }
        }
    }
}

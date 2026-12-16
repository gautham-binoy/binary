package com.binary.deck.transport

import android.app.PendingIntent
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.content.IntentFilter
import android.hardware.usb.UsbAccessory
import android.hardware.usb.UsbManager
import android.os.Build
import android.os.ParcelFileDescriptor
import com.binary.deck.model.ClientMessage
import com.binary.deck.model.ProtocolConstants
import com.binary.deck.model.decodeScreenPacket
import java.io.ByteArrayOutputStream
import java.io.FileInputStream
import java.io.FileOutputStream
import java.nio.ByteBuffer
import java.nio.ByteOrder
import java.util.concurrent.LinkedBlockingQueue
import java.util.concurrent.atomic.AtomicBoolean

class UsbAoaTransport(
    private val context: Context,
    private val callbacks: TransportCallbacks,
) : BinaryTransport {

    companion object {
        const val ACTION_USB_PERMISSION = "com.binary.deck.USB_ACCESSORY_PERMISSION"
        private const val EXPECTED_MANUFACTURER = "BinaryDeck"
        private const val EXPECTED_MODEL = "BinaryLinuxHost"
    }

    override val label: String = "USB (AOA)"

    private val usbManager = context.getSystemService(Context.USB_SERVICE) as? UsbManager
    private val active = AtomicBoolean(false)
    private var pfd: ParcelFileDescriptor? = null
    private var outputStream: FileOutputStream? = null
    private val outboundQueue = LinkedBlockingQueue<ByteArray>(128)
    private var readerThread: Thread? = null
    private var writerThread: Thread? = null
    private var receiverRegistered = false

    private val usbReceiver = object : BroadcastReceiver() {
        override fun onReceive(ctx: Context?, intent: Intent?) {
            when (intent?.action) {
                ACTION_USB_PERMISSION -> {
                    val granted = intent.getBooleanExtra(UsbManager.EXTRA_PERMISSION_GRANTED, false)
                    @Suppress("DEPRECATION")
                    val accessory = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
                        intent.getParcelableExtra(UsbManager.EXTRA_ACCESSORY, UsbAccessory::class.java)
                    } else {
                        intent.getParcelableExtra(UsbManager.EXTRA_ACCESSORY)
                    }
                    if (granted && accessory != null) {
                        openAccessory(accessory)
                    } else {
                        callbacks.onError("USB accessory permission denied")
                    }
                }
                UsbManager.ACTION_USB_ACCESSORY_DETACHED -> {
                    close()
                    callbacks.onDisconnected("USB cable detached")
                }
            }
        }
    }

    fun registerReceiver() {
        if (receiverRegistered) return
        val filter = IntentFilter().apply {
            addAction(ACTION_USB_PERMISSION)
            addAction(UsbManager.ACTION_USB_ACCESSORY_DETACHED)
        }
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
            context.registerReceiver(usbReceiver, filter, Context.RECEIVER_NOT_EXPORTED)
        } else {
            context.registerReceiver(usbReceiver, filter)
        }
        receiverRegistered = true
    }

    fun unregisterReceiver() {
        if (!receiverRegistered) return
        runCatching { context.unregisterReceiver(usbReceiver) }
        receiverRegistered = false
    }

    fun tryConnectAvailableAccessory(): Boolean {
        val mgr = usbManager ?: return false
        val list = mgr.accessoryList ?: return false
        val target = list.firstOrNull {
            it.manufacturer == EXPECTED_MANUFACTURER || it.model == EXPECTED_MODEL
        } ?: list.firstOrNull() ?: return false

        return connectAccessory(target)
    }

    fun connectAccessory(accessory: UsbAccessory): Boolean {
        val mgr = usbManager ?: return false
        registerReceiver()
        if (mgr.hasPermission(accessory)) {
            return openAccessory(accessory)
        }
        val flags = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) {
            PendingIntent.FLAG_MUTABLE
        } else {
            0
        }
        val usbIntent = Intent(ACTION_USB_PERMISSION).setPackage(context.packageName)
        val pi = PendingIntent.getBroadcast(context, 0, usbIntent, flags)
        mgr.requestPermission(accessory, pi)
        return true
    }

    private fun openAccessory(accessory: UsbAccessory): Boolean {
        val mgr = usbManager ?: return false
        closeStreamsOnly()

        val descriptor = mgr.openAccessory(accessory) ?: run {
            callbacks.onError("Failed to open USB accessory")
            return false
        }

        pfd = descriptor
        val fd = descriptor.fileDescriptor
        val input = FileInputStream(fd)
        val output = FileOutputStream(fd)
        outputStream = output
        active.set(true)

        writerThread = Thread({
            while (active.get()) {
                try {
                    val frame = outboundQueue.take()
                    output.write(frame)
                    output.flush()
                } catch (_: InterruptedException) {
                    break
                } catch (e: Exception) {
                    if (active.get()) {
                        callbacks.onError("USB write failed: ${e.message}")
                    }
                    break
                }
            }
        }, "BinaryUsbWriter").apply { start() }

        readerThread = Thread({
            val buf = ByteArray(16384)
            val acc = ByteArrayOutputStream()
            try {
                while (active.get()) {
                    val n = input.read(buf)
                    if (n <= 0) {
                        break
                    }
                    acc.write(buf, 0, n)
                    var bytes = acc.toByteArray()
                    var consumed = 0
                    while (bytes.size - consumed >= 5) {
                        val channel = bytes[consumed]
                        val len = ByteBuffer.wrap(bytes, consumed + 1, 4)
                            .order(ByteOrder.BIG_ENDIAN)
                            .int
                        if (len < 0 || len > 16 * 1024 * 1024) {
                            active.set(false)
                            break
                        }
                        if (bytes.size - consumed < 5 + len) {
                            break
                        }
                        val payload = bytes.copyOfRange(consumed + 5, consumed + 5 + len)
                        consumed += 5 + len
                        dispatchAoaPayload(channel, payload)
                    }
                    if (consumed > 0) {
                        val remaining = bytes.copyOfRange(consumed, bytes.size)
                        acc.reset()
                        acc.write(remaining)
                    }
                }
            } catch (e: Exception) {
                if (active.get()) {
                    callbacks.onError("USB read ended: ${e.message}")
                }
            } finally {
                val wasActive = active.getAndSet(false)
                if (wasActive) {
                    callbacks.onDisconnected("USB connection closed")
                }
            }
        }, "BinaryUsbReader").apply { start() }

        callbacks.onConnected(label)
        return true
    }

    private fun dispatchAoaPayload(channel: Byte, payload: ByteArray) {
        when (channel) {
            ProtocolConstants.AOA_CHANNEL_JSON -> {
                val text = payload.toString(Charsets.UTF_8)
                decodeServerMessage(text)?.let { callbacks.onServerMessage(it) }
            }
            ProtocolConstants.AOA_CHANNEL_SCREEN -> {
                decodeScreenPacket(payload)?.let { callbacks.onScreenFrame(it) }
            }
        }
    }

    override fun send(message: ClientMessage) {
        if (!active.get()) return
        val jsonBytes = encodeClientMessage(message).toByteArray(Charsets.UTF_8)
        val packet = ByteBuffer.allocate(5 + jsonBytes.size)
            .order(ByteOrder.BIG_ENDIAN)
            .put(ProtocolConstants.AOA_CHANNEL_JSON)
            .putInt(jsonBytes.size)
            .put(jsonBytes)
            .array()
        outboundQueue.offer(packet)
    }

    private fun closeStreamsOnly() {
        active.set(false)
        writerThread?.interrupt()
        readerThread?.interrupt()
        writerThread = null
        readerThread = null
        outboundQueue.clear()
        runCatching { outputStream?.close() }
        runCatching { pfd?.close() }
        outputStream = null
        pfd = null
    }

    override fun close() {
        closeStreamsOnly()
        unregisterReceiver()
    }
}

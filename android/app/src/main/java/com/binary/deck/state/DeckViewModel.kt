package com.binary.deck.state

import android.app.Application
import android.content.Intent
import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.hardware.usb.UsbAccessory
import android.hardware.usb.UsbManager
import android.os.Build
import android.util.Base64
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.lifecycle.AndroidViewModel
import androidx.lifecycle.viewModelScope
import com.binary.deck.model.ClientMessage
import com.binary.deck.model.DockConfig
import com.binary.deck.model.PhonePagesConfig
import com.binary.deck.model.ProtocolConstants
import com.binary.deck.model.ScreenConfig
import com.binary.deck.model.ScreenFramePacket
import com.binary.deck.model.ScreenMode
import com.binary.deck.model.ServerMessage
import com.binary.deck.model.ShortcutItem
import com.binary.deck.model.ThemeConfig
import com.binary.deck.model.WidgetConfig
import com.binary.deck.model.WidgetKind
import com.binary.deck.model.WidgetSize
import com.binary.deck.transport.BinaryTransport
import com.binary.deck.transport.DiscoveredHost
import com.binary.deck.transport.NsdDiscovery
import com.binary.deck.transport.TransportCallbacks
import com.binary.deck.transport.UsbAoaTransport
import com.binary.deck.transport.WifiTransport
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.launch

class DeckViewModel(app: Application) : AndroidViewModel(app), TransportCallbacks {

    private val nsd = NsdDiscovery(app)
    val discoveredHosts: StateFlow<List<DiscoveredHost>> = nsd.hosts

    private var activeTransport: BinaryTransport? = null
    private val usbTransport = UsbAoaTransport(app, this)

    var connected by mutableStateOf(false)
        private set
    var transportLabel by mutableStateOf("Disconnected")
        private set
    var hostName by mutableStateOf("Not connected")
        private set
    var statusBanner by mutableStateOf<String?>(null)
        private set
    var landscapeLocked by mutableStateOf(true)
        private set
    private var orientationInitializedFromHost = false

    var manualHost by mutableStateOf("192.168.1.")
    var manualPort by mutableStateOf(ProtocolConstants.DEFAULT_PORT.toString())

    var dockConfig by mutableStateOf(DockConfig())
        private set
    var widgets by mutableStateOf(
        listOf(
            WidgetConfig("clock", WidgetKind.Clock, "Clock", true, WidgetSize.Compact),
            WidgetConfig("sys", WidgetKind.SystemStats, "System Monitor", true, WidgetSize.Wide),
            WidgetConfig("media", WidgetKind.MediaPlayer, "Now Playing", true, WidgetSize.Wide),
        )
    )
        private set
    var shortcuts by mutableStateOf(
        listOf(
            ShortcutItem("lock", "Lock", "loginctl lock-session", "#38BDF8"),
            ShortcutItem("shot", "Screenshot", "grim - | wl-copy", "#EC4899"),
            ShortcutItem("mute", "Mute", "wpctl set-mute @DEFAULT_AUDIO_SINK@ toggle", "#F59E0B"),
        )
    )
        private set
    var pagesConfig by mutableStateOf(PhonePagesConfig())
        private set
    var themeConfig by mutableStateOf(ThemeConfig())
        private set
    var screenConfig by mutableStateOf(ScreenConfig())
        private set

    var stats by mutableStateOf<ServerMessage.StatsUpdate?>(null)
        private set
    var media by mutableStateOf<ServerMessage.MediaUpdate?>(null)
        private set
    var windows by mutableStateOf<ServerMessage.WindowsUpdate?>(null)
        private set
    var customWidgetOutputs by mutableStateOf<Map<String, String>>(emptyMap())
        private set
    var iconBitmaps by mutableStateOf<Map<String, Bitmap>>(emptyMap())
        private set
    var screenFrame by mutableStateOf<Bitmap?>(null)
        private set
    var screenActive by mutableStateOf(false)
        private set
    var screenBackendMsg by mutableStateOf<String?>(null)
        private set

    init {
        nsd.start()
        usbTransport.registerReceiver()
        usbTransport.tryConnectAvailableAccessory()
    }

    fun handleUsbIntent(intent: Intent?) {
        if (intent?.action == UsbManager.ACTION_USB_ACCESSORY_ATTACHED) {
            @Suppress("DEPRECATION")
            val accessory = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
                intent.getParcelableExtra(UsbManager.EXTRA_ACCESSORY, UsbAccessory::class.java)
            } else {
                intent.getParcelableExtra(UsbManager.EXTRA_ACCESSORY)
            }
            if (accessory != null) {
                disconnect()
                activeTransport = usbTransport
                usbTransport.connectAccessory(accessory)
            }
        }
    }

    fun connectWifi(host: String, port: Int) {
        disconnect()
        statusBanner = "Connecting to $host:$port..."
        val wifi = WifiTransport(host, port, this)
        activeTransport = wifi
        wifi.connect()
    }

    fun connectUsb() {
        disconnect()
        statusBanner = "Scanning for USB AOA host..."
        activeTransport = usbTransport
        if (!usbTransport.tryConnectAvailableAccessory()) {
            statusBanner = "Plug in USB cable with Binary Host running on Linux (no Developer Options needed)."
        }
    }

    fun disconnect() {
        runCatching { activeTransport?.close() }
        activeTransport = null
        connected = false
        screenActive = false
        transportLabel = "Disconnected"
    }

    fun sendDockAction(itemId: String) {
        activeTransport?.send(ClientMessage.DockAction(itemId))
    }

    fun sendMediaAction(action: String, value: Float? = null) {
        activeTransport?.send(ClientMessage.MediaAction(action, value))
    }

    fun sendWindowAction(action: String, target: String) {
        activeTransport?.send(ClientMessage.WindowAction(action, target))
    }

    fun sendWidgetAction(widgetId: String, action: String, payload: String? = null) {
        activeTransport?.send(ClientMessage.WidgetAction(widgetId, action, payload))
    }

    fun toggleLandscapeLock() {
        landscapeLocked = !landscapeLocked
    }

    fun sendShortcut(shortcut: ShortcutItem) {
        activeTransport?.send(ClientMessage.WidgetAction(shortcut.id, "shortcut", shortcut.command))
    }

    fun startSecondaryScreen(mode: ScreenMode = screenConfig.mode) {
        screenActive = true
        activeTransport?.send(
            ClientMessage.ScreenControl(
                action = "start",
                mode = mode,
                width = screenConfig.width,
                height = screenConfig.height,
                fps = screenConfig.fps,
                quality = screenConfig.quality,
            )
        )
    }

    fun stopSecondaryScreen() {
        screenActive = false
        screenFrame = null
        activeTransport?.send(ClientMessage.ScreenControl(action = "stop"))
    }

    fun sendScreenInput(
        event: String,
        xNorm: Float,
        yNorm: Float,
        dx: Float = 0f,
        dy: Float = 0f,
        button: Int? = null,
    ) {
        activeTransport?.send(
            ClientMessage.ScreenInput(
                event = event,
                xNorm = xNorm,
                yNorm = yNorm,
                dx = dx,
                dy = dy,
                button = button,
            )
        )
    }

    override fun onConnected(transportLabel: String) {
        viewModelScope.launch(Dispatchers.Main) {
            connected = true
            this@DeckViewModel.transportLabel = transportLabel
            statusBanner = null
            val metrics = getApplication<Application>().resources.displayMetrics
            activeTransport?.send(
                ClientMessage.Hello(
                    deviceName = "${Build.MANUFACTURER} ${Build.MODEL}",
                    appVersion = "0.1.0",
                    screenWidth = metrics.widthPixels,
                    screenHeight = metrics.heightPixels,
                )
            )
        }
    }

    override fun onDisconnected(reason: String) {
        viewModelScope.launch(Dispatchers.Main) {
            connected = false
            screenActive = false
            transportLabel = "Disconnected"
            statusBanner = reason
        }
    }

    override fun onServerMessage(message: ServerMessage) {
        viewModelScope.launch(Dispatchers.Main) {
            when (message) {
                is ServerMessage.Welcome -> {
                    hostName = message.hostName
                }
                is ServerMessage.ConfigSync -> {
                    dockConfig = message.dock
                    widgets = message.widgets
                    shortcuts = message.shortcuts
                    pagesConfig = message.pages
                    if (!orientationInitializedFromHost) {
                        landscapeLocked = message.pages.defaultLandscape
                        orientationInitializedFromHost = true
                    }
                    themeConfig = message.theme
                    screenConfig = message.secondaryScreen
                    decodeDockIcons(message.dock)
                }
                is ServerMessage.StatsUpdate -> stats = message
                is ServerMessage.MediaUpdate -> media = message
                is ServerMessage.WindowsUpdate -> windows = message
                is ServerMessage.WidgetOutput -> {
                    customWidgetOutputs = customWidgetOutputs + (message.widgetId to message.text)
                }
                is ServerMessage.ScreenStatus -> {
                    screenActive = message.active
                    screenBackendMsg = message.message
                }
                is ServerMessage.Toast -> statusBanner = message.message
                is ServerMessage.Pong -> {}
            }
        }
    }

    override fun onScreenFrame(frame: ScreenFramePacket) {
        viewModelScope.launch(Dispatchers.Default) {
            val bmp = BitmapFactory.decodeByteArray(frame.payload, 0, frame.payload.size)
            if (bmp != null) {
                launch(Dispatchers.Main) {
                    screenFrame = bmp
                    screenActive = true
                }
            }
        }
    }

    override fun onError(message: String) {
        viewModelScope.launch(Dispatchers.Main) {
            statusBanner = message
        }
    }

    private fun decodeDockIcons(dock: DockConfig) {
        viewModelScope.launch(Dispatchers.Default) {
            val map = buildMap {
                for (item in dock.items) {
                    val b64 = item.iconBase64 ?: continue
                    runCatching {
                        val raw = Base64.decode(b64, Base64.DEFAULT)
                        val bmp = BitmapFactory.decodeByteArray(raw, 0, raw.size)
                        if (bmp != null) put(item.id, bmp)
                    }
                }
            }
            launch(Dispatchers.Main) {
                iconBitmaps = map
            }
        }
    }

    override fun onCleared() {
        nsd.stop()
        disconnect()
        usbTransport.unregisterReceiver()
        super.onCleared()
    }
}

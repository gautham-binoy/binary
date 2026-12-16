package com.binary.deck.model

import kotlinx.serialization.SerialName
import kotlinx.serialization.Serializable
import kotlinx.serialization.json.Json
import java.nio.ByteBuffer
import java.nio.ByteOrder

object ProtocolConstants {
    const val PROTOCOL_VERSION = 1
    const val DEFAULT_PORT = 57421
    const val MDNS_SERVICE_TYPE = "_binarydeck._tcp."

    const val AOA_CHANNEL_JSON: Byte = 0x01
    const val AOA_CHANNEL_SCREEN: Byte = 0x02
    const val AOA_CHANNEL_PING: Byte = 0x03

    const val SCREEN_CODEC_JPEG: Byte = 0
}

val BinaryJson = Json {
    ignoreUnknownKeys = true
    encodeDefaults = true
    classDiscriminator = "type"
}

@Serializable
enum class DockActionType {
    @SerialName("launch_app") LaunchApp,
    @SerialName("shell_command") ShellCommand,
    @SerialName("switch_workspace") SwitchWorkspace,
    @SerialName("media_action") MediaAction,
}

@Serializable
data class DockItem(
    val id: String,
    val label: String,
    @SerialName("action_type") val actionType: DockActionType = DockActionType.ShellCommand,
    val command: String = "",
    @SerialName("icon_name") val iconName: String = "",
    @SerialName("icon_base64") val iconBase64: String? = null,
    @SerialName("color_hex") val colorHex: String = "#3B82F6",
)

@Serializable
enum class DockPosition {
    @SerialName("bottom") Bottom,
    @SerialName("left") Left,
    @SerialName("grid") Grid,
}

@Serializable
data class DockConfig(
    val position: DockPosition = DockPosition.Bottom,
    @SerialName("icon_size_dp") val iconSizeDp: Int = 54,
    val columns: Int = 6,
    @SerialName("show_labels") val showLabels: Boolean = true,
    val items: List<DockItem> = emptyList(),
)

@Serializable
enum class WidgetKind {
    @SerialName("clock") Clock,
    @SerialName("system_stats") SystemStats,
    @SerialName("media_player") MediaPlayer,
    @SerialName("volume_control") VolumeControl,
    @SerialName("workspaces") Workspaces,
    @SerialName("quick_actions") QuickActions,
    @SerialName("custom_command") CustomCommand,
}

@Serializable
enum class WidgetSize {
    @SerialName("compact") Compact,
    @SerialName("wide") Wide,
}

@Serializable
data class WidgetConfig(
    val id: String,
    val kind: WidgetKind,
    val title: String,
    val enabled: Boolean = true,
    val size: WidgetSize = WidgetSize.Compact,
    @SerialName("custom_command") val customCommand: String? = null,
    @SerialName("refresh_secs") val refreshSecs: Long = 5,
)

@Serializable
data class ShortcutItem(
    val id: String,
    val label: String,
    val command: String = "",
    @SerialName("color_hex") val colorHex: String = "#38BDF8",
)

@Serializable
data class PhonePagesConfig(
    @SerialName("show_widgets_home") val showWidgetsHome: Boolean = true,
    @SerialName("show_controls_dock_page") val showControlsDockPage: Boolean = true,
    @SerialName("show_screen_page") val showScreenPage: Boolean = true,
    @SerialName("show_workspaces") val showWorkspaces: Boolean = true,
    @SerialName("show_media_controls") val showMediaControls: Boolean = true,
    @SerialName("show_volume_control") val showVolumeControl: Boolean = true,
    @SerialName("show_shortcuts") val showShortcuts: Boolean = true,
    @SerialName("show_app_dock") val showAppDock: Boolean = true,
    @SerialName("default_landscape") val defaultLandscape: Boolean = true,
)

@Serializable
data class ThemeConfig(
    @SerialName("accent_hex") val accentHex: String = "#38BDF8",
    @SerialName("dark_mode") val darkMode: Boolean = true,
    @SerialName("compact_spacing") val compactSpacing: Boolean = false,
)

@Serializable
enum class ScreenMode {
    @SerialName("extend") Extend,
    @SerialName("mirror") Mirror,
}

@Serializable
data class ScreenConfig(
    val enabled: Boolean = true,
    val mode: ScreenMode = ScreenMode.Extend,
    val width: Int = 1280,
    val height: Int = 720,
    val fps: Int = 24,
    val quality: Int = 72,
    @SerialName("allow_touch_input") val allowTouchInput: Boolean = true,
)

@Serializable
data class WorkspaceInfo(
    val id: String,
    val name: String,
    val active: Boolean = false,
    @SerialName("windows_count") val windowsCount: Int = 0,
)

@Serializable
data class WindowInfo(
    val id: String,
    val title: String,
    @SerialName("class") val appClass: String = "",
    val workspace: String = "",
    val focused: Boolean = false,
)

@Serializable
sealed class ClientMessage {
    @Serializable
    @SerialName("hello")
    data class Hello(
        @SerialName("device_name") val deviceName: String,
        @SerialName("app_version") val appVersion: String,
        @SerialName("screen_width") val screenWidth: Int,
        @SerialName("screen_height") val screenHeight: Int,
        val capabilities: List<String> = listOf("dock", "widgets", "screen"),
    ) : ClientMessage()

    @Serializable
    @SerialName("dock_action")
    data class DockAction(
        @SerialName("item_id") val itemId: String,
    ) : ClientMessage()

    @Serializable
    @SerialName("media_action")
    data class MediaAction(
        val action: String,
        val value: Float? = null,
    ) : ClientMessage()

    @Serializable
    @SerialName("window_action")
    data class WindowAction(
        val action: String,
        val target: String,
    ) : ClientMessage()

    @Serializable
    @SerialName("widget_action")
    data class WidgetAction(
        @SerialName("widget_id") val widgetId: String,
        val action: String,
        val payload: String? = null,
    ) : ClientMessage()

    @Serializable
    @SerialName("screen_control")
    data class ScreenControl(
        val action: String,
        val mode: ScreenMode? = null,
        val width: Int? = null,
        val height: Int? = null,
        val fps: Int? = null,
        val quality: Int? = null,
    ) : ClientMessage()

    @Serializable
    @SerialName("screen_input")
    data class ScreenInput(
        val event: String,
        @SerialName("x_norm") val xNorm: Float,
        @SerialName("y_norm") val yNorm: Float,
        val dx: Float = 0f,
        val dy: Float = 0f,
        val button: Int? = null,
        val key: String? = null,
    ) : ClientMessage()

    @Serializable
    @SerialName("ping")
    data class Ping(
        @SerialName("timestamp_ms") val timestampMs: Long,
    ) : ClientMessage()
}

@Serializable
sealed class ServerMessage {
    @Serializable
    @SerialName("welcome")
    data class Welcome(
        @SerialName("host_name") val hostName: String,
        @SerialName("protocol_version") val protocolVersion: Int,
        @SerialName("session_id") val sessionId: String,
        @SerialName("service_active") val serviceActive: Boolean = true,
    ) : ServerMessage()

    @Serializable
    @SerialName("config_sync")
    data class ConfigSync(
        val dock: DockConfig,
        val widgets: List<WidgetConfig>,
        val shortcuts: List<ShortcutItem> = emptyList(),
        val pages: PhonePagesConfig = PhonePagesConfig(),
        val theme: ThemeConfig,
        @SerialName("secondary_screen") val secondaryScreen: ScreenConfig,
    ) : ServerMessage()

    @Serializable
    @SerialName("stats_update")
    data class StatsUpdate(
        @SerialName("cpu_percent") val cpuPercent: Float,
        @SerialName("mem_used_gb") val memUsedGb: Float,
        @SerialName("mem_total_gb") val memTotalGb: Float,
        @SerialName("temp_c") val tempC: Float? = null,
        @SerialName("net_up_kbps") val netUpKbps: Float = 0f,
        @SerialName("net_down_kbps") val netDownKbps: Float = 0f,
        @SerialName("uptime_secs") val uptimeSecs: Long = 0L,
    ) : ServerMessage()

    @Serializable
    @SerialName("media_update")
    data class MediaUpdate(
        val player: String? = null,
        val title: String? = null,
        val artist: String? = null,
        val album: String? = null,
        val status: String = "Stopped",
        @SerialName("volume_percent") val volumePercent: Int = 50,
        val muted: Boolean = false,
        @SerialName("art_base64") val artBase64: String? = null,
    ) : ServerMessage()

    @Serializable
    @SerialName("windows_update")
    data class WindowsUpdate(
        @SerialName("active_title") val activeTitle: String? = null,
        @SerialName("active_class") val activeClass: String? = null,
        val workspaces: List<WorkspaceInfo> = emptyList(),
        val windows: List<WindowInfo> = emptyList(),
    ) : ServerMessage()

    @Serializable
    @SerialName("widget_output")
    data class WidgetOutput(
        @SerialName("widget_id") val widgetId: String,
        val text: String,
        @SerialName("updated_at_ms") val updatedAtMs: Long,
    ) : ServerMessage()

    @Serializable
    @SerialName("screen_status")
    data class ScreenStatus(
        val active: Boolean,
        val mode: ScreenMode,
        val width: Int,
        val height: Int,
        val backend: String,
        val message: String? = null,
    ) : ServerMessage()

    @Serializable
    @SerialName("toast")
    data class Toast(
        val level: String,
        val message: String,
    ) : ServerMessage()

    @Serializable
    @SerialName("pong")
    data class Pong(
        @SerialName("timestamp_ms") val timestampMs: Long,
    ) : ServerMessage()
}

data class ScreenFramePacket(
    val timestampMs: Long,
    val width: Int,
    val height: Int,
    val codec: Byte,
    val payload: ByteArray,
)

fun decodeScreenPacket(bytes: ByteArray): ScreenFramePacket? {
    if (bytes.size < 18) return null
    val buf = ByteBuffer.wrap(bytes).order(ByteOrder.BIG_ENDIAN)
    val ts = buf.long
    val w = buf.int
    val h = buf.int
    val codec = buf.get()
    val payload = ByteArray(bytes.size - 17)
    buf.get(payload)
    return ScreenFramePacket(ts, w, h, codec, payload)
}

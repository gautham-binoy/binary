use serde::{Deserialize, Serialize};

pub const PROTOCOL_VERSION: u32 = 1;
pub const DEFAULT_PORT: u16 = 57421;
pub const MDNS_SERVICE_TYPE: &str = "_binarydeck._tcp";

pub const AOA_CHANNEL_JSON: u8 = 0x01;
pub const AOA_CHANNEL_SCREEN: u8 = 0x02;
pub const AOA_CHANNEL_PING: u8 = 0x03;

pub const SCREEN_CODEC_JPEG: u8 = 0;
#[allow(dead_code)]
pub const SCREEN_CODEC_H264: u8 = 1;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum DockActionType {
    LaunchApp,
    ShellCommand,
    SwitchWorkspace,
    MediaAction,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DockItem {
    pub id: String,
    pub label: String,
    pub action_type: DockActionType,
    pub command: String,
    #[serde(default)]
    pub icon_name: String,
    #[serde(default)]
    pub icon_base64: Option<String>,
    #[serde(default = "default_accent_fallback")]
    pub color_hex: String,
}

fn default_accent_fallback() -> String {
    "#3B82F6".to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum DockPosition {
    Bottom,
    Left,
    Grid,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DockConfig {
    pub position: DockPosition,
    pub icon_size_dp: u32,
    pub columns: u32,
    pub show_labels: bool,
    pub items: Vec<DockItem>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum WidgetKind {
    Clock,
    SystemStats,
    MediaPlayer,
    VolumeControl,
    Workspaces,
    QuickActions,
    CustomCommand,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum WidgetSize {
    Compact,
    Wide,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WidgetConfig {
    pub id: String,
    pub kind: WidgetKind,
    pub title: String,
    pub enabled: bool,
    pub size: WidgetSize,
    #[serde(default)]
    pub custom_command: Option<String>,
    #[serde(default = "default_refresh_secs")]
    pub refresh_secs: u64,
}

fn default_refresh_secs() -> u64 {
    5
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ShortcutItem {
    pub id: String,
    pub label: String,
    pub command: String,
    #[serde(default = "default_accent_fallback")]
    pub color_hex: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PhonePagesConfig {
    #[serde(default = "default_true")]
    pub show_widgets_home: bool,
    #[serde(default = "default_true")]
    pub show_controls_dock_page: bool,
    #[serde(default = "default_true")]
    pub show_screen_page: bool,
    #[serde(default = "default_true")]
    pub show_workspaces: bool,
    #[serde(default = "default_true")]
    pub show_media_controls: bool,
    #[serde(default = "default_true")]
    pub show_volume_control: bool,
    #[serde(default = "default_true")]
    pub show_shortcuts: bool,
    #[serde(default = "default_true")]
    pub show_app_dock: bool,
    #[serde(default = "default_true")]
    pub default_landscape: bool,
}

fn default_true() -> bool {
    true
}

impl Default for PhonePagesConfig {
    fn default() -> Self {
        Self {
            show_widgets_home: true,
            show_controls_dock_page: true,
            show_screen_page: true,
            show_workspaces: true,
            show_media_controls: true,
            show_volume_control: true,
            show_shortcuts: true,
            show_app_dock: true,
            default_landscape: true,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ThemeConfig {
    pub accent_hex: String,
    pub dark_mode: bool,
    pub compact_spacing: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ScreenMode {
    Extend,
    Mirror,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScreenConfig {
    pub enabled: bool,
    pub mode: ScreenMode,
    pub width: u32,
    pub height: u32,
    pub fps: u32,
    pub quality: u8,
    pub allow_touch_input: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WorkspaceInfo {
    pub id: String,
    pub name: String,
    pub active: bool,
    pub windows_count: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WindowInfo {
    pub id: String,
    pub title: String,
    pub class: String,
    pub workspace: String,
    pub focused: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ClientMessage {
    Hello {
        device_name: String,
        app_version: String,
        screen_width: u32,
        screen_height: u32,
        #[serde(default)]
        capabilities: Vec<String>,
    },
    DockAction {
        item_id: String,
    },
    MediaAction {
        action: String,
        #[serde(default)]
        value: Option<f32>,
    },
    WindowAction {
        action: String,
        target: String,
    },
    WidgetAction {
        widget_id: String,
        action: String,
        #[serde(default)]
        payload: Option<String>,
    },
    ScreenControl {
        action: String,
        #[serde(default)]
        mode: Option<ScreenMode>,
        #[serde(default)]
        width: Option<u32>,
        #[serde(default)]
        height: Option<u32>,
        #[serde(default)]
        fps: Option<u32>,
        #[serde(default)]
        quality: Option<u8>,
    },
    ScreenInput {
        event: String,
        x_norm: f32,
        y_norm: f32,
        #[serde(default)]
        dx: f32,
        #[serde(default)]
        dy: f32,
        #[serde(default)]
        button: Option<u32>,
        #[serde(default)]
        key: Option<String>,
    },
    Ping {
        timestamp_ms: u64,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ServerMessage {
    Welcome {
        host_name: String,
        protocol_version: u32,
        session_id: String,
        service_active: bool,
    },
    ConfigSync {
        dock: DockConfig,
        widgets: Vec<WidgetConfig>,
        #[serde(default)]
        shortcuts: Vec<ShortcutItem>,
        #[serde(default)]
        pages: PhonePagesConfig,
        theme: ThemeConfig,
        secondary_screen: ScreenConfig,
    },
    StatsUpdate {
        cpu_percent: f32,
        mem_used_gb: f32,
        mem_total_gb: f32,
        temp_c: Option<f32>,
        net_up_kbps: f32,
        net_down_kbps: f32,
        uptime_secs: u64,
    },
    MediaUpdate {
        player: Option<String>,
        title: Option<String>,
        artist: Option<String>,
        album: Option<String>,
        status: String,
        volume_percent: u8,
        muted: bool,
        art_base64: Option<String>,
    },
    WindowsUpdate {
        active_title: Option<String>,
        active_class: Option<String>,
        workspaces: Vec<WorkspaceInfo>,
        windows: Vec<WindowInfo>,
    },
    WidgetOutput {
        widget_id: String,
        text: String,
        updated_at_ms: u64,
    },
    ScreenStatus {
        active: bool,
        mode: ScreenMode,
        width: u32,
        height: u32,
        backend: String,
        message: Option<String>,
    },
    Toast {
        level: String,
        message: String,
    },
    Pong {
        timestamp_ms: u64,
    },
}

/// Encodes a binary screen frame packet with a 17-byte header:
/// [timestamp_ms: u64 BE][width: u32 BE][height: u32 BE][codec: u8][payload...]
pub fn encode_screen_packet(
    timestamp_ms: u64,
    width: u32,
    height: u32,
    codec: u8,
    payload: &[u8],
) -> Vec<u8> {
    let mut out = Vec::with_capacity(17 + payload.len());
    out.extend_from_slice(&timestamp_ms.to_be_bytes());
    out.extend_from_slice(&width.to_be_bytes());
    out.extend_from_slice(&height.to_be_bytes());
    out.push(codec);
    out.extend_from_slice(payload);
    out
}

/// Encodes an AOA stream packet: [channel: u8][length: u32 BE][payload...]
pub fn encode_aoa_frame(channel: u8, payload: &[u8]) -> Vec<u8> {
    let len = payload.len() as u32;
    let mut out = Vec::with_capacity(5 + payload.len());
    out.push(channel);
    out.extend_from_slice(&len.to_be_bytes());
    out.extend_from_slice(payload);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrip_client_message() {
        let msg = ClientMessage::DockAction {
            item_id: "term".into(),
        };
        let json = serde_json::to_string(&msg).unwrap();
        let parsed: ClientMessage = serde_json::from_str(&json).unwrap();
        match parsed {
            ClientMessage::DockAction { item_id } => assert_eq!(item_id, "term"),
            _ => panic!("unexpected variant"),
        }
    }

    #[test]
    fn encode_screen_packet_header() {
        let pkt = encode_screen_packet(123456, 1280, 720, SCREEN_CODEC_JPEG, &[0xFF, 0xD8]);
        assert_eq!(pkt.len(), 19);
        assert_eq!(u64::from_be_bytes(pkt[0..8].try_into().unwrap()), 123456);
        assert_eq!(u32::from_be_bytes(pkt[8..12].try_into().unwrap()), 1280);
        assert_eq!(u32::from_be_bytes(pkt[12..16].try_into().unwrap()), 720);
        assert_eq!(pkt[16], SCREEN_CODEC_JPEG);
    }

    #[test]
    fn encode_aoa_packet_header() {
        let frame = encode_aoa_frame(AOA_CHANNEL_JSON, b"{}");
        assert_eq!(frame, vec![AOA_CHANNEL_JSON, 0, 0, 0, 2, b'{', b'}']);
    }
}

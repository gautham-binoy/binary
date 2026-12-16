use crate::desktop_apps::load_single_icon_base64;
use crate::protocol::{
    DEFAULT_PORT, DockActionType, DockConfig, DockItem, DockPosition, PhonePagesConfig,
    ScreenConfig, ScreenMode, ShortcutItem, ThemeConfig, WidgetConfig, WidgetKind, WidgetSize,
};
use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppConfig {
    pub service_enabled_on_start: bool,
    pub port: u16,
    pub wifi_enabled: bool,
    pub usb_aoa_enabled: bool,
    pub host_display_name: String,
    pub dock: DockConfig,
    pub widgets: Vec<WidgetConfig>,
    #[serde(default = "default_shortcuts")]
    pub shortcuts: Vec<ShortcutItem>,
    #[serde(default)]
    pub pages: PhonePagesConfig,
    pub theme: ThemeConfig,
    pub secondary_screen: ScreenConfig,
}

fn default_shortcuts() -> Vec<ShortcutItem> {
    vec![
        ShortcutItem {
            id: "lock".into(),
            label: "Lock".into(),
            command: "loginctl lock-session".into(),
            color_hex: "#38BDF8".into(),
        },
        ShortcutItem {
            id: "shot".into(),
            label: "Screenshot".into(),
            command: "grim - | wl-copy".into(),
            color_hex: "#EC4899".into(),
        },
        ShortcutItem {
            id: "mute".into(),
            label: "Mute".into(),
            command: "wpctl set-mute @DEFAULT_AUDIO_SINK@ toggle".into(),
            color_hex: "#F59E0B".into(),
        },
        ShortcutItem {
            id: "suspend".into(),
            label: "Sleep".into(),
            command: "systemctl suspend".into(),
            color_hex: "#8B5CF6".into(),
        },
    ]
}

impl Default for AppConfig {
    fn default() -> Self {
        let host_name = std::fs::read_to_string("/etc/hostname")
            .unwrap_or_else(|_| "Linux-PC".to_string())
            .trim()
            .to_string();

        let default_items = vec![
            make_default_item(
                "terminal",
                "Terminal",
                "kitty || alacritty || gnome-terminal || xterm",
                "utilities-terminal",
                "#10B981",
            ),
            make_default_item(
                "browser",
                "Browser",
                "xdg-open https://",
                "firefox",
                "#F97316",
            ),
            make_default_item(
                "files",
                "Files",
                "xdg-open ~",
                "system-file-manager",
                "#3B82F6",
            ),
            make_default_item(
                "editor",
                "Code",
                "code || nvim",
                "visual-studio-code",
                "#6366F1",
            ),
            DockItem {
                id: "screenshot".to_string(),
                label: "Shot".to_string(),
                action_type: DockActionType::ShellCommand,
                command: "grim -g \"$(slurp)\" - | wl-copy || gnome-screenshot -i".to_string(),
                icon_name: "applets-screenshooter".to_string(),
                icon_base64: load_single_icon_base64("applets-screenshooter"),
                color_hex: "#EC4899".to_string(),
            },
        ];

        Self {
            service_enabled_on_start: true,
            port: DEFAULT_PORT,
            wifi_enabled: true,
            usb_aoa_enabled: true,
            host_display_name: if host_name.is_empty() {
                "Linux-PC".to_string()
            } else {
                host_name
            },
            dock: DockConfig {
                position: DockPosition::Bottom,
                icon_size_dp: 54,
                columns: 6,
                show_labels: true,
                items: default_items,
            },
            widgets: vec![
                WidgetConfig {
                    id: "clock".into(),
                    kind: WidgetKind::Clock,
                    title: "Clock".into(),
                    enabled: true,
                    size: WidgetSize::Compact,
                    custom_command: None,
                    refresh_secs: 1,
                },
                WidgetConfig {
                    id: "sys_stats".into(),
                    kind: WidgetKind::SystemStats,
                    title: "System Monitor".into(),
                    enabled: true,
                    size: WidgetSize::Wide,
                    custom_command: None,
                    refresh_secs: 2,
                },
                WidgetConfig {
                    id: "media".into(),
                    kind: WidgetKind::MediaPlayer,
                    title: "Now Playing".into(),
                    enabled: true,
                    size: WidgetSize::Wide,
                    custom_command: None,
                    refresh_secs: 2,
                },
            ],
            shortcuts: default_shortcuts(),
            pages: PhonePagesConfig::default(),
            theme: ThemeConfig {
                accent_hex: "#38BDF8".to_string(),
                dark_mode: true,
                compact_spacing: false,
            },
            secondary_screen: ScreenConfig {
                enabled: true,
                mode: ScreenMode::Extend,
                width: 1280,
                height: 720,
                fps: 24,
                quality: 72,
                allow_touch_input: true,
            },
        }
    }
}

fn make_default_item(id: &str, label: &str, cmd: &str, icon: &str, color: &str) -> DockItem {
    DockItem {
        id: id.to_string(),
        label: label.to_string(),
        action_type: DockActionType::ShellCommand,
        command: cmd.to_string(),
        icon_name: icon.to_string(),
        icon_base64: load_single_icon_base64(icon),
        color_hex: color.to_string(),
    }
}

pub fn config_path() -> PathBuf {
    let base = dirs::config_dir().unwrap_or_else(|| PathBuf::from("."));
    base.join("binary").join("config.json")
}

pub fn load_config() -> AppConfig {
    let path = config_path();
    if let Ok(raw) = fs::read_to_string(&path)
        && let Ok(cfg) = serde_json::from_str::<AppConfig>(&raw)
    {
        return cfg;
    }
    let cfg = AppConfig::default();
    let _ = save_config(&cfg);
    cfg
}

pub fn save_config(cfg: &AppConfig) -> Result<()> {
    let path = config_path();
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).context("creating binary config directory")?;
    }
    let json = serde_json::to_string_pretty(cfg).context("serializing config")?;
    fs::write(&path, json).context("writing config.json")?;
    Ok(())
}

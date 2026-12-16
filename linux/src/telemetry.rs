use crate::protocol::{DockActionType, DockItem, ServerMessage, WindowInfo, WorkspaceInfo};
use std::collections::HashMap;
use std::process::{Command, Stdio};
use std::time::{SystemTime, UNIX_EPOCH};
use sysinfo::{Components, Networks, System};
use tracing::{debug, warn};
use zbus::Connection;
use zbus::zvariant::Value;

pub struct TelemetryCollector {
    sys: System,
    networks: Networks,
    components: Components,
    last_rx: u64,
    last_tx: u64,
    last_tick: std::time::Instant,
}

impl TelemetryCollector {
    pub fn new() -> Self {
        let mut sys = System::new_all();
        sys.refresh_all();
        let networks = Networks::new_with_refreshed_list();
        let components = Components::new_with_refreshed_list();
        let (rx, tx) = sum_network_bytes(&networks);
        Self {
            sys,
            networks,
            components,
            last_rx: rx,
            last_tx: tx,
            last_tick: std::time::Instant::now(),
        }
    }

    pub fn collect_stats(&mut self) -> ServerMessage {
        self.sys.refresh_cpu_usage();
        self.sys.refresh_memory();
        self.networks.refresh(true);
        self.components.refresh(true);

        let cpu_percent = self.sys.global_cpu_usage();
        let mem_used_gb = self.sys.used_memory() as f32 / (1024.0 * 1024.0 * 1024.0);
        let mem_total_gb = self.sys.total_memory() as f32 / (1024.0 * 1024.0 * 1024.0);

        let temp_c = self
            .components
            .iter()
            .filter_map(|c| {
                let label = c.label().to_lowercase();
                if label.contains("package")
                    || label.contains("tctl")
                    || label.contains("cpu")
                    || label.contains("core")
                {
                    c.temperature()
                } else {
                    None
                }
            })
            .next()
            .or_else(|| {
                self.components
                    .iter()
                    .filter_map(|c| c.temperature())
                    .next()
            });

        let elapsed = self.last_tick.elapsed().as_secs_f32().max(0.1);
        let (rx, tx) = sum_network_bytes(&self.networks);
        let net_down_kbps = rx.saturating_sub(self.last_rx) as f32 / 1024.0 / elapsed;
        let net_up_kbps = tx.saturating_sub(self.last_tx) as f32 / 1024.0 / elapsed;
        self.last_rx = rx;
        self.last_tx = tx;
        self.last_tick = std::time::Instant::now();

        ServerMessage::StatsUpdate {
            cpu_percent,
            mem_used_gb,
            mem_total_gb,
            temp_c,
            net_up_kbps,
            net_down_kbps,
            uptime_secs: System::uptime(),
        }
    }
}

fn sum_network_bytes(networks: &Networks) -> (u64, u64) {
    let mut rx = 0u64;
    let mut tx = 0u64;
    for (name, data) in networks.iter() {
        if name == "lo" {
            continue;
        }
        rx = rx.saturating_add(data.total_received());
        tx = tx.saturating_add(data.total_transmitted());
    }
    (rx, tx)
}

pub async fn collect_media_state() -> ServerMessage {
    let (volume_percent, muted) = read_system_volume();

    let Ok(conn) = Connection::session().await else {
        return ServerMessage::MediaUpdate {
            player: None,
            title: None,
            artist: None,
            album: None,
            status: "Stopped".to_string(),
            volume_percent,
            muted,
            art_base64: None,
        };
    };

    let Ok(dbus_proxy) = zbus::fdo::DBusProxy::new(&conn).await else {
        return ServerMessage::MediaUpdate {
            player: None,
            title: None,
            artist: None,
            album: None,
            status: "Stopped".to_string(),
            volume_percent,
            muted,
            art_base64: None,
        };
    };

    let names = dbus_proxy.list_names().await.unwrap_or_default();
    let mpris_names: Vec<String> = names
        .into_iter()
        .map(|n| n.to_string())
        .filter(|n| n.starts_with("org.mpris.MediaPlayer2."))
        .collect();

    let mut fallback_player = None;
    for bus_name in mpris_names {
        let Ok(proxy) = zbus::Proxy::new(
            &conn,
            bus_name.as_str(),
            "/org/mpris/MediaPlayer2",
            "org.mpris.MediaPlayer2.Player",
        )
        .await
        else {
            continue;
        };

        let status: String = proxy
            .get_property("PlaybackStatus")
            .await
            .unwrap_or_else(|_| "Stopped".to_string());
        let metadata: HashMap<String, zbus::zvariant::OwnedValue> =
            proxy.get_property("Metadata").await.unwrap_or_default();

        let title = metadata.get("xesam:title").and_then(extract_string);
        let album = metadata.get("xesam:album").and_then(extract_string);
        let artist = metadata.get("xesam:artist").and_then(|v| match &**v {
            Value::Array(arr) => arr
                .iter()
                .filter_map(|item| match item {
                    Value::Str(s) => Some(s.to_string()),
                    _ => None,
                })
                .next(),
            Value::Str(s) => Some(s.to_string()),
            _ => None,
        });

        let player_short = bus_name
            .trim_start_matches("org.mpris.MediaPlayer2.")
            .split('.')
            .next()
            .unwrap_or("Player")
            .to_string();

        let msg = ServerMessage::MediaUpdate {
            player: Some(player_short),
            title,
            artist,
            album,
            status: status.clone(),
            volume_percent,
            muted,
            art_base64: None,
        };

        if status == "Playing" {
            return msg;
        }
        if fallback_player.is_none() {
            fallback_player = Some(msg);
        }
    }

    fallback_player.unwrap_or(ServerMessage::MediaUpdate {
        player: None,
        title: None,
        artist: None,
        album: None,
        status: "Stopped".to_string(),
        volume_percent,
        muted,
        art_base64: None,
    })
}

fn extract_string(v: &zbus::zvariant::OwnedValue) -> Option<String> {
    match &**v {
        Value::Str(s) => Some(s.to_string()),
        _ => None,
    }
}

pub async fn handle_media_action(action: &str, value: Option<f32>) {
    match action {
        "set_volume" => {
            if let Some(v) = value {
                let pct = v.clamp(0.0, 100.0).round() as u32;
                if Command::new("wpctl")
                    .args(["set-volume", "@DEFAULT_AUDIO_SINK@", &format!("{pct}%")])
                    .output()
                    .is_err()
                {
                    let _ = Command::new("pactl")
                        .args(["set-sink-volume", "@DEFAULT_SINK@", &format!("{pct}%")])
                        .output();
                }
            }
            return;
        }
        "toggle_mute" => {
            if Command::new("wpctl")
                .args(["set-mute", "@DEFAULT_AUDIO_SINK@", "toggle"])
                .output()
                .is_err()
            {
                let _ = Command::new("pactl")
                    .args(["set-sink-mute", "@DEFAULT_SINK@", "toggle"])
                    .output();
            }
            return;
        }
        _ => {}
    }

    let method = match action {
        "play_pause" => "PlayPause",
        "next" => "Next",
        "previous" => "Previous",
        "stop" => "Stop",
        _ => return,
    };

    let Ok(conn) = Connection::session().await else {
        return;
    };
    let Ok(dbus_proxy) = zbus::fdo::DBusProxy::new(&conn).await else {
        return;
    };
    let Ok(names) = dbus_proxy.list_names().await else {
        return;
    };

    for bus_name in names
        .into_iter()
        .map(|n| n.to_string())
        .filter(|n| n.starts_with("org.mpris.MediaPlayer2."))
    {
        if let Ok(proxy) = zbus::Proxy::new(
            &conn,
            bus_name.as_str(),
            "/org/mpris/MediaPlayer2",
            "org.mpris.MediaPlayer2.Player",
        )
        .await
        {
            let _ = proxy.call_method(method, &()).await;
            break;
        }
    }
}

pub fn read_system_volume() -> (u8, bool) {
    if let Ok(out) = Command::new("wpctl")
        .args(["get-volume", "@DEFAULT_AUDIO_SINK@"])
        .output()
        && out.status.success()
    {
        let text = String::from_utf8_lossy(&out.stdout);
        let muted = text.contains("[MUTED]");
        if let Some(vol_token) = text.split_whitespace().nth(1)
            && let Ok(val) = vol_token.parse::<f32>()
        {
            return ((val * 100.0).clamp(0.0, 100.0).round() as u8, muted);
        }
    }
    if let Ok(out) = Command::new("pactl")
        .args(["get-sink-volume", "@DEFAULT_SINK@"])
        .output()
        && out.status.success()
    {
        let text = String::from_utf8_lossy(&out.stdout);
        for tok in text.split_whitespace() {
            if let Some(num) = tok.strip_suffix('%')
                && let Ok(pct) = num.parse::<u8>()
            {
                return (pct.min(100), false);
            }
        }
    }
    (50, false)
}

pub fn collect_windows_state() -> ServerMessage {
    if is_hyprland() {
        return collect_hyprland_state();
    }
    ServerMessage::WindowsUpdate {
        active_title: None,
        active_class: None,
        workspaces: Vec::new(),
        windows: Vec::new(),
    }
}

pub fn is_hyprland() -> bool {
    std::env::var_os("HYPRLAND_INSTANCE_SIGNATURE").is_some()
}

fn collect_hyprland_state() -> ServerMessage {
    let mut workspaces = Vec::new();
    let mut windows = Vec::new();
    let mut active_title = None;
    let mut active_class = None;
    let mut active_ws_id: Option<i64> = None;

    if let Ok(out) = Command::new("hyprctl")
        .args(["activeworkspace", "-j"])
        .output()
        && out.status.success()
        && let Ok(val) = serde_json::from_slice::<serde_json::Value>(&out.stdout)
    {
        active_ws_id = val.get("id").and_then(|v| v.as_i64());
    }

    if let Ok(out) = Command::new("hyprctl").args(["workspaces", "-j"]).output()
        && out.status.success()
        && let Ok(arr) = serde_json::from_slice::<Vec<serde_json::Value>>(&out.stdout)
    {
        let mut items_map: std::collections::BTreeMap<i64, WorkspaceInfo> = (1..=6)
            .map(|id| {
                (
                    id,
                    WorkspaceInfo {
                        id: id.to_string(),
                        name: id.to_string(),
                        active: Some(id) == active_ws_id,
                        windows_count: 0,
                    },
                )
            })
            .collect();

        for v in arr {
            let Some(id) = v.get("id").and_then(|x| x.as_i64()) else {
                continue;
            };
            if id < 0 {
                continue;
            }
            let name = v
                .get("name")
                .and_then(|n| n.as_str())
                .unwrap_or("")
                .to_string();
            let windows_count = v.get("windows").and_then(|w| w.as_u64()).unwrap_or(0) as u32;
            items_map.insert(
                id,
                WorkspaceInfo {
                    id: id.to_string(),
                    name: if name.is_empty() {
                        id.to_string()
                    } else {
                        name
                    },
                    active: Some(id) == active_ws_id,
                    windows_count,
                },
            );
        }
        workspaces = items_map.into_values().collect();
    }

    let mut active_addr = None;
    if let Ok(out) = Command::new("hyprctl")
        .args(["activewindow", "-j"])
        .output()
        && out.status.success()
        && let Ok(val) = serde_json::from_slice::<serde_json::Value>(&out.stdout)
    {
        active_title = val.get("title").and_then(|v| v.as_str()).map(String::from);
        active_class = val.get("class").and_then(|v| v.as_str()).map(String::from);
        active_addr = val
            .get("address")
            .and_then(|v| v.as_str())
            .map(String::from);
    }

    if let Ok(out) = Command::new("hyprctl").args(["clients", "-j"]).output()
        && out.status.success()
        && let Ok(arr) = serde_json::from_slice::<Vec<serde_json::Value>>(&out.stdout)
    {
        for v in arr.into_iter().take(24) {
            let addr = v
                .get("address")
                .and_then(|s| s.as_str())
                .unwrap_or_default()
                .to_string();
            let title = v
                .get("title")
                .and_then(|s| s.as_str())
                .unwrap_or("")
                .to_string();
            let class = v
                .get("class")
                .and_then(|s| s.as_str())
                .unwrap_or("")
                .to_string();
            let ws = v
                .get("workspace")
                .and_then(|w| w.get("name"))
                .and_then(|s| s.as_str())
                .unwrap_or("")
                .to_string();
            if addr.is_empty() || title.is_empty() {
                continue;
            }
            windows.push(WindowInfo {
                focused: active_addr.as_deref() == Some(addr.as_str()),
                id: addr,
                title,
                class,
                workspace: ws,
            });
        }
    }

    ServerMessage::WindowsUpdate {
        active_title,
        active_class,
        workspaces,
        windows,
    }
}

fn run_hyprctl_eval_or_dispatch(lua_expr: &str, legacy_args: &[&str]) {
    if let Ok(out) = Command::new("hyprctl").args(["eval", lua_expr]).output() {
        let stdout = String::from_utf8_lossy(&out.stdout);
        if out.status.success() && !stdout.trim_start().starts_with("error:") {
            return;
        }
    }
    let _ = Command::new("hyprctl").args(legacy_args).output();
}

fn lua_escape(s: &str) -> String {
    s.replace('\\', "\\\\").replace('"', "\\\"")
}

pub fn handle_window_action(action: &str, target: &str) {
    if !is_hyprland() {
        return;
    }
    let escaped = lua_escape(target);
    match action {
        "switch_workspace" => {
            let expr = format!("hl.dispatch(hl.dsp.focus({{ workspace = \"{escaped}\" }}))");
            run_hyprctl_eval_or_dispatch(&expr, &["dispatch", "workspace", target]);
        }
        "focus_window" => {
            let expr = format!("hl.dispatch(hl.dsp.focus({{ window = \"address:{escaped}\" }}))");
            run_hyprctl_eval_or_dispatch(
                &expr,
                &["dispatch", "focuswindow", &format!("address:{target}")],
            );
        }
        "close_window" => {
            let expr =
                format!("hl.dispatch(hl.dsp.window.close({{ window = \"address:{escaped}\" }}))");
            run_hyprctl_eval_or_dispatch(
                &expr,
                &["dispatch", "closewindow", &format!("address:{target}")],
            );
        }
        _ => {}
    }
}

pub fn execute_dock_item(item: &DockItem) {
    match item.action_type {
        DockActionType::LaunchApp | DockActionType::ShellCommand => {
            spawn_detached_shell(&item.command);
        }
        DockActionType::SwitchWorkspace => {
            handle_window_action("switch_workspace", &item.command);
        }
        DockActionType::MediaAction => {
            let cmd = item.command.clone();
            tokio::spawn(async move {
                handle_media_action(&cmd, None).await;
            });
        }
    }
}

pub fn spawn_detached_shell(cmd: &str) {
    if cmd.trim().is_empty() {
        return;
    }
    debug!("Launching shell command: {cmd}");
    match Command::new("sh")
        .args(["-c", cmd])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
    {
        Ok(mut child) => {
            std::thread::spawn(move || {
                let _ = child.wait();
            });
        }
        Err(e) => {
            warn!("Failed to spawn command '{cmd}': {e}");
        }
    }
}

pub fn run_custom_widget_command(cmd: &str) -> String {
    if cmd.trim().is_empty() {
        return String::new();
    }
    match Command::new("sh").args(["-c", cmd]).output() {
        Ok(out) => {
            let s = String::from_utf8_lossy(&out.stdout).trim().to_string();
            if s.is_empty() {
                String::from_utf8_lossy(&out.stderr).trim().to_string()
            } else {
                s
            }
        }
        Err(e) => format!("Error: {e}"),
    }
}

pub fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}

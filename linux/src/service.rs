use crate::config::{AppConfig, save_config};
use crate::protocol::{ClientMessage, ServerMessage};
use crate::screen::{ScreenRuntimeState, ScreenStreamer, handle_screen_input};
use crate::telemetry::{
    TelemetryCollector, collect_media_state, collect_windows_state, execute_dock_item,
    handle_media_action, handle_window_action, now_ms, run_custom_widget_command,
};
use crate::usb_aoa::{UsbStatusSnapshot, run_usb_aoa_watcher};
use crate::wifi_server::{ClientEvent, OutboundPacket, detect_lan_ip, run_wifi_server};
use std::collections::HashMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;
use tokio::sync::{Mutex, broadcast, mpsc, watch};
use tokio_util::sync::CancellationToken;
use tracing::{info, warn};

#[derive(Debug, Clone)]
pub struct ConnectedClientInfo {
    #[allow(dead_code)]
    pub id: String,
    pub device_name: String,
    pub transport: String,
    pub screen_width: u32,
    pub screen_height: u32,
}

#[derive(Debug, Clone)]
pub struct ServiceSnapshot {
    pub running: bool,
    pub lan_ip: Option<String>,
    pub port: u16,
    pub clients: Vec<ConnectedClientInfo>,
    pub usb: UsbStatusSnapshot,
    pub screen: ScreenRuntimeState,
    pub recent_logs: Vec<String>,
}

pub struct BinaryService {
    pub config: Arc<Mutex<AppConfig>>,
    running: Arc<AtomicBool>,
    service_cancel: Mutex<Option<CancellationToken>>,
    outbound_tx: broadcast::Sender<OutboundPacket>,
    clients: Arc<Mutex<HashMap<String, ConnectedClientInfo>>>,
    usb_status: Arc<Mutex<UsbStatusSnapshot>>,
    usb_probe_trigger: Arc<AtomicBool>,
    screen_streamer: Arc<Mutex<ScreenStreamer>>,
    logs: Arc<Mutex<Vec<String>>>,
    snapshot_tx: watch::Sender<ServiceSnapshot>,
    snapshot_rx: watch::Receiver<ServiceSnapshot>,
}

impl BinaryService {
    pub fn new(initial_config: AppConfig) -> Arc<Self> {
        let (outbound_tx, _) = broadcast::channel(64);
        let initial_snapshot = ServiceSnapshot {
            running: false,
            lan_ip: detect_lan_ip(),
            port: initial_config.port,
            clients: Vec::new(),
            usb: UsbStatusSnapshot::default(),
            screen: ScreenRuntimeState::default(),
            recent_logs: Vec::new(),
        };
        let (snapshot_tx, snapshot_rx) = watch::channel(initial_snapshot);
        Arc::new(Self {
            config: Arc::new(Mutex::new(initial_config)),
            running: Arc::new(AtomicBool::new(false)),
            service_cancel: Mutex::new(None),
            outbound_tx,
            clients: Arc::new(Mutex::new(HashMap::new())),
            usb_status: Arc::new(Mutex::new(UsbStatusSnapshot::default())),
            usb_probe_trigger: Arc::new(AtomicBool::new(false)),
            screen_streamer: Arc::new(Mutex::new(ScreenStreamer::new())),
            logs: Arc::new(Mutex::new(Vec::new())),
            snapshot_tx,
            snapshot_rx,
        })
    }

    pub fn subscribe_snapshot(&self) -> watch::Receiver<ServiceSnapshot> {
        self.snapshot_rx.clone()
    }

    pub async fn refresh_snapshot_channel(&self) {
        let snap = self.snapshot().await;
        let _ = self.snapshot_tx.send(snap);
    }

    pub fn is_running(&self) -> bool {
        self.running.load(Ordering::SeqCst)
    }

    pub async fn push_log(&self, line: impl Into<String>) {
        let mut logs = self.logs.lock().await;
        logs.push(line.into());
        if logs.len() > 80 {
            let drain = logs.len() - 80;
            logs.drain(..drain);
        }
    }

    pub async fn start(self: &Arc<Self>) {
        if self.is_running() {
            return;
        }
        let cfg = self.config.lock().await.clone();
        let cancel = CancellationToken::new();
        *self.service_cancel.lock().await = Some(cancel.clone());
        self.running.store(true, Ordering::SeqCst);

        let (inbound_tx, mut inbound_rx) = mpsc::unbounded_channel::<ClientEvent>();
        self.push_log(format!(
            "Service started (Wi-Fi={}, USB AOA={}, port={})",
            cfg.wifi_enabled, cfg.usb_aoa_enabled, cfg.port
        ))
        .await;
        info!("Binary Linux service starting");

        if cfg.wifi_enabled {
            let port = cfg.port;
            let host_name = cfg.host_display_name.clone();
            let c_wifi = cancel.child_token();
            let in_wifi = inbound_tx.clone();
            let out_wifi = self.outbound_tx.clone();
            let svc = self.clone();
            tokio::spawn(async move {
                if let Err(e) = run_wifi_server(port, host_name, c_wifi, in_wifi, out_wifi).await {
                    warn!("Wi-Fi server error: {e}");
                    svc.push_log(format!("Wi-Fi server error: {e}")).await;
                }
            });
        }

        if cfg.usb_aoa_enabled {
            let host_name = cfg.host_display_name.clone();
            let c_usb = cancel.child_token();
            let in_usb = inbound_tx.clone();
            let out_usb = self.outbound_tx.clone();
            let usb_st = self.usb_status.clone();
            let probe = self.usb_probe_trigger.clone();
            tokio::spawn(async move {
                run_usb_aoa_watcher(host_name, c_usb, in_usb, out_usb, usb_st, probe).await;
            });
        }

        // Inbound message processor
        let svc_in = self.clone();
        let c_in = cancel.child_token();
        tokio::spawn(async move {
            loop {
                tokio::select! {
                    _ = c_in.cancelled() => break,
                    Some(ev) = inbound_rx.recv() => {
                        svc_in.handle_client_event(ev).await;
                    }
                }
            }
        });

        // Telemetry + media + windows + custom widget broadcast loop
        let svc_tel = self.clone();
        let c_tel = cancel.child_token();
        tokio::spawn(async move {
            let mut collector = TelemetryCollector::new();
            let mut tick = 0u64;
            loop {
                tokio::select! {
                    _ = c_tel.cancelled() => break,
                    _ = tokio::time::sleep(Duration::from_secs(1)) => {}
                }
                tick += 1;
                if svc_tel.clients.lock().await.is_empty() {
                    svc_tel.refresh_snapshot_channel().await;
                    continue;
                }

                if tick % 2 == 0 {
                    let stats = collector.collect_stats();
                    svc_tel.broadcast_message(&stats);
                    let media = collect_media_state().await;
                    svc_tel.broadcast_message(&media);
                }
                let windows = tokio::task::spawn_blocking(collect_windows_state)
                    .await
                    .unwrap_or(ServerMessage::WindowsUpdate {
                        active_title: None,
                        active_class: None,
                        workspaces: Vec::new(),
                        windows: Vec::new(),
                    });
                svc_tel.broadcast_message(&windows);
                svc_tel.refresh_snapshot_channel().await;

                // Run custom command widgets on their configured interval
                let custom_widgets: Vec<(String, String, u64)> = {
                    let cfg = svc_tel.config.lock().await;
                    cfg.widgets
                        .iter()
                        .filter(|w| w.enabled && w.custom_command.is_some())
                        .map(|w| {
                            (
                                w.id.clone(),
                                w.custom_command.clone().unwrap_or_default(),
                                w.refresh_secs.max(1),
                            )
                        })
                        .collect()
                };
                for (wid, cmd, every) in custom_widgets {
                    if tick % every == 0 {
                        let out_text =
                            tokio::task::spawn_blocking(move || run_custom_widget_command(&cmd))
                                .await
                                .unwrap_or_default();
                        svc_tel.broadcast_message(&ServerMessage::WidgetOutput {
                            widget_id: wid,
                            text: out_text,
                            updated_at_ms: now_ms(),
                        });
                    }
                }
            }
        });
        self.refresh_snapshot_channel().await;
    }

    pub async fn stop(self: &Arc<Self>) {
        if !self.is_running() {
            return;
        }
        info!("Binary Linux service stopping");
        self.running.store(false, Ordering::SeqCst);
        if let Some(c) = self.service_cancel.lock().await.take() {
            c.cancel();
        }
        self.screen_streamer.lock().await.stop().await;
        self.clients.lock().await.clear();
        self.push_log("Service stopped").await;
        self.refresh_snapshot_channel().await;
    }

    pub fn trigger_usb_probe(&self) {
        self.usb_probe_trigger.store(true, Ordering::SeqCst);
    }

    pub async fn update_and_sync_config(&self, new_cfg: AppConfig) {
        {
            let mut guard = self.config.lock().await;
            *guard = new_cfg.clone();
        }
        if let Err(e) = save_config(&new_cfg) {
            warn!("Failed saving config: {e}");
        }
        self.broadcast_config(&new_cfg);
    }

    pub fn broadcast_config(&self, cfg: &AppConfig) {
        let msg = ServerMessage::ConfigSync {
            dock: cfg.dock.clone(),
            widgets: cfg.widgets.clone(),
            shortcuts: cfg.shortcuts.clone(),
            pages: cfg.pages.clone(),
            theme: cfg.theme.clone(),
            secondary_screen: cfg.secondary_screen.clone(),
        };
        self.broadcast_message(&msg);
    }

    pub fn broadcast_message(&self, msg: &ServerMessage) {
        if let Ok(json) = serde_json::to_string(msg) {
            let _ = self.outbound_tx.send(OutboundPacket::Json(json));
        }
    }

    pub async fn snapshot(&self) -> ServiceSnapshot {
        let cfg = self.config.lock().await.clone();
        let clients = self.clients.lock().await.values().cloned().collect();
        let usb = self.usb_status.lock().await.clone();
        let screen = self.screen_streamer.lock().await.state.lock().await.clone();
        let recent_logs = self.logs.lock().await.clone();
        ServiceSnapshot {
            running: self.is_running(),
            lan_ip: detect_lan_ip(),
            port: cfg.port,
            clients,
            usb,
            screen,
            recent_logs,
        }
    }

    async fn handle_client_event(self: &Arc<Self>, ev: ClientEvent) {
        if ev.disconnected {
            let removed = self.clients.lock().await.remove(&ev.client_id);
            if let Some(info) = removed {
                self.push_log(format!(
                    "Disconnected: {} ({})",
                    info.device_name, info.transport
                ))
                .await;
            }
            if self.clients.lock().await.is_empty() {
                self.screen_streamer.lock().await.stop().await;
            }
            return;
        }

        let Some(msg) = ev.message else {
            return;
        };

        match msg {
            ClientMessage::Hello {
                device_name,
                screen_width,
                screen_height,
                ..
            } => {
                self.clients.lock().await.insert(
                    ev.client_id.clone(),
                    ConnectedClientInfo {
                        id: ev.client_id.clone(),
                        device_name: device_name.clone(),
                        transport: ev.transport.clone(),
                        screen_width,
                        screen_height,
                    },
                );
                self.push_log(format!("Connected: {device_name} via {}", ev.transport))
                    .await;
                let cfg = self.config.lock().await.clone();
                self.broadcast_config(&cfg);
                let media = collect_media_state().await;
                self.broadcast_message(&media);
                let windows = tokio::task::spawn_blocking(collect_windows_state)
                    .await
                    .unwrap_or(ServerMessage::WindowsUpdate {
                        active_title: None,
                        active_class: None,
                        workspaces: Vec::new(),
                        windows: Vec::new(),
                    });
                self.broadcast_message(&windows);
                self.refresh_snapshot_channel().await;
            }
            ClientMessage::DockAction { item_id } => {
                let item_opt = {
                    let cfg = self.config.lock().await;
                    cfg.dock.items.iter().find(|i| i.id == item_id).cloned()
                };
                if let Some(item) = item_opt {
                    self.push_log(format!("Dock action: {}", item.label)).await;
                    execute_dock_item(&item);
                }
            }
            ClientMessage::MediaAction { action, value } => {
                handle_media_action(&action, value).await;
                let media = collect_media_state().await;
                self.broadcast_message(&media);
            }
            ClientMessage::WindowAction { action, target } => {
                let act = action.clone();
                let tgt = target.clone();
                let windows = tokio::task::spawn_blocking(move || {
                    handle_window_action(&act, &tgt);
                    collect_windows_state()
                })
                .await
                .unwrap_or(ServerMessage::WindowsUpdate {
                    active_title: None,
                    active_class: None,
                    workspaces: Vec::new(),
                    windows: Vec::new(),
                });
                self.broadcast_message(&windows);
            }
            ClientMessage::WidgetAction {
                widget_id,
                action,
                payload,
            } => {
                if action == "shortcut" {
                    let cmd_opt = {
                        let cfg = self.config.lock().await;
                        cfg.shortcuts
                            .iter()
                            .find(|s| s.id == widget_id)
                            .map(|s| s.command.clone())
                    }
                    .or(payload);
                    if let Some(cmd) = cmd_opt {
                        self.push_log(format!("Shortcut: {widget_id}")).await;
                        crate::telemetry::spawn_detached_shell(&cmd);
                    }
                } else if action == "run_custom" {
                    let cmd_opt = {
                        let cfg = self.config.lock().await;
                        cfg.widgets
                            .iter()
                            .find(|w| w.id == widget_id)
                            .and_then(|w| w.custom_command.clone())
                    };
                    if let Some(cmd) = cmd_opt {
                        let out_text =
                            tokio::task::spawn_blocking(move || run_custom_widget_command(&cmd))
                                .await
                                .unwrap_or_default();
                        self.broadcast_message(&ServerMessage::WidgetOutput {
                            widget_id,
                            text: out_text,
                            updated_at_ms: now_ms(),
                        });
                    }
                } else if action == "shell"
                    && let Some(cmd) = payload
                {
                    crate::telemetry::spawn_detached_shell(&cmd);
                }
            }
            ClientMessage::ScreenControl {
                action,
                mode,
                width,
                height,
                fps,
                quality,
            } => {
                if action == "start" {
                    let mut sc = self.config.lock().await.secondary_screen.clone();
                    if !sc.enabled {
                        self.broadcast_message(&ServerMessage::Toast {
                            level: "warn".into(),
                            message: "Secondary screen is disabled on Linux host".into(),
                        });
                        return;
                    }
                    if let Some(m) = mode {
                        sc.mode = m;
                    }
                    if let Some(w) = width {
                        sc.width = w;
                    }
                    if let Some(h) = height {
                        sc.height = h;
                    }
                    if let Some(f) = fps {
                        sc.fps = f;
                    }
                    if let Some(q) = quality {
                        sc.quality = q;
                    }
                    self.push_log(format!(
                        "Starting secondary screen ({}x{} @ {}fps)",
                        sc.width, sc.height, sc.fps
                    ))
                    .await;
                    self.screen_streamer
                        .lock()
                        .await
                        .start(sc, self.outbound_tx.clone())
                        .await;
                } else if action == "stop" {
                    self.push_log("Stopping secondary screen").await;
                    self.screen_streamer.lock().await.stop().await;
                }
            }
            ClientMessage::ScreenInput {
                event,
                x_norm,
                y_norm,
                dx,
                dy,
                button,
                key,
            } => {
                let allow = self.config.lock().await.secondary_screen.allow_touch_input;
                if allow {
                    let rect = self
                        .screen_streamer
                        .lock()
                        .await
                        .state
                        .lock()
                        .await
                        .monitor_rect;
                    handle_screen_input(
                        &event,
                        x_norm,
                        y_norm,
                        dx,
                        dy,
                        button,
                        key.as_deref(),
                        rect,
                    );
                }
            }
            ClientMessage::Ping { timestamp_ms } => {
                self.broadcast_message(&ServerMessage::Pong { timestamp_ms });
            }
        }
    }
}

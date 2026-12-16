use crate::config::AppConfig;
use crate::desktop_apps::{DesktopAppEntry, scan_desktop_apps};
use crate::protocol::{
    DockActionType, DockItem, DockPosition, ScreenMode, ShortcutItem, WidgetConfig, WidgetKind,
    WidgetSize,
};
use crate::service::{BinaryService, ServiceSnapshot};
use eframe::egui;
use qrcode::QrCode;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;
use tokio::runtime::Runtime;
use tokio::sync::watch;
use tray_icon::menu::{Menu, MenuEvent, MenuId, MenuItem};
use tray_icon::{Icon as TrayIconImage, TrayIconBuilder};

#[derive(PartialEq, Eq, Clone, Copy)]
enum Tab {
    Overview,
    Dock,
    Widgets,
    Screen,
}

pub struct BinaryHostApp {
    rt: Arc<Runtime>,
    service: Arc<BinaryService>,
    draft_config: AppConfig,
    dirty: bool,
    tab: Tab,
    snapshot_rx: watch::Receiver<ServiceSnapshot>,
    snapshot: ServiceSnapshot,
    installed_apps: Vec<DesktopAppEntry>,
    app_search: String,
    selected_dock_idx: Option<usize>,
    qr_texture: Option<(String, egui::TextureHandle)>,
    minimize_to_tray_on_close: bool,
    tray: Option<TrayHolder>,
}

struct TrayHolder {
    stop_flag: Arc<AtomicBool>,
    toggle_id: MenuId,
    show_id: MenuId,
    quit_id: MenuId,
}

impl Drop for TrayHolder {
    fn drop(&mut self) {
        self.stop_flag.store(true, Ordering::SeqCst);
    }
}

impl BinaryHostApp {
    pub fn new(
        rt: Arc<Runtime>,
        service: Arc<BinaryService>,
        initial_cfg: AppConfig,
        start_minimized: bool,
    ) -> Self {
        let snapshot_rx = service.subscribe_snapshot();
        let snapshot = snapshot_rx.borrow().clone();
        let installed_apps = scan_desktop_apps();
        let tray = create_tray_icon();

        if start_minimized {
            tracing::info!("Started in tray-minimized mode");
        }

        Self {
            rt,
            service,
            draft_config: initial_cfg,
            dirty: false,
            tab: Tab::Overview,
            snapshot_rx,
            snapshot,
            installed_apps,
            app_search: String::new(),
            selected_dock_idx: Some(0),
            qr_texture: None,
            minimize_to_tray_on_close: false,
            tray,
        }
    }

    fn apply_config(&mut self) {
        let cfg = self.draft_config.clone();
        let svc = self.service.clone();
        self.rt.spawn(async move {
            svc.update_and_sync_config(cfg).await;
            svc.refresh_snapshot_channel().await;
        });
        self.dirty = false;
    }

    fn toggle_service(&mut self) {
        let svc = self.service.clone();
        let cfg = self.draft_config.clone();
        if self.service.is_running() {
            self.rt.spawn(async move {
                svc.stop().await;
            });
        } else {
            self.rt.spawn(async move {
                svc.update_and_sync_config(cfg).await;
                svc.start().await;
            });
        }
    }

    fn handle_tray_events(&mut self, ctx: &egui::Context) {
        let Some(ref tray) = self.tray else {
            return;
        };
        let toggle_id = tray.toggle_id.clone();
        let show_id = tray.show_id.clone();
        let quit_id = tray.quit_id.clone();
        while let Ok(event) = MenuEvent::receiver().try_recv() {
            if event.id == toggle_id {
                self.toggle_service();
            } else if event.id == show_id {
                ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));
                ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
            } else if event.id == quit_id {
                self.rt.block_on(self.service.stop());
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
        }
    }
}

impl eframe::App for BinaryHostApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.handle_tray_events(ctx);

        if ctx.input(|i| i.viewport().close_requested()) && self.minimize_to_tray_on_close {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            ctx.send_viewport_cmd(egui::ViewportCommand::Visible(false));
        }

        if self.snapshot_rx.has_changed().unwrap_or(false) {
            self.snapshot = self.snapshot_rx.borrow_and_update().clone();
        }
        let (minimized, focused) = ctx.input(|i| {
            let vp = i.viewport();
            (vp.minimized.unwrap_or(false), vp.focused.unwrap_or(true))
        });
        if !minimized {
            let interval_ms = if focused { 500 } else { 1500 };
            ctx.request_repaint_after(Duration::from_millis(interval_ms));
        }

        // Top Control Bar
        egui::TopBottomPanel::top("header_bar").show(ctx, |ui| {
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                ui.heading("Binary Host");
                ui.add_space(8.0);

                let running = self.snapshot.running;
                let (badge_text, badge_color) = if running {
                    ("● SERVICE ON", egui::Color32::from_rgb(34, 197, 94))
                } else {
                    ("○ SERVICE OFF", egui::Color32::from_rgb(148, 163, 184))
                };
                ui.colored_label(badge_color, badge_text);

                ui.separator();
                let toggle_label = if running {
                    "Turn Service Off"
                } else {
                    "Turn Service On"
                };
                if ui.button(toggle_label).clicked() {
                    self.toggle_service();
                }

                if self.dirty {
                    if ui
                        .button(
                            egui::RichText::new("Save & Sync to Phone")
                                .color(egui::Color32::from_rgb(56, 189, 248)),
                        )
                        .clicked()
                    {
                        self.apply_config();
                    }
                }

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.button("Quit").clicked() {
                        self.rt.block_on(self.service.stop());
                        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                    }
                    ui.checkbox(&mut self.minimize_to_tray_on_close, "Tray on close");
                    ui.label(format!("{} connected", self.snapshot.clients.len()));
                });
            });
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                ui.selectable_value(&mut self.tab, Tab::Overview, "Overview & Connection");
                ui.selectable_value(&mut self.tab, Tab::Dock, "App Dock");
                ui.selectable_value(&mut self.tab, Tab::Widgets, "Widgets & Theme");
                ui.selectable_value(&mut self.tab, Tab::Screen, "Secondary Screen");
            });
            ui.add_space(4.0);
        });

        egui::CentralPanel::default().show(ctx, |ui| {
            egui::ScrollArea::vertical().show(ui, |ui| match self.tab {
                Tab::Overview => self.ui_overview(ctx, ui),
                Tab::Dock => self.ui_dock_customizer(ui),
                Tab::Widgets => self.ui_widgets_customizer(ui),
                Tab::Screen => self.ui_secondary_screen(ui),
            });
        });
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.rt.block_on(self.service.stop());
    }
}

impl BinaryHostApp {
    fn ui_overview(&mut self, ctx: &egui::Context, ui: &mut egui::Ui) {
        ui.columns(2, |cols| {
            // Left column: Wi-Fi & QR Pairing
            cols[0].group(|ui| {
                ui.heading("Wi-Fi Connection (Zero Developer Options)");
                ui.add_space(4.0);
                if ui
                    .checkbox(&mut self.draft_config.wifi_enabled, "Enable Wi-Fi WebSocket + mDNS")
                    .changed()
                {
                    self.dirty = true;
                }
                ui.horizontal(|ui| {
                    ui.label("Host Name:");
                    if ui
                        .text_edit_singleline(&mut self.draft_config.host_display_name)
                        .changed()
                    {
                        self.dirty = true;
                    }
                });
                ui.horizontal(|ui| {
                    ui.label("Port:");
                    let mut port_u32 = self.draft_config.port as u32;
                    if ui
                        .add(egui::DragValue::new(&mut port_u32).range(1024..=65535))
                        .changed()
                    {
                        self.draft_config.port = port_u32 as u16;
                        self.dirty = true;
                    }
                });
                if ui
                    .checkbox(
                        &mut self.draft_config.service_enabled_on_start,
                        "Auto-start service when Linux app opens",
                    )
                    .changed()
                {
                    self.dirty = true;
                }

                ui.separator();
                let ip = self
                    .snapshot
                    .lan_ip
                    .clone()
                    .unwrap_or_else(|| "127.0.0.1".to_string());
                let ws_url = format!("ws://{ip}:{}/ws", self.snapshot.port);
                ui.label(format!("LAN Endpoint: {ws_url}"));
                ui.small("Android discovers this automatically via mDNS (_binarydeck._tcp), or scan/type the address:");

                let qr_payload = format!(
                    "binary://pair?host={}&port={}&name={}",
                    ip, self.snapshot.port, self.draft_config.host_display_name
                );
                let tex = self.get_or_build_qr(ctx, &qr_payload);
                ui.add_space(6.0);
                ui.image((tex.id(), egui::vec2(150.0, 150.0)));
            });

            // Right column: USB AOA (No Developer Options)
            cols[1].group(|ui| {
                ui.heading("USB Connection (Android Open Accessory)");
                ui.add_space(4.0);
                ui.small("Works over a USB cable WITHOUT turning on Developer Options or USB Debugging.");
                if ui
                    .checkbox(&mut self.draft_config.usb_aoa_enabled, "Enable USB AOA auto-connect")
                    .changed()
                {
                    self.dirty = true;
                }
                ui.add_space(4.0);
                ui.label(format!("USB Status: {}", self.snapshot.usb.status_message));
                if let Some(ref active) = self.snapshot.usb.active_device {
                    ui.colored_label(
                        egui::Color32::from_rgb(34, 197, 94),
                        format!("Active AOA Device: {active}"),
                    );
                }
                if !self.snapshot.usb.candidate_devices.is_empty() {
                    ui.label(format!(
                        "Detected USB phone IDs: {}",
                        self.snapshot.usb.candidate_devices.join(", ")
                    ));
                }
                if self.snapshot.usb.permission_hint {
                    ui.colored_label(
                        egui::Color32::from_rgb(245, 158, 11),
                        "Permission needed: install linux/packaging/99-binary-aoa.rules to /etc/udev/rules.d/",
                    );
                }
                ui.add_space(4.0);
                if ui.button("Scan / Probe USB Phone Now").clicked() {
                    self.service.trigger_usb_probe();
                }
            });
        });

        ui.add_space(10.0);
        ui.group(|ui| {
            ui.heading("Connected Android Devices");
            if self.snapshot.clients.is_empty() {
                ui.label("No devices connected yet.");
            } else {
                for client in &self.snapshot.clients {
                    ui.horizontal(|ui| {
                        ui.strong(&client.device_name);
                        ui.label(format!("via {}", client.transport));
                        ui.label(format!(
                            "({}x{})",
                            client.screen_width, client.screen_height
                        ));
                    });
                }
            }
        });

        ui.add_space(10.0);
        ui.group(|ui| {
            ui.heading("Activity Log");
            for line in self.snapshot.recent_logs.iter().rev().take(12) {
                ui.monospace(line);
            }
        });
    }

    fn ui_dock_customizer(&mut self, ui: &mut egui::Ui) {
        ui.group(|ui| {
            ui.heading("Dock Layout");
            ui.horizontal(|ui| {
                ui.label("Position:");
                if ui
                    .selectable_value(
                        &mut self.draft_config.dock.position,
                        DockPosition::Bottom,
                        "Bottom Bar",
                    )
                    .changed()
                {
                    self.dirty = true;
                }
                if ui
                    .selectable_value(
                        &mut self.draft_config.dock.position,
                        DockPosition::Left,
                        "Left Rail",
                    )
                    .changed()
                {
                    self.dirty = true;
                }
                if ui
                    .selectable_value(
                        &mut self.draft_config.dock.position,
                        DockPosition::Grid,
                        "Launcher Grid",
                    )
                    .changed()
                {
                    self.dirty = true;
                }

                ui.separator();
                ui.label("Icon size:");
                if ui
                    .add(egui::Slider::new(
                        &mut self.draft_config.dock.icon_size_dp,
                        36..=84,
                    ))
                    .changed()
                {
                    self.dirty = true;
                }
                if ui
                    .checkbox(&mut self.draft_config.dock.show_labels, "Show labels")
                    .changed()
                {
                    self.dirty = true;
                }
            });
        });

        ui.add_space(8.0);
        ui.columns(2, |cols| {
            // Left: Configured Dock Items + Editor
            cols[0].group(|ui| {
                ui.horizontal(|ui| {
                    ui.heading("Configured Dock Items");
                    if ui.button("+ Custom Command").clicked() {
                        let id = format!("custom_{}", self.draft_config.dock.items.len() + 1);
                        self.draft_config.dock.items.push(DockItem {
                            id,
                            label: "Custom".into(),
                            action_type: DockActionType::ShellCommand,
                            command: "notify-send 'Binary Deck' 'Triggered!'".into(),
                            icon_name: "utilities-terminal".into(),
                            icon_base64: None,
                            color_hex: "#38BDF8".into(),
                        });
                        self.selected_dock_idx = Some(self.draft_config.dock.items.len() - 1);
                        self.dirty = true;
                    }
                });
                ui.separator();

                let mut move_up: Option<usize> = None;
                let mut move_down: Option<usize> = None;
                let mut delete_idx: Option<usize> = None;
                let len = self.draft_config.dock.items.len();

                for (idx, item) in self.draft_config.dock.items.iter().enumerate() {
                    let selected = self.selected_dock_idx == Some(idx);
                    ui.horizontal(|ui| {
                        if ui.selectable_label(selected, &item.label).clicked() {
                            self.selected_dock_idx = Some(idx);
                        }
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui.small_button("✕").clicked() {
                                delete_idx = Some(idx);
                            }
                            if idx + 1 < len && ui.small_button("↓").clicked() {
                                move_down = Some(idx);
                            }
                            if idx > 0 && ui.small_button("↑").clicked() {
                                move_up = Some(idx);
                            }
                        });
                    });
                }

                if let Some(i) = move_up {
                    self.draft_config.dock.items.swap(i, i - 1);
                    self.selected_dock_idx = Some(i - 1);
                    self.dirty = true;
                }
                if let Some(i) = move_down {
                    self.draft_config.dock.items.swap(i, i + 1);
                    self.selected_dock_idx = Some(i + 1);
                    self.dirty = true;
                }
                if let Some(i) = delete_idx {
                    self.draft_config.dock.items.remove(i);
                    self.selected_dock_idx = None;
                    self.dirty = true;
                }

                if let Some(idx) = self.selected_dock_idx
                    && let Some(item) = self.draft_config.dock.items.get_mut(idx)
                {
                    ui.separator();
                    ui.strong("Edit Selected Item");
                    if ui
                        .horizontal(|ui| {
                            ui.label("Label:");
                            ui.text_edit_singleline(&mut item.label).changed()
                        })
                        .inner
                    {
                        self.dirty = true;
                    }
                    ui.horizontal(|ui| {
                        ui.label("Type:");
                        for (kind, name) in [
                            (DockActionType::LaunchApp, "App"),
                            (DockActionType::ShellCommand, "Shell"),
                            (DockActionType::SwitchWorkspace, "Workspace"),
                            (DockActionType::MediaAction, "Media"),
                        ] {
                            if ui
                                .selectable_value(&mut item.action_type, kind, name)
                                .changed()
                            {
                                self.dirty = true;
                            }
                        }
                    });
                    if ui
                        .horizontal(|ui| {
                            ui.label("Command:");
                            ui.text_edit_singleline(&mut item.command).changed()
                        })
                        .inner
                    {
                        self.dirty = true;
                    }
                    if ui
                        .horizontal(|ui| {
                            ui.label("Color (#RRGGBB):");
                            ui.text_edit_singleline(&mut item.color_hex).changed()
                        })
                        .inner
                    {
                        self.dirty = true;
                    }
                }
            });

            // Right: Installed Linux Apps browser
            cols[1].group(|ui| {
                ui.horizontal(|ui| {
                    ui.heading("Installed Linux Apps");
                    if ui.small_button("Rescan").clicked() {
                        self.installed_apps = scan_desktop_apps();
                    }
                });
                ui.horizontal(|ui| {
                    ui.label("Filter:");
                    ui.text_edit_singleline(&mut self.app_search);
                });
                ui.separator();

                let q = self.app_search.to_lowercase();
                egui::ScrollArea::vertical()
                    .max_height(380.0)
                    .show(ui, |ui| {
                        for app in &self.installed_apps {
                            if !q.is_empty() && !app.name.to_lowercase().contains(&q) {
                                continue;
                            }
                            ui.horizontal(|ui| {
                                ui.label(&app.name);
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        if ui.small_button("+ Add").clicked() {
                                            self.draft_config.dock.items.push(DockItem {
                                                id: format!(
                                                    "{}_{}",
                                                    app.id,
                                                    self.draft_config.dock.items.len()
                                                ),
                                                label: app.name.clone(),
                                                action_type: DockActionType::LaunchApp,
                                                command: app.exec.clone(),
                                                icon_name: app.icon_name.clone(),
                                                icon_base64: app.icon_base64.clone(),
                                                color_hex: self
                                                    .draft_config
                                                    .theme
                                                    .accent_hex
                                                    .clone(),
                                            });
                                            self.dirty = true;
                                        }
                                    },
                                );
                            });
                        }
                    });
            });
        });

        ui.add_space(8.0);
        if ui.button("Apply & Push Dock Changes Now").clicked() {
            self.apply_config();
        }
    }

    fn ui_widgets_customizer(&mut self, ui: &mut egui::Ui) {
        ui.group(|ui| {
            ui.heading("Phone Pages & Visibility (Host Controls What Phone Shows)");
            ui.horizontal(|ui| {
                if ui
                    .checkbox(
                        &mut self.draft_config.pages.default_landscape,
                        "Prefer Landscape Mode",
                    )
                    .changed()
                {
                    self.dirty = true;
                }
                if ui
                    .checkbox(
                        &mut self.draft_config.pages.show_widgets_home,
                        "Home: Widgets",
                    )
                    .changed()
                {
                    self.dirty = true;
                }
                if ui
                    .checkbox(
                        &mut self.draft_config.pages.show_controls_dock_page,
                        "Page 2: Controls & Dock",
                    )
                    .changed()
                {
                    self.dirty = true;
                }
                if ui
                    .checkbox(
                        &mut self.draft_config.pages.show_screen_page,
                        "Page 3: Screen Mirror/Extend",
                    )
                    .changed()
                {
                    self.dirty = true;
                }
            });
            ui.horizontal(|ui| {
                ui.label("Page 2 Sections:");
                if ui
                    .checkbox(&mut self.draft_config.pages.show_media_controls, "Media")
                    .changed()
                {
                    self.dirty = true;
                }
                if ui
                    .checkbox(&mut self.draft_config.pages.show_volume_control, "Volume")
                    .changed()
                {
                    self.dirty = true;
                }
                if ui
                    .checkbox(&mut self.draft_config.pages.show_shortcuts, "Shortcuts")
                    .changed()
                {
                    self.dirty = true;
                }
                if ui
                    .checkbox(&mut self.draft_config.pages.show_workspaces, "Workspaces")
                    .changed()
                {
                    self.dirty = true;
                }
                if ui
                    .checkbox(&mut self.draft_config.pages.show_app_dock, "App Dock")
                    .changed()
                {
                    self.dirty = true;
                }
            });
        });

        ui.add_space(8.0);
        ui.group(|ui| {
            ui.heading("Phone Theme");
            ui.horizontal(|ui| {
                ui.label("Accent Color:");
                for (name, hex) in [
                    ("Sky", "#38BDF8"),
                    ("Emerald", "#10B981"),
                    ("Violet", "#8B5CF6"),
                    ("Amber", "#F59E0B"),
                    ("Rose", "#F43F5E"),
                ] {
                    if ui
                        .selectable_label(self.draft_config.theme.accent_hex == hex, name)
                        .clicked()
                    {
                        self.draft_config.theme.accent_hex = hex.to_string();
                        self.dirty = true;
                    }
                }
                if ui
                    .checkbox(&mut self.draft_config.theme.dark_mode, "Dark mode")
                    .changed()
                {
                    self.dirty = true;
                }
            });
        });

        ui.add_space(8.0);
        ui.group(|ui| {
            ui.horizontal(|ui| {
                ui.heading("Widgets on Phone Display");
                if ui.button("+ Add Custom Script Widget").clicked() {
                    let n = self.draft_config.widgets.len() + 1;
                    self.draft_config.widgets.push(WidgetConfig {
                        id: format!("script_{n}"),
                        kind: WidgetKind::CustomCommand,
                        title: format!("Script {n}"),
                        enabled: true,
                        size: WidgetSize::Compact,
                        custom_command: Some("uname -r".into()),
                        refresh_secs: 5,
                    });
                    self.dirty = true;
                }
            });
            ui.separator();

            let mut swap_up: Option<usize> = None;
            let mut swap_down: Option<usize> = None;
            let mut remove_idx: Option<usize> = None;
            let len = self.draft_config.widgets.len();

            for (idx, w) in self.draft_config.widgets.iter_mut().enumerate() {
                ui.group(|ui| {
                    ui.horizontal(|ui| {
                        if ui.checkbox(&mut w.enabled, "").changed() {
                            self.dirty = true;
                        }
                        if ui.text_edit_singleline(&mut w.title).changed() {
                            self.dirty = true;
                        }
                        if ui
                            .selectable_value(&mut w.size, WidgetSize::Compact, "Compact")
                            .changed()
                        {
                            self.dirty = true;
                        }
                        if ui
                            .selectable_value(&mut w.size, WidgetSize::Wide, "Wide")
                            .changed()
                        {
                            self.dirty = true;
                        }
                        if idx > 0 && ui.small_button("↑").clicked() {
                            swap_up = Some(idx);
                        }
                        if idx + 1 < len && ui.small_button("↓").clicked() {
                            swap_down = Some(idx);
                        }
                        if w.kind == WidgetKind::CustomCommand && ui.small_button("✕").clicked() {
                            remove_idx = Some(idx);
                        }
                    });
                    if w.kind == WidgetKind::CustomCommand {
                        ui.horizontal(|ui| {
                            ui.label("Shell Command:");
                            let cmd = w.custom_command.get_or_insert_with(String::new);
                            if ui.text_edit_singleline(cmd).changed() {
                                self.dirty = true;
                            }
                            ui.label("Every (s):");
                            if ui
                                .add(egui::DragValue::new(&mut w.refresh_secs).range(1..=3600))
                                .changed()
                            {
                                self.dirty = true;
                            }
                        });
                    }
                });
            }

            if let Some(i) = swap_up {
                self.draft_config.widgets.swap(i, i - 1);
                self.dirty = true;
            }
            if let Some(i) = swap_down {
                self.draft_config.widgets.swap(i, i + 1);
                self.dirty = true;
            }
            if let Some(i) = remove_idx {
                self.draft_config.widgets.remove(i);
                self.dirty = true;
            }
        });

        ui.add_space(8.0);
        ui.group(|ui| {
            ui.horizontal(|ui| {
                ui.heading("Shortcuts on Page 2");
                if ui.button("+ Add Shortcut").clicked() {
                    let n = self.draft_config.shortcuts.len() + 1;
                    self.draft_config.shortcuts.push(ShortcutItem {
                        id: format!("shortcut_{n}"),
                        label: format!("Action {n}"),
                        command: "notify-send 'Binary' 'Shortcut'".into(),
                        color_hex: self.draft_config.theme.accent_hex.clone(),
                    });
                    self.dirty = true;
                }
            });
            ui.separator();
            let mut del_sc: Option<usize> = None;
            for (idx, sc) in self.draft_config.shortcuts.iter_mut().enumerate() {
                ui.horizontal(|ui| {
                    ui.label("Label:");
                    if ui.text_edit_singleline(&mut sc.label).changed() {
                        self.dirty = true;
                    }
                    ui.label("Cmd:");
                    if ui.text_edit_singleline(&mut sc.command).changed() {
                        self.dirty = true;
                    }
                    if ui.small_button("✕").clicked() {
                        del_sc = Some(idx);
                    }
                });
            }
            if let Some(i) = del_sc {
                self.draft_config.shortcuts.remove(i);
                self.dirty = true;
            }
        });

        ui.add_space(8.0);
        if ui.button("Apply & Push Layout Now").clicked() {
            self.apply_config();
        }
    }

    fn ui_secondary_screen(&mut self, ui: &mut egui::Ui) {
        ui.group(|ui| {
            ui.heading("Secondary Screen Streaming");
            if ui
                .checkbox(
                    &mut self.draft_config.secondary_screen.enabled,
                    "Allow phone to act as secondary screen",
                )
                .changed()
            {
                self.dirty = true;
            }

            ui.horizontal(|ui| {
                ui.label("Mode:");
                if ui
                    .selectable_value(
                        &mut self.draft_config.secondary_screen.mode,
                        ScreenMode::Extend,
                        "Extend (Virtual Display)",
                    )
                    .changed()
                {
                    self.dirty = true;
                }
                if ui
                    .selectable_value(
                        &mut self.draft_config.secondary_screen.mode,
                        ScreenMode::Mirror,
                        "Mirror Primary",
                    )
                    .changed()
                {
                    self.dirty = true;
                }
            });

            ui.horizontal(|ui| {
                ui.label("Resolution:");
                for (label, w, h) in [
                    ("720p", 1280, 720),
                    ("900p", 1600, 900),
                    ("1080p", 1920, 1080),
                ] {
                    if ui
                        .selectable_label(
                            self.draft_config.secondary_screen.width == w
                                && self.draft_config.secondary_screen.height == h,
                            label,
                        )
                        .clicked()
                    {
                        self.draft_config.secondary_screen.width = w;
                        self.draft_config.secondary_screen.height = h;
                        self.dirty = true;
                    }
                }
            });

            if ui
                .add(
                    egui::Slider::new(&mut self.draft_config.secondary_screen.fps, 10..=60)
                        .text("Target FPS"),
                )
                .changed()
            {
                self.dirty = true;
            }
            if ui
                .add(
                    egui::Slider::new(&mut self.draft_config.secondary_screen.quality, 35..=95)
                        .text("JPEG Quality"),
                )
                .changed()
            {
                self.dirty = true;
            }
            if ui
                .checkbox(
                    &mut self.draft_config.secondary_screen.allow_touch_input,
                    "Allow touch & pointer input from Android",
                )
                .changed()
            {
                self.dirty = true;
            }
        });

        ui.add_space(8.0);
        ui.group(|ui| {
            ui.heading("Runtime Status");
            ui.label(format!("Backend: {}", self.snapshot.screen.backend));
            ui.label(format!(
                "Streaming: {} ({:.1} fps)",
                self.snapshot.screen.streaming, self.snapshot.screen.fps_actual
            ));
            ui.label(format!("Status: {}", self.snapshot.screen.last_message));
        });

        ui.add_space(8.0);
        if ui.button("Save Screen Settings").clicked() {
            self.apply_config();
        }
    }

    fn get_or_build_qr(&mut self, ctx: &egui::Context, payload: &str) -> egui::TextureHandle {
        if let Some((ref cached, ref tex)) = self.qr_texture
            && cached == payload
        {
            return tex.clone();
        }
        let code = QrCode::new(payload.as_bytes()).unwrap();
        let w = code.width();
        let scale = 4usize;
        let pad = 2usize;
        let img_dim = (w + pad * 2) * scale;
        let mut pixels = vec![egui::Color32::WHITE; img_dim * img_dim];
        for y in 0..w {
            for x in 0..w {
                if code[(x, y)] == qrcode::Color::Dark {
                    for sy in 0..scale {
                        for sx in 0..scale {
                            let px = (x + pad) * scale + sx;
                            let py = (y + pad) * scale + sy;
                            pixels[py * img_dim + px] = egui::Color32::BLACK;
                        }
                    }
                }
            }
        }
        let color_image = egui::ColorImage {
            size: [img_dim, img_dim],
            pixels,
        };
        let tex = ctx.load_texture("pair_qr", color_image, egui::TextureOptions::NEAREST);
        self.qr_texture = Some((payload.to_string(), tex.clone()));
        tex
    }
}

fn create_tray_icon() -> Option<TrayHolder> {
    let stop_flag = Arc::new(AtomicBool::new(false));
    let stop_clone = stop_flag.clone();
    let (tx, rx) = std::sync::mpsc::channel::<Option<(MenuId, MenuId, MenuId)>>();

    std::thread::spawn(move || {
        if gtk::init().is_err() {
            let _ = tx.send(None);
            return;
        }

        let menu = Menu::new();
        let toggle_item = MenuItem::new("Toggle Service (On / Off)", true, None);
        let show_item = MenuItem::new("Open Binary Host", true, None);
        let quit_item = MenuItem::new("Quit", true, None);
        let _ = menu.append(&toggle_item);
        let _ = menu.append(&show_item);
        let _ = menu.append(&quit_item);

        let size = 32u32;
        let mut rgba = vec![0u8; (size * size * 4) as usize];
        for y in 0..size {
            for x in 0..size {
                let idx = ((y * size + x) * 4) as usize;
                let border = x < 3 || x >= size - 3 || y < 3 || y >= size - 3;
                let inner_bar =
                    (8..24).contains(&x) && ((10..14).contains(&y) || (18..22).contains(&y));
                if border {
                    rgba[idx] = 56;
                    rgba[idx + 1] = 189;
                    rgba[idx + 2] = 248;
                    rgba[idx + 3] = 255;
                } else if inner_bar {
                    rgba[idx] = 248;
                    rgba[idx + 1] = 250;
                    rgba[idx + 2] = 252;
                    rgba[idx + 3] = 255;
                } else {
                    rgba[idx] = 15;
                    rgba[idx + 1] = 23;
                    rgba[idx + 2] = 42;
                    rgba[idx + 3] = 255;
                }
            }
        }

        let Ok(icon) = TrayIconImage::from_rgba(rgba, size, size) else {
            let _ = tx.send(None);
            return;
        };

        let Ok(_tray_icon) = TrayIconBuilder::new()
            .with_menu(Box::new(menu))
            .with_tooltip("Binary Linux Host")
            .with_icon(icon)
            .build()
        else {
            let _ = tx.send(None);
            return;
        };

        let _ = tx.send(Some((
            toggle_item.id().clone(),
            show_item.id().clone(),
            quit_item.id().clone(),
        )));

        while !stop_clone.load(Ordering::Relaxed) {
            while gtk::events_pending() {
                gtk::main_iteration_do(false);
            }
            std::thread::sleep(Duration::from_millis(40));
        }
    });

    let (toggle_id, show_id, quit_id) = rx.recv().ok()??;
    Some(TrayHolder {
        stop_flag,
        toggle_id,
        show_id,
        quit_id,
    })
}

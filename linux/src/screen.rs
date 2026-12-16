use crate::protocol::{
    SCREEN_CODEC_JPEG, ScreenConfig, ScreenMode, ServerMessage, encode_screen_packet,
};
use crate::telemetry::{is_hyprland, now_ms};
use crate::wifi_server::OutboundPacket;
use std::io::Read;
use std::process::{Command, Stdio};
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::sync::{Mutex, broadcast};
use tokio_util::sync::CancellationToken;
use tracing::{debug, info, warn};

const VIRTUAL_OUTPUT_NAME: &str = "BINARY-1";

#[derive(Debug, Clone, Default)]
pub struct ScreenRuntimeState {
    pub streaming: bool,
    pub backend: String,
    pub output_name: Option<String>,
    pub monitor_rect: Option<(i32, i32, u32, u32)>,
    pub last_message: String,
    pub fps_actual: f32,
}

pub struct ScreenStreamer {
    cancel: Option<CancellationToken>,
    pub state: Arc<Mutex<ScreenRuntimeState>>,
}

impl ScreenStreamer {
    pub fn new() -> Self {
        Self {
            cancel: None,
            state: Arc::new(Mutex::new(ScreenRuntimeState {
                streaming: false,
                backend: detect_backend_label(),
                output_name: None,
                monitor_rect: None,
                last_message: "Idle".to_string(),
                fps_actual: 0.0,
            })),
        }
    }

    pub async fn start(
        &mut self,
        cfg: ScreenConfig,
        outbound_tx: broadcast::Sender<OutboundPacket>,
    ) {
        self.stop().await;

        let cancel = CancellationToken::new();
        self.cancel = Some(cancel.clone());
        let state = self.state.clone();

        tokio::spawn(async move {
            run_screen_loop(cfg, cancel, outbound_tx, state).await;
        });
    }

    pub async fn stop(&mut self) {
        if let Some(c) = self.cancel.take() {
            c.cancel();
        }
        cleanup_virtual_output();
        let mut st = self.state.lock().await;
        st.streaming = false;
        st.output_name = None;
        st.monitor_rect = None;
        st.fps_actual = 0.0;
        st.last_message = "Stopped".to_string();
    }
}

fn detect_backend_label() -> String {
    if is_hyprland() {
        "Hyprland Headless + grim".to_string()
    } else if std::env::var_os("WAYLAND_DISPLAY").is_some() {
        "Wayland (grim mirror)".to_string()
    } else if std::env::var_os("DISPLAY").is_some() {
        "X11 (ffmpeg x11grab)".to_string()
    } else {
        "No graphical display detected".to_string()
    }
}

fn setup_virtual_output(
    mode: &ScreenMode,
    width: u32,
    height: u32,
    fps: u32,
) -> (Option<String>, String) {
    if is_hyprland() && *mode == ScreenMode::Extend {
        let _ = Command::new("hyprctl")
            .args(["output", "create", "headless", VIRTUAL_OUTPUT_NAME])
            .output();
        let mod_str = format!("{VIRTUAL_OUTPUT_NAME},{width}x{height}@{fps},auto,1");
        let _ = Command::new("hyprctl")
            .args(["keyword", "monitor", &mod_str])
            .output();
        std::thread::sleep(Duration::from_millis(250));
        return (
            Some(VIRTUAL_OUTPUT_NAME.to_string()),
            format!("Extended display {VIRTUAL_OUTPUT_NAME} ({width}x{height})"),
        );
    }
    (None, format!("Mirror display ({width}x{height})"))
}

fn cleanup_virtual_output() {
    if is_hyprland() {
        let _ = Command::new("hyprctl")
            .args(["output", "remove", VIRTUAL_OUTPUT_NAME])
            .output();
    }
}

fn query_monitor_rect(output_name: Option<&str>) -> Option<(i32, i32, u32, u32)> {
    if !is_hyprland() {
        return None;
    }
    let out = Command::new("hyprctl")
        .args(["monitors", "-j"])
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    let monitors: Vec<serde_json::Value> = serde_json::from_slice(&out.stdout).ok()?;
    for m in monitors {
        let name = m.get("name").and_then(|v| v.as_str()).unwrap_or("");
        if let Some(target) = output_name {
            if name != target {
                continue;
            }
        }
        let x = m.get("x").and_then(|v| v.as_i64()).unwrap_or(0) as i32;
        let y = m.get("y").and_then(|v| v.as_i64()).unwrap_or(0) as i32;
        let w = m.get("width").and_then(|v| v.as_u64()).unwrap_or(1280) as u32;
        let h = m.get("height").and_then(|v| v.as_u64()).unwrap_or(720) as u32;
        return Some((x, y, w, h));
    }
    None
}

async fn run_screen_loop(
    cfg: ScreenConfig,
    cancel: CancellationToken,
    outbound_tx: broadcast::Sender<OutboundPacket>,
    state: Arc<Mutex<ScreenRuntimeState>>,
) {
    let width = cfg.width.clamp(480, 2560);
    let height = cfg.height.clamp(320, 1600);
    let fps = cfg.fps.clamp(5, 60);
    let quality = cfg.quality.clamp(30, 95);

    let (output_name, msg) = setup_virtual_output(&cfg.mode, width, height, fps);
    let rect = query_monitor_rect(output_name.as_deref());
    let backend = detect_backend_label();

    {
        let mut st = state.lock().await;
        st.streaming = true;
        st.backend = backend.clone();
        st.output_name = output_name.clone();
        st.monitor_rect = rect;
        st.last_message = msg.clone();
    }

    if let Ok(json) = serde_json::to_string(&ServerMessage::ScreenStatus {
        active: true,
        mode: cfg.mode.clone(),
        width,
        height,
        backend: backend.clone(),
        message: Some(msg),
    }) {
        let _ = outbound_tx.send(OutboundPacket::Json(json));
    }

    info!("Secondary screen streamer started ({width}x{height} @ {fps}fps, backend={backend})");

    let is_wayland = std::env::var_os("WAYLAND_DISPLAY").is_some();
    if is_wayland {
        stream_wayland_grim(
            output_name,
            width,
            height,
            fps,
            quality,
            cancel.clone(),
            outbound_tx.clone(),
            state.clone(),
        )
        .await;
    } else if std::env::var_os("DISPLAY").is_some() {
        stream_x11_ffmpeg(
            width,
            height,
            fps,
            cancel.clone(),
            outbound_tx.clone(),
            state.clone(),
        )
        .await;
    } else {
        let mut st = state.lock().await;
        st.last_message = "No Wayland or X11 display available".to_string();
    }

    cleanup_virtual_output();
    {
        let mut st = state.lock().await;
        st.streaming = false;
        st.output_name = None;
        st.fps_actual = 0.0;
    }
    if let Ok(json) = serde_json::to_string(&ServerMessage::ScreenStatus {
        active: false,
        mode: cfg.mode,
        width,
        height,
        backend,
        message: Some("Stream stopped".to_string()),
    }) {
        let _ = outbound_tx.send(OutboundPacket::Json(json));
    }
}

async fn stream_wayland_grim(
    output_name: Option<String>,
    width: u32,
    height: u32,
    fps: u32,
    quality: u8,
    cancel: CancellationToken,
    outbound_tx: broadcast::Sender<OutboundPacket>,
    state: Arc<Mutex<ScreenRuntimeState>>,
) {
    let frame_interval = Duration::from_secs_f64(1.0 / fps as f64);
    let mut frames_in_window = 0u32;
    let mut fps_timer = Instant::now();

    while !cancel.is_cancelled() {
        let frame_start = Instant::now();
        let out_arg = output_name.clone();
        let q_str = quality.to_string();

        let captured = tokio::task::spawn_blocking(move || {
            let mut cmd = Command::new("grim");
            cmd.args(["-t", "jpeg", "-q", &q_str]);
            if let Some(ref o) = out_arg {
                cmd.args(["-o", o]);
            }
            cmd.arg("-");
            cmd.stdout(Stdio::piped()).stderr(Stdio::piped());
            cmd.output()
        })
        .await;

        match captured {
            Ok(Ok(out)) if out.status.success() && !out.stdout.is_empty() => {
                let pkt =
                    encode_screen_packet(now_ms(), width, height, SCREEN_CODEC_JPEG, &out.stdout);
                let _ = outbound_tx.send(OutboundPacket::Binary(Arc::new(pkt)));
                frames_in_window += 1;
            }
            Ok(Ok(out)) => {
                let err = String::from_utf8_lossy(&out.stderr).trim().to_string();
                if !err.is_empty() {
                    debug!("grim capture failed: {err}");
                    let mut st = state.lock().await;
                    st.last_message = format!("Capture warning: {err}");
                }
                tokio::time::sleep(Duration::from_millis(250)).await;
            }
            Ok(Err(e)) => {
                warn!("Could not execute grim: {e}");
                let mut st = state.lock().await;
                st.last_message = format!("grim unavailable: {e}");
                break;
            }
            Err(_) => break,
        }

        if fps_timer.elapsed() >= Duration::from_secs(1) {
            let actual = frames_in_window as f32 / fps_timer.elapsed().as_secs_f32();
            frames_in_window = 0;
            fps_timer = Instant::now();
            let mut st = state.lock().await;
            st.fps_actual = actual;
        }

        let elapsed = frame_start.elapsed();
        if elapsed < frame_interval {
            tokio::select! {
                _ = cancel.cancelled() => break,
                _ = tokio::time::sleep(frame_interval - elapsed) => {}
            }
        }
    }
}

async fn stream_x11_ffmpeg(
    width: u32,
    height: u32,
    fps: u32,
    cancel: CancellationToken,
    outbound_tx: broadcast::Sender<OutboundPacket>,
    state: Arc<Mutex<ScreenRuntimeState>>,
) {
    let display = std::env::var("DISPLAY").unwrap_or_else(|_| ":0.0".to_string());
    let size_arg = format!("{width}x{height}");
    let fps_arg = fps.to_string();

    let mut child = match Command::new("ffmpeg")
        .args([
            "-loglevel",
            "error",
            "-f",
            "x11grab",
            "-video_size",
            &size_arg,
            "-framerate",
            &fps_arg,
            "-i",
            &display,
            "-f",
            "image2pipe",
            "-vcodec",
            "mjpeg",
            "-q:v",
            "6",
            "-",
        ])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
    {
        Ok(c) => c,
        Err(e) => {
            let mut st = state.lock().await;
            st.last_message = format!("ffmpeg x11grab unavailable: {e}");
            return;
        }
    };

    let Some(mut stdout) = child.stdout.take() else {
        let _ = child.kill();
        return;
    };

    let cancel_reader = cancel.clone();
    let reader_task = tokio::task::spawn_blocking(move || {
        let mut buf = Vec::with_capacity(256 * 1024);
        let mut chunk = [0u8; 32 * 1024];
        while !cancel_reader.is_cancelled() {
            match stdout.read(&mut chunk) {
                Ok(0) => break,
                Ok(n) => {
                    buf.extend_from_slice(&chunk[..n]);
                    // Split MJPEG stream on SOI (0xFF 0xD8) .. EOI (0xFF 0xD9)
                    while let Some(soi) = find_marker(&buf, 0xFF, 0xD8) {
                        if let Some(rel_eoi) = find_marker(&buf[soi + 2..], 0xFF, 0xD9) {
                            let end = soi + 2 + rel_eoi + 2;
                            let jpeg = &buf[soi..end];
                            let pkt = encode_screen_packet(
                                now_ms(),
                                width,
                                height,
                                SCREEN_CODEC_JPEG,
                                jpeg,
                            );
                            let _ = outbound_tx.send(OutboundPacket::Binary(Arc::new(pkt)));
                            buf.drain(..end);
                        } else {
                            if soi > 0 {
                                buf.drain(..soi);
                            }
                            break;
                        }
                    }
                    if buf.len() > 4 * 1024 * 1024 {
                        buf.clear();
                    }
                }
                Err(_) => break,
            }
        }
    });

    cancel.cancelled().await;
    let _ = child.kill();
    let _ = child.wait();
    let _ = reader_task.await;
}

fn find_marker(data: &[u8], b0: u8, b1: u8) -> Option<usize> {
    data.windows(2).position(|w| w[0] == b0 && w[1] == b1)
}

pub fn handle_screen_input(
    event: &str,
    x_norm: f32,
    y_norm: f32,
    dx: f32,
    dy: f32,
    button: Option<u32>,
    key: Option<&str>,
    monitor_rect: Option<(i32, i32, u32, u32)>,
) {
    let x_n = x_norm.clamp(0.0, 1.0);
    let y_n = y_norm.clamp(0.0, 1.0);
    let (mx, my, mw, mh) = monitor_rect.unwrap_or((0, 0, 1920, 1080));
    let abs_x = mx + (x_n * mw as f32).round() as i32;
    let abs_y = my + (y_n * mh as f32).round() as i32;

    if is_hyprland() && matches!(event, "tap" | "down" | "move") {
        let expr = format!("hl.dispatch(hl.dsp.cursor.move({{ x = {abs_x}, y = {abs_y} }}))");
        let eval_ok = Command::new("hyprctl")
            .args(["eval", &expr])
            .output()
            .map(|o| {
                o.status.success()
                    && !String::from_utf8_lossy(&o.stdout)
                        .trim_start()
                        .starts_with("error:")
            })
            .unwrap_or(false);
        if !eval_ok {
            let _ = Command::new("hyprctl")
                .args([
                    "dispatch",
                    "movecursor",
                    &abs_x.to_string(),
                    &abs_y.to_string(),
                ])
                .output();
        }
    }

    match event {
        "tap" => {
            let btn = button.unwrap_or(1);
            if Command::new("ydotool")
                .args(["click", if btn == 3 { "0xC1" } else { "0xC0" }])
                .output()
                .is_err()
            {
                let _ = Command::new("xdotool")
                    .args([
                        "mousemove",
                        &abs_x.to_string(),
                        &abs_y.to_string(),
                        "click",
                        &btn.to_string(),
                    ])
                    .output();
            }
        }
        "down" => {
            let _ = Command::new("ydotool").args(["click", "0x40"]).output();
        }
        "up" => {
            let _ = Command::new("ydotool").args(["click", "0x80"]).output();
        }
        "scroll" => {
            let step_y = (-dy * 3.0).round() as i32;
            let step_x = (dx * 3.0).round() as i32;
            if step_y != 0 {
                let _ = Command::new("ydotool")
                    .args([
                        "mousemove",
                        "-w",
                        "--",
                        &step_x.to_string(),
                        &step_y.to_string(),
                    ])
                    .output();
            }
        }
        "key" => {
            if let Some(k) = key {
                if Command::new("wtype").arg(k).output().is_err() {
                    let _ = Command::new("xdotool").args(["type", k]).output();
                }
            }
        }
        _ => {}
    }
}

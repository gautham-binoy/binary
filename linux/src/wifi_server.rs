use crate::protocol::{ClientMessage, MDNS_SERVICE_TYPE, ServerMessage};
use anyhow::{Context, Result};
use base64::{Engine as _, engine::general_purpose::STANDARD};
use sha1::{Digest, Sha1};
use std::net::{SocketAddr, UdpSocket};
use std::process::{Child, Command, Stdio};
use std::sync::Arc;
use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::{Mutex, broadcast, mpsc};
use tokio_util::sync::CancellationToken;
use tracing::{debug, info, warn};

const WS_MAGIC_GUID: &str = "258EAFA5-E914-47DA-95CA-C5AB0DC85B11";

#[derive(Debug, Clone)]
pub enum OutboundPacket {
    Json(String),
    Binary(Arc<Vec<u8>>),
}

#[derive(Debug, Clone)]
pub struct ClientEvent {
    pub client_id: String,
    pub transport: String,
    pub message: Option<ClientMessage>,
    pub disconnected: bool,
}

pub fn detect_lan_ip() -> Option<String> {
    let sock = UdpSocket::bind("0.0.0.0:0").ok()?;
    sock.connect("1.1.1.1:80").ok()?;
    let addr = sock.local_addr().ok()?;
    Some(addr.ip().to_string())
}

pub fn start_avahi_advertisement(host_name: &str, port: u16) -> Option<Child> {
    let child = Command::new("avahi-publish-service")
        .args([host_name, MDNS_SERVICE_TYPE, &port.to_string(), "proto=v1"])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn();

    match child {
        Ok(c) => {
            info!("mDNS advertisement started via avahi-publish-service ({host_name}:{port})");
            Some(c)
        }
        Err(e) => {
            warn!("Could not run avahi-publish-service (mDNS optional): {e}");
            None
        }
    }
}

pub async fn run_wifi_server(
    port: u16,
    host_name: String,
    cancel: CancellationToken,
    inbound_tx: mpsc::UnboundedSender<ClientEvent>,
    outbound_tx: broadcast::Sender<OutboundPacket>,
) -> Result<()> {
    let bind_addr: SocketAddr = format!("0.0.0.0:{port}").parse()?;
    let listener = TcpListener::bind(bind_addr)
        .await
        .with_context(|| format!("binding Wi-Fi WebSocket server on {bind_addr}"))?;

    info!("Wi-Fi WebSocket server listening on {bind_addr}");

    let mut avahi_child = start_avahi_advertisement(&host_name, port);

    loop {
        tokio::select! {
            _ = cancel.cancelled() => {
                info!("Stopping Wi-Fi WebSocket server");
                break;
            }
            accept_res = listener.accept() => {
                match accept_res {
                    Ok((stream, peer_addr)) => {
                        let client_id = format!("wifi-{peer_addr}");
                        let inbound = inbound_tx.clone();
                        let outbound_rx = outbound_tx.subscribe();
                        let conn_cancel = cancel.child_token();
                        let h_name = host_name.clone();
                        tokio::spawn(async move {
                            if let Err(e) = handle_connection(stream, client_id.clone(), h_name, port, inbound.clone(), outbound_rx, conn_cancel).await {
                                debug!("Wi-Fi client {client_id} closed: {e}");
                            }
                            let _ = inbound.send(ClientEvent {
                                client_id,
                                transport: "Wi-Fi".to_string(),
                                message: None,
                                disconnected: true,
                            });
                        });
                    }
                    Err(e) => {
                        warn!("TCP accept error: {e}");
                    }
                }
            }
        }
    }

    if let Some(mut child) = avahi_child.take() {
        let _ = child.kill();
        let _ = child.wait();
    }

    Ok(())
}

async fn handle_connection(
    stream: TcpStream,
    client_id: String,
    host_name: String,
    port: u16,
    inbound_tx: mpsc::UnboundedSender<ClientEvent>,
    mut outbound_rx: broadcast::Receiver<OutboundPacket>,
    cancel: CancellationToken,
) -> Result<()> {
    let _ = stream.set_nodelay(true);
    let (read_half, mut write_half) = stream.into_split();
    let mut reader = BufReader::new(read_half);

    // Read HTTP request headers
    let mut request_line = String::new();
    reader.read_line(&mut request_line).await?;
    if request_line.is_empty() {
        return Ok(());
    }

    let mut ws_key: Option<String> = None;
    let mut is_upgrade = false;
    loop {
        let mut line = String::new();
        reader.read_line(&mut line).await?;
        let trimmed = line.trim();
        if trimmed.is_empty() {
            break;
        }
        if let Some((k, v)) = trimmed.split_once(':') {
            if k.eq_ignore_ascii_case("Sec-WebSocket-Key") {
                ws_key = Some(v.trim().to_string());
            } else if k.eq_ignore_ascii_case("Upgrade")
                && v.trim().eq_ignore_ascii_case("websocket")
            {
                is_upgrade = true;
            }
        }
    }

    if !is_upgrade || ws_key.is_none() {
        // Serve a friendly HTTP status JSON response for browser / health checks
        let ip = detect_lan_ip().unwrap_or_else(|| "127.0.0.1".to_string());
        let body = serde_json::json!({
            "service": "Binary Linux Host",
            "host_name": host_name,
            "ws_url": format!("ws://{ip}:{port}/ws"),
            "status": "online"
        })
        .to_string();
        let resp = format!(
            "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
            body.len(),
            body
        );
        write_half.write_all(resp.as_bytes()).await?;
        return Ok(());
    }

    let accept_key = compute_ws_accept(&ws_key.unwrap());
    let handshake = format!(
        "HTTP/1.1 101 Switching Protocols\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Accept: {accept_key}\r\n\r\n"
    );
    write_half.write_all(handshake.as_bytes()).await?;

    let writer = Arc::new(Mutex::new(write_half));

    // Send immediate Welcome packet
    let welcome = ServerMessage::Welcome {
        host_name,
        protocol_version: crate::protocol::PROTOCOL_VERSION,
        session_id: uuid::Uuid::new_v4().to_string(),
        service_active: true,
    };
    if let Ok(json) = serde_json::to_string(&welcome) {
        let mut w = writer.lock().await;
        write_ws_frame(&mut *w, 0x1, json.as_bytes()).await?;
    }

    let writer_clone = writer.clone();
    let cancel_writer = cancel.clone();
    let write_task = tokio::spawn(async move {
        loop {
            tokio::select! {
                _ = cancel_writer.cancelled() => break,
                pkt = outbound_rx.recv() => {
                    match pkt {
                        Ok(OutboundPacket::Json(text)) => {
                            let mut w = writer_clone.lock().await;
                            if write_ws_frame(&mut *w, 0x1, text.as_bytes()).await.is_err() {
                                break;
                            }
                        }
                        Ok(OutboundPacket::Binary(bytes)) => {
                            let mut w = writer_clone.lock().await;
                            if write_ws_frame(&mut *w, 0x2, &bytes).await.is_err() {
                                break;
                            }
                        }
                        Err(broadcast::error::RecvError::Lagged(_)) => continue,
                        Err(broadcast::error::RecvError::Closed) => break,
                    }
                }
            }
        }
    });

    // Read loop
    let mut fragmented_buf = Vec::<u8>::new();
    let mut fragmented_opcode = 0u8;
    loop {
        let frame = tokio::select! {
            _ = cancel.cancelled() => break,
            res = read_ws_frame(&mut reader) => {
                match res {
                    Ok(Some(f)) => f,
                    Ok(None) => break,
                    Err(_) => break,
                }
            }
        };

        match frame.opcode {
            0x8 => {
                // Close
                let mut w = writer.lock().await;
                let _ = write_ws_frame(&mut *w, 0x8, &[]).await;
                break;
            }
            0x9 => {
                // Ping -> Pong
                let mut w = writer.lock().await;
                let _ = write_ws_frame(&mut *w, 0xA, &frame.payload).await;
            }
            0xA => {} // Pong
            0x1 | 0x2 => {
                if frame.fin {
                    if frame.opcode == 0x1
                        && let Ok(text) = String::from_utf8(frame.payload)
                        && let Ok(msg) = serde_json::from_str::<ClientMessage>(&text)
                    {
                        let _ = inbound_tx.send(ClientEvent {
                            client_id: client_id.clone(),
                            transport: "Wi-Fi".to_string(),
                            message: Some(msg),
                            disconnected: false,
                        });
                    }
                } else {
                    fragmented_opcode = frame.opcode;
                    fragmented_buf = frame.payload;
                }
            }
            0x0 => {
                // Continuation
                fragmented_buf.extend_from_slice(&frame.payload);
                if frame.fin && fragmented_opcode == 0x1 {
                    let payload = std::mem::take(&mut fragmented_buf);
                    if let Ok(text) = String::from_utf8(payload)
                        && let Ok(msg) = serde_json::from_str::<ClientMessage>(&text)
                    {
                        let _ = inbound_tx.send(ClientEvent {
                            client_id: client_id.clone(),
                            transport: "Wi-Fi".to_string(),
                            message: Some(msg),
                            disconnected: false,
                        });
                    }
                }
            }
            _ => {}
        }
    }

    cancel.cancel();
    let _ = write_task.await;
    Ok(())
}

fn compute_ws_accept(client_key: &str) -> String {
    let mut hasher = Sha1::new();
    hasher.update(client_key.as_bytes());
    hasher.update(WS_MAGIC_GUID.as_bytes());
    STANDARD.encode(hasher.finalize())
}

#[cfg(test)]
mod tests {
    use super::compute_ws_accept;

    #[test]
    fn rfc6455_accept_key_vector() {
        assert_eq!(
            compute_ws_accept("dGhlIHNhbXBsZSBub25jZQ=="),
            "s3pPLMBiTxaQ9kYGzzhZRbK+xOo="
        );
    }
}

struct WsFrame {
    fin: bool,
    opcode: u8,
    payload: Vec<u8>,
}

async fn read_ws_frame<R: tokio::io::AsyncRead + Unpin>(reader: &mut R) -> Result<Option<WsFrame>> {
    let mut header = [0u8; 2];
    if reader.read_exact(&mut header).await.is_err() {
        return Ok(None);
    }

    let fin = (header[0] & 0x80) != 0;
    let opcode = header[0] & 0x0F;
    let masked = (header[1] & 0x80) != 0;
    let len7 = (header[1] & 0x7F) as u64;

    let payload_len = match len7 {
        0..=125 => len7 as usize,
        126 => {
            let mut ext = [0u8; 2];
            reader.read_exact(&mut ext).await?;
            u16::from_be_bytes(ext) as usize
        }
        _ => {
            let mut ext = [0u8; 8];
            reader.read_exact(&mut ext).await?;
            let len = u64::from_be_bytes(ext);
            if len > 16 * 1024 * 1024 {
                anyhow::bail!("WebSocket frame too large");
            }
            len as usize
        }
    };

    let mask = if masked {
        let mut m = [0u8; 4];
        reader.read_exact(&mut m).await?;
        Some(m)
    } else {
        None
    };

    let mut payload = vec![0u8; payload_len];
    if payload_len > 0 {
        reader.read_exact(&mut payload).await?;
    }

    if let Some(m) = mask {
        for (i, b) in payload.iter_mut().enumerate() {
            *b ^= m[i % 4];
        }
    }

    Ok(Some(WsFrame {
        fin,
        opcode,
        payload,
    }))
}

async fn write_ws_frame<W: tokio::io::AsyncWrite + Unpin>(
    writer: &mut W,
    opcode: u8,
    payload: &[u8],
) -> Result<()> {
    let mut header = Vec::with_capacity(10);
    header.push(0x80 | (opcode & 0x0F));
    let len = payload.len();
    if len <= 125 {
        header.push(len as u8);
    } else if len <= 65535 {
        header.push(126);
        header.extend_from_slice(&(len as u16).to_be_bytes());
    } else {
        header.push(127);
        header.extend_from_slice(&(len as u64).to_be_bytes());
    }
    writer.write_all(&header).await?;
    if !payload.is_empty() {
        writer.write_all(payload).await?;
    }
    writer.flush().await?;
    Ok(())
}

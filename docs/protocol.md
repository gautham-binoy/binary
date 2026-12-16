# Binary Wire Protocol (v1)

`Binary` uses a transport-agnostic message protocol shared across both **Wi-Fi (WebSocket)** and **USB (Android Open Accessory / AOA)**.

## 1. Framing

### Wi-Fi (WebSocket)
- **Text frames**: UTF-8 JSON objects (`ClientMessage` or `ServerMessage`, tagged with `"type"`).
- **Binary frames**: Screen display packets with a 13-byte header:
  - Bytes `0..8`: `timestamp_ms` (`u64` big-endian)
  - Bytes `8..12`: `width` (`u32` big-endian)
  - Bytes `12..16`: `height` (`u32` big-endian)
  - Byte `16`: `codec` (`0 = JPEG`, `1 = H264 Annex-B`)
  - Bytes `17..`: encoded frame payload

*(Note: 17-byte header: 8 + 4 + 4 + 1 = 17 bytes.)*

### USB (Android Open Accessory - AOA Bulk Stream)
Because raw USB bulk endpoints are byte streams without message boundaries, every packet is framed with a 5-byte prefix:
- Byte `0`: `channel`
  - `0x01`: UTF-8 JSON control/state packet
  - `0x02`: Binary screen frame (same 17-byte header + payload as WebSocket binary frame)
  - `0x03`: Heartbeat ping/pong
- Bytes `1..5`: `length` (`u32` big-endian, max 16 MiB)
- Bytes `5..5+length`: payload bytes

## 2. USB Open Accessory (AOA) Handshake (No Developer Options Needed)
Linux uses `libusb-1.0` to probe attached Android devices without ADB:
1. `GET_PROTOCOL` (`bmRequestType=0xC0`, `bRequest=51`, `wValue=0`, `wIndex=0`) -> 2-byte LE protocol version (`>= 1`).
2. `SEND_STRING` (`bmRequestType=0x40`, `bRequest=52`):
   - `wIndex=0`: `"BinaryDeck"` (Manufacturer)
   - `wIndex=1`: `"BinaryLinuxHost"` (Model)
   - `wIndex=2`: `"Binary Dock, Widgets & Secondary Display"` (Description)
   - `wIndex=3`: `"1.0"` (Version)
   - `wIndex=4`: `"https://github.com/gautham-binoy/binary"` (URI)
   - `wIndex=5`: `"binary-host-1"` (Serial)
3. `ACCESSORY_START` (`bmRequestType=0x40`, `bRequest=53`)
4. Device re-enumerates as Google AOA VID `0x18D1`, PID `0x2D00` (or `0x2D01`/`0x2D04`/`0x2D05`).
5. Linux opens interface `0` bulk IN/OUT endpoints; Android receives `USB_ACCESSORY_ATTACHED` and opens `ParcelFileDescriptor` via `UsbManager`.

## 3. Wi-Fi Discovery (No Developer Options Needed)
- Linux advertises `_binarydeck._tcp.local.` on the configured TCP/WebSocket port (default `57421`) via Avahi (`avahi-publish-service` / D-Bus).
- Android discovers hosts using `android.net.nsd.NsdManager`.
- Manual `host:port` connection and QR code pairing payload (`binary://pair?host=<ip>&port=<port>&pin=<pin>`) are also supported.

## 4. JSON Message Types

### Android -> Linux (`ClientMessage`)
- `hello`: `{ device_name, app_version, screen_width, screen_height, capabilities }`
- `dock_action`: `{ item_id }`
- `media_action`: `{ action: "play_pause"|"next"|"previous"|"set_volume"|"toggle_mute", value?: number }`
- `window_action`: `{ action: "focus_window"|"close_window"|"switch_workspace", target: string }`
- `widget_action`: `{ widget_id, action, payload?: string }`
- `screen_control`: `{ action: "start"|"stop", mode: "extend"|"mirror", width, height, fps, quality }`
- `screen_input`: `{ event: "tap"|"down"|"move"|"up"|"scroll"|"key", x_norm, y_norm, dx?, dy?, button?, key? }`
- `ping`: `{ timestamp_ms }`

### Linux -> Android (`ServerMessage`)
- `welcome`: `{ host_name, protocol_version, session_id, server_running }`
- `config_sync`: `{ dock: DockConfig, widgets: WidgetConfig[], theme: ThemeConfig, secondary_screen: ScreenConfig }`
- `stats_update`: `{ cpu_percent, mem_used_gb, mem_total_gb, temp_c?, net_up_kbps, net_down_kbps, uptime_secs }`
- `media_update`: `{ player?, title?, artist?, album?, status, volume_percent, muted, art_base64? }`
- `windows_update`: `{ active_title?, active_class?, workspaces: WorkspaceInfo[], windows: WindowInfo[] }`
- `widget_output`: `{ widget_id, text, updated_at_ms }`
- `screen_status`: `{ active, mode, width, height, backend, message? }`
- `toast`: `{ level: "info"|"warn"|"error", message }`
- `pong`: `{ timestamp_ms }`

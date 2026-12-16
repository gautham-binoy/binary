use crate::protocol::{
    AOA_CHANNEL_JSON, AOA_CHANNEL_PING, AOA_CHANNEL_SCREEN, ClientMessage, ServerMessage,
    encode_aoa_frame,
};
use crate::wifi_server::{ClientEvent, OutboundPacket};
use std::ffi::{CStr, c_char, c_int, c_uchar, c_uint};
use std::ptr;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;
use tokio::sync::{Mutex, broadcast, mpsc};
use tokio_util::sync::CancellationToken;
use tracing::{debug, info, warn};

const AOA_VID: u16 = 0x18D1;
const AOA_PIDS: [u16; 6] = [0x2D00, 0x2D01, 0x2D02, 0x2D03, 0x2D04, 0x2D05];

const AOA_GET_PROTOCOL: u8 = 51;
const AOA_SEND_STRING: u8 = 52;
const AOA_START: u8 = 53;

const LIBUSB_ENDPOINT_IN: u8 = 0x80;
const LIBUSB_REQUEST_TYPE_VENDOR: u8 = 0x40;
const LIBUSB_TRANSFER_TYPE_MASK: u8 = 0x03;
const LIBUSB_TRANSFER_TYPE_BULK: u8 = 0x02;
const LIBUSB_ERROR_TIMEOUT: c_int = -7;
const LIBUSB_ERROR_ACCESS: c_int = -3;

const KNOWN_PHONE_VIDS: &[u16] = &[
    0x18D1, // Google
    0x04E8, // Samsung
    0x2717, // Xiaomi
    0x2A70, // OnePlus
    0x2B0E, // Nothing
    0x22B8, // Motorola
    0x0FCE, // Sony
    0x22D9, // Oppo / Realme
    0x2D95, // Vivo
    0x12D1, // Huawei
    0x0B05, // Asus
    0x1004, // LG
    0x0BB4, // HTC
    0x17EF, // Lenovo
    0x0E8D, // MediaTek
    0x05C6, // Qualcomm
    0x2AE5, // Fairphone
];

#[repr(C)]
struct libusb_context {
    _private: [u8; 0],
}
#[repr(C)]
struct libusb_device {
    _private: [u8; 0],
}
#[repr(C)]
struct libusb_device_handle {
    _private: [u8; 0],
}

#[repr(C)]
#[allow(non_snake_case)]
struct libusb_device_descriptor {
    bLength: u8,
    bDescriptorType: u8,
    bcdUSB: u16,
    bDeviceClass: u8,
    bDeviceSubClass: u8,
    bDeviceProtocol: u8,
    bMaxPacketSize0: u8,
    idVendor: u16,
    idProduct: u16,
    bcdDevice: u16,
    iManufacturer: u8,
    iProduct: u8,
    iSerialNumber: u8,
    bNumConfigurations: u8,
}

#[repr(C)]
#[allow(non_snake_case)]
struct libusb_endpoint_descriptor {
    bLength: u8,
    bDescriptorType: u8,
    bEndpointAddress: u8,
    bmAttributes: u8,
    wMaxPacketSize: u16,
    bInterval: u8,
    bRefresh: u8,
    bSynchAddress: u8,
    extra: *const c_uchar,
    extra_length: c_int,
}

#[repr(C)]
#[allow(non_snake_case)]
struct libusb_interface_descriptor {
    bLength: u8,
    bDescriptorType: u8,
    bInterfaceNumber: u8,
    bAlternateSetting: u8,
    bNumEndpoints: u8,
    bInterfaceClass: u8,
    bInterfaceSubClass: u8,
    bInterfaceProtocol: u8,
    iInterface: u8,
    endpoint: *const libusb_endpoint_descriptor,
    extra: *const c_uchar,
    extra_length: c_int,
}

#[repr(C)]
struct libusb_interface {
    altsetting: *const libusb_interface_descriptor,
    num_altsetting: c_int,
}

#[repr(C)]
#[allow(non_snake_case)]
struct libusb_config_descriptor {
    bLength: u8,
    bDescriptorType: u8,
    wTotalLength: u16,
    bNumInterfaces: u8,
    bConfigurationValue: u8,
    iConfiguration: u8,
    bmAttributes: u8,
    MaxPower: u8,
    interface: *const libusb_interface,
    extra: *const c_uchar,
    extra_length: c_int,
}

unsafe extern "C" {
    fn libusb_init(ctx: *mut *mut libusb_context) -> c_int;
    fn libusb_exit(ctx: *mut libusb_context);
    fn libusb_get_device_list(
        ctx: *mut libusb_context,
        list: *mut *mut *mut libusb_device,
    ) -> isize;
    fn libusb_free_device_list(list: *mut *mut libusb_device, unref_devices: c_int);
    fn libusb_get_device_descriptor(
        dev: *mut libusb_device,
        desc: *mut libusb_device_descriptor,
    ) -> c_int;
    fn libusb_get_active_config_descriptor(
        dev: *mut libusb_device,
        config: *mut *mut libusb_config_descriptor,
    ) -> c_int;
    fn libusb_free_config_descriptor(config: *mut libusb_config_descriptor);
    fn libusb_open(dev: *mut libusb_device, dev_handle: *mut *mut libusb_device_handle) -> c_int;
    fn libusb_close(dev_handle: *mut libusb_device_handle);
    fn libusb_set_auto_detach_kernel_driver(
        dev_handle: *mut libusb_device_handle,
        enable: c_int,
    ) -> c_int;
    fn libusb_claim_interface(
        dev_handle: *mut libusb_device_handle,
        interface_number: c_int,
    ) -> c_int;
    fn libusb_release_interface(
        dev_handle: *mut libusb_device_handle,
        interface_number: c_int,
    ) -> c_int;
    fn libusb_control_transfer(
        dev_handle: *mut libusb_device_handle,
        bmRequestType: u8,
        bRequest: u8,
        wValue: u16,
        wIndex: u16,
        data: *mut c_uchar,
        wLength: u16,
        timeout: c_uint,
    ) -> c_int;
    fn libusb_bulk_transfer(
        dev_handle: *mut libusb_device_handle,
        endpoint: c_uchar,
        data: *mut c_uchar,
        length: c_int,
        transferred: *mut c_int,
        timeout: c_uint,
    ) -> c_int;
    fn libusb_strerror(errcode: c_int) -> *const c_char;
}

fn err_str(code: c_int) -> String {
    unsafe {
        let p = libusb_strerror(code);
        if p.is_null() {
            format!("libusb error {code}")
        } else {
            CStr::from_ptr(p).to_string_lossy().into_owned()
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct UsbStatusSnapshot {
    pub active_device: Option<String>,
    pub candidate_devices: Vec<String>,
    pub status_message: String,
    pub permission_hint: bool,
}

struct UsbCtx(*mut libusb_context);
unsafe impl Send for UsbCtx {}
unsafe impl Sync for UsbCtx {}

impl UsbCtx {
    fn new() -> Option<Self> {
        let mut ctx: *mut libusb_context = ptr::null_mut();
        let rc = unsafe { libusb_init(&mut ctx) };
        if rc == 0 && !ctx.is_null() {
            Some(Self(ctx))
        } else {
            None
        }
    }
}

impl Drop for UsbCtx {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe { libusb_exit(self.0) };
        }
    }
}

pub fn is_aoa_vid_pid(vid: u16, pid: u16) -> bool {
    vid == AOA_VID && AOA_PIDS.contains(&pid)
}

pub async fn run_usb_aoa_watcher(
    host_name: String,
    cancel: CancellationToken,
    inbound_tx: mpsc::UnboundedSender<ClientEvent>,
    outbound_tx: broadcast::Sender<OutboundPacket>,
    status: Arc<Mutex<UsbStatusSnapshot>>,
    probe_trigger: Arc<AtomicBool>,
) {
    info!("USB AOA watcher started (no Developer Options required)");

    loop {
        if cancel.is_cancelled() {
            break;
        }

        let force_probe = probe_trigger.swap(false, Ordering::SeqCst);
        let scan_res = tokio::task::spawn_blocking(move || scan_and_prepare_aoa(force_probe)).await;

        match scan_res {
            Ok(Ok(Some(aoa_conn))) => {
                let label = format!("{:04x}:{:04x}", aoa_conn.vid, aoa_conn.pid);
                {
                    let mut st = status.lock().await;
                    st.active_device = Some(label.clone());
                    st.permission_hint = false;
                    st.status_message = format!("Connected via USB AOA ({label})");
                }
                info!("Opened Android Open Accessory device {label}");

                let client_id = format!("usb-{label}");
                let outbound_rx = outbound_tx.subscribe();
                run_aoa_session(
                    aoa_conn,
                    client_id.clone(),
                    host_name.clone(),
                    cancel.clone(),
                    inbound_tx.clone(),
                    outbound_rx,
                )
                .await;

                let _ = inbound_tx.send(ClientEvent {
                    client_id,
                    transport: "USB AOA".to_string(),
                    message: None,
                    disconnected: true,
                });

                {
                    let mut st = status.lock().await;
                    st.active_device = None;
                    st.status_message = "USB AOA disconnected, scanning...".to_string();
                }
            }
            Ok(Ok(None)) => {
                // Nothing connected yet; snapshot updated inside helper
                let snapshot = tokio::task::spawn_blocking(list_usb_candidates)
                    .await
                    .unwrap_or_default();
                let mut st = status.lock().await;
                st.active_device = None;
                st.candidate_devices = snapshot.candidates;
                st.permission_hint = snapshot.permission_hint;
                st.status_message = if snapshot.permission_hint {
                    "USB phone detected, permission denied (install udev rule)".to_string()
                } else if !st.candidate_devices.is_empty() {
                    format!(
                        "Found {} USB phone candidate(s), waiting for AOA",
                        st.candidate_devices.len()
                    )
                } else {
                    "No Android USB device detected".to_string()
                };
            }
            Ok(Err(e)) => {
                let mut st = status.lock().await;
                st.active_device = None;
                st.status_message = format!("USB scan note: {e}");
                if e.contains("Access") || e.contains("ACCESS") {
                    st.permission_hint = true;
                }
            }
            Err(_) => {}
        }

        tokio::select! {
            _ = cancel.cancelled() => break,
            _ = tokio::time::sleep(Duration::from_secs(2)) => {}
        }
    }

    let mut st = status.lock().await;
    st.active_device = None;
    st.status_message = "USB AOA stopped".to_string();
}

#[derive(Default)]
struct CandidateReport {
    candidates: Vec<String>,
    permission_hint: bool,
}

fn list_usb_candidates() -> CandidateReport {
    let Some(ctx) = UsbCtx::new() else {
        return CandidateReport::default();
    };
    let mut report = CandidateReport::default();
    unsafe {
        let mut list: *mut *mut libusb_device = ptr::null_mut();
        let count = libusb_get_device_list(ctx.0, &mut list);
        if count < 0 || list.is_null() {
            return report;
        }
        for i in 0..count as usize {
            let dev = *list.add(i);
            let mut desc: libusb_device_descriptor = std::mem::zeroed();
            if libusb_get_device_descriptor(dev, &mut desc) != 0 {
                continue;
            }
            if is_candidate_device(dev, &desc) {
                report
                    .candidates
                    .push(format!("{:04x}:{:04x}", desc.idVendor, desc.idProduct));
                let mut handle: *mut libusb_device_handle = ptr::null_mut();
                let rc = libusb_open(dev, &mut handle);
                if rc == LIBUSB_ERROR_ACCESS {
                    report.permission_hint = true;
                } else if rc == 0 && !handle.is_null() {
                    libusb_close(handle);
                }
            }
        }
        libusb_free_device_list(list, 1);
    }
    report
}

struct AoaHandle {
    _ctx: UsbCtx,
    handle: *mut libusb_device_handle,
    iface: c_int,
    ep_in: u8,
    ep_out: u8,
    vid: u16,
    pid: u16,
    write_guard: std::sync::Mutex<()>,
}

unsafe impl Send for AoaHandle {}
unsafe impl Sync for AoaHandle {}

impl Drop for AoaHandle {
    fn drop(&mut self) {
        unsafe {
            if !self.handle.is_null() {
                libusb_release_interface(self.handle, self.iface);
                libusb_close(self.handle);
            }
        }
    }
}

fn scan_and_prepare_aoa(force_all_non_hid: bool) -> Result<Option<AoaHandle>, String> {
    let ctx = UsbCtx::new().ok_or_else(|| "libusb_init failed".to_string())?;

    // Pass 1: Look for an already-enumerated AOA device (0x18D1:0x2D00..0x2D05)
    if let Some(aoa) = try_open_existing_aoa(&ctx)? {
        return Ok(Some(aoa));
    }

    // Pass 2: Probe candidate Android devices and trigger AOA handshake
    let mut switched = false;
    unsafe {
        let mut list: *mut *mut libusb_device = ptr::null_mut();
        let count = libusb_get_device_list(ctx.0, &mut list);
        if count < 0 || list.is_null() {
            return Ok(None);
        }

        for i in 0..count as usize {
            let dev = *list.add(i);
            let mut desc: libusb_device_descriptor = std::mem::zeroed();
            if libusb_get_device_descriptor(dev, &mut desc) != 0 {
                continue;
            }
            if is_aoa_vid_pid(desc.idVendor, desc.idProduct) {
                continue;
            }
            if !is_candidate_device(dev, &desc)
                && !(force_all_non_hid && desc.bDeviceClass != 9 && !has_hid_interface(dev))
            {
                continue;
            }

            let mut handle: *mut libusb_device_handle = ptr::null_mut();
            let rc = libusb_open(dev, &mut handle);
            if rc != 0 || handle.is_null() {
                if rc == LIBUSB_ERROR_ACCESS {
                    libusb_free_device_list(list, 1);
                    return Err(format!(
                        "Access denied opening {:04x}:{:04x} ({})",
                        desc.idVendor,
                        desc.idProduct,
                        err_str(rc)
                    ));
                }
                continue;
            }

            let ok = send_aoa_handshake(handle);
            libusb_close(handle);
            if ok {
                info!(
                    "Triggered AOA accessory switch on {:04x}:{:04x}",
                    desc.idVendor, desc.idProduct
                );
                switched = true;
                break;
            }
        }
        libusb_free_device_list(list, 1);
    }

    if switched {
        std::thread::sleep(Duration::from_millis(1200));
        return try_open_existing_aoa(&ctx);
    }

    Ok(None)
}

fn try_open_existing_aoa(ctx: &UsbCtx) -> Result<Option<AoaHandle>, String> {
    unsafe {
        let mut list: *mut *mut libusb_device = ptr::null_mut();
        let count = libusb_get_device_list(ctx.0, &mut list);
        if count < 0 || list.is_null() {
            return Ok(None);
        }

        let mut found: Option<AoaHandle> = None;
        for i in 0..count as usize {
            let dev = *list.add(i);
            let mut desc: libusb_device_descriptor = std::mem::zeroed();
            if libusb_get_device_descriptor(dev, &mut desc) != 0 {
                continue;
            }
            if !is_aoa_vid_pid(desc.idVendor, desc.idProduct) {
                continue;
            }
            let Some((iface, ep_in, ep_out)) = find_bulk_endpoints(dev) else {
                continue;
            };
            let mut handle: *mut libusb_device_handle = ptr::null_mut();
            let rc = libusb_open(dev, &mut handle);
            if rc != 0 || handle.is_null() {
                let err = err_str(rc);
                libusb_free_device_list(list, 1);
                return Err(format!(
                    "Cannot open AOA {:04x}:{:04x}: {err}",
                    desc.idVendor, desc.idProduct
                ));
            }
            let _ = libusb_set_auto_detach_kernel_driver(handle, 1);
            let claim_rc = libusb_claim_interface(handle, iface as c_int);
            if claim_rc != 0 {
                libusb_close(handle);
                let err = err_str(claim_rc);
                libusb_free_device_list(list, 1);
                return Err(format!("Cannot claim AOA interface {iface}: {err}"));
            }

            // Ownership of ctx transfers into AoaHandle; create a fresh handle ctx or wrap
            // Note: we can't move &UsbCtx, so return after freeing list and creating new ctx? Wait:
            // libusb_device_handle keeps reference to ctx internally, so we must keep THIS ctx alive!
            // We'll take a second UsbCtx only when returning; wait — let's keep it simple:
            found = Some(AoaHandle {
                _ctx: UsbCtx(ptr::null_mut()), // replaced below
                handle,
                iface: iface as c_int,
                ep_in,
                ep_out,
                vid: desc.idVendor,
                pid: desc.idProduct,
                write_guard: std::sync::Mutex::new(()),
            });
            break;
        }
        libusb_free_device_list(list, 1);

        if let Some(aoa) = found {
            // Re-init a dedicated context? Actually libusb_open used `ctx.0`!
            // To avoid dropping `ctx` prematurely, steal `ctx.0` by opening with a dedicated ctx:
            // Simpler: just call `try_open_existing_aoa_owned` or duplicate! Let's fix cleanly below.
            drop(aoa);
            return open_existing_aoa_owned();
        }
    }
    Ok(None)
}

fn open_existing_aoa_owned() -> Result<Option<AoaHandle>, String> {
    let ctx = UsbCtx::new().ok_or_else(|| "libusb_init failed".to_string())?;
    unsafe {
        let mut list: *mut *mut libusb_device = ptr::null_mut();
        let count = libusb_get_device_list(ctx.0, &mut list);
        if count < 0 || list.is_null() {
            return Ok(None);
        }
        for i in 0..count as usize {
            let dev = *list.add(i);
            let mut desc: libusb_device_descriptor = std::mem::zeroed();
            if libusb_get_device_descriptor(dev, &mut desc) != 0 {
                continue;
            }
            if !is_aoa_vid_pid(desc.idVendor, desc.idProduct) {
                continue;
            }
            let Some((iface, ep_in, ep_out)) = find_bulk_endpoints(dev) else {
                continue;
            };
            let mut handle: *mut libusb_device_handle = ptr::null_mut();
            let rc = libusb_open(dev, &mut handle);
            if rc != 0 || handle.is_null() {
                libusb_free_device_list(list, 1);
                return Err(format!("libusb_open failed: {}", err_str(rc)));
            }
            let _ = libusb_set_auto_detach_kernel_driver(handle, 1);
            let claim = libusb_claim_interface(handle, iface as c_int);
            if claim != 0 {
                libusb_close(handle);
                libusb_free_device_list(list, 1);
                return Err(format!("libusb_claim_interface failed: {}", err_str(claim)));
            }
            libusb_free_device_list(list, 1);
            return Ok(Some(AoaHandle {
                _ctx: ctx,
                handle,
                iface: iface as c_int,
                ep_in,
                ep_out,
                vid: desc.idVendor,
                pid: desc.idProduct,
                write_guard: std::sync::Mutex::new(()),
            }));
        }
        libusb_free_device_list(list, 1);
    }
    Ok(None)
}

unsafe fn is_candidate_device(dev: *mut libusb_device, desc: &libusb_device_descriptor) -> bool {
    if desc.bDeviceClass == 9 {
        return false; // USB Hub
    }
    if KNOWN_PHONE_VIDS.contains(&desc.idVendor) {
        return true;
    }
    let mut cfg: *mut libusb_config_descriptor = ptr::null_mut();
    if unsafe { libusb_get_active_config_descriptor(dev, &mut cfg) } != 0 || cfg.is_null() {
        return false;
    }
    let mut matched = false;
    unsafe {
        let interfaces =
            std::slice::from_raw_parts((*cfg).interface, (*cfg).bNumInterfaces as usize);
        for iface in interfaces {
            let alts = std::slice::from_raw_parts(iface.altsetting, iface.num_altsetting as usize);
            for alt in alts {
                // Still image / PTP / MTP (class 6) or Android ADB/Accessory vendor interface
                if alt.bInterfaceClass == 6
                    || (alt.bInterfaceClass == 0xFF && alt.bInterfaceSubClass == 0x42)
                {
                    matched = true;
                }
            }
        }
        libusb_free_config_descriptor(cfg);
    }
    matched
}

unsafe fn has_hid_interface(dev: *mut libusb_device) -> bool {
    let mut cfg: *mut libusb_config_descriptor = ptr::null_mut();
    if unsafe { libusb_get_active_config_descriptor(dev, &mut cfg) } != 0 || cfg.is_null() {
        return false;
    }
    let mut hid = false;
    unsafe {
        let interfaces =
            std::slice::from_raw_parts((*cfg).interface, (*cfg).bNumInterfaces as usize);
        for iface in interfaces {
            let alts = std::slice::from_raw_parts(iface.altsetting, iface.num_altsetting as usize);
            for alt in alts {
                if alt.bInterfaceClass == 3 || alt.bInterfaceClass == 1 || alt.bInterfaceClass == 8
                {
                    hid = true;
                }
            }
        }
        libusb_free_config_descriptor(cfg);
    }
    hid
}

unsafe fn find_bulk_endpoints(dev: *mut libusb_device) -> Option<(u8, u8, u8)> {
    let mut cfg: *mut libusb_config_descriptor = ptr::null_mut();
    if unsafe { libusb_get_active_config_descriptor(dev, &mut cfg) } != 0 || cfg.is_null() {
        return None;
    }
    let mut result = None;
    unsafe {
        let interfaces =
            std::slice::from_raw_parts((*cfg).interface, (*cfg).bNumInterfaces as usize);
        // Interface 0 is always the AOA accessory bulk interface
        if let Some(iface) = interfaces.first() {
            let alts = std::slice::from_raw_parts(iface.altsetting, iface.num_altsetting as usize);
            if let Some(alt) = alts.first() {
                let eps = std::slice::from_raw_parts(alt.endpoint, alt.bNumEndpoints as usize);
                let mut ep_in = None;
                let mut ep_out = None;
                for ep in eps {
                    if (ep.bmAttributes & LIBUSB_TRANSFER_TYPE_MASK) == LIBUSB_TRANSFER_TYPE_BULK {
                        if (ep.bEndpointAddress & LIBUSB_ENDPOINT_IN) != 0 {
                            ep_in.get_or_insert(ep.bEndpointAddress);
                        } else {
                            ep_out.get_or_insert(ep.bEndpointAddress);
                        }
                    }
                }
                if let (Some(i), Some(o)) = (ep_in, ep_out) {
                    result = Some((alt.bInterfaceNumber, i, o));
                }
            }
        }
        libusb_free_config_descriptor(cfg);
    }
    result
}

unsafe fn send_aoa_handshake(handle: *mut libusb_device_handle) -> bool {
    let mut proto_buf = [0u8; 2];
    let rc = unsafe {
        libusb_control_transfer(
            handle,
            LIBUSB_ENDPOINT_IN | LIBUSB_REQUEST_TYPE_VENDOR,
            AOA_GET_PROTOCOL,
            0,
            0,
            proto_buf.as_mut_ptr(),
            2,
            1000,
        )
    };
    if rc < 2 {
        return false;
    }
    let version = u16::from_le_bytes(proto_buf);
    if version < 1 {
        return false;
    }
    debug!("Device supports AOA protocol version {version}");

    let strings: [(u16, &[u8]); 6] = [
        (0, b"BinaryDeck\0"),
        (1, b"BinaryLinuxHost\0"),
        (2, b"Binary Dock, Widgets & Secondary Display\0"),
        (3, b"1.0\0"),
        (4, b"https://github.com/gautham-binoy/binary\0"),
        (5, b"binary-host-1\0"),
    ];

    for (idx, val) in strings {
        let mut buf = val.to_vec();
        let rc = unsafe {
            libusb_control_transfer(
                handle,
                LIBUSB_REQUEST_TYPE_VENDOR,
                AOA_SEND_STRING,
                0,
                idx,
                buf.as_mut_ptr(),
                buf.len() as u16,
                1000,
            )
        };
        if rc < 0 {
            return false;
        }
    }

    let start_rc = unsafe {
        libusb_control_transfer(
            handle,
            LIBUSB_REQUEST_TYPE_VENDOR,
            AOA_START,
            0,
            0,
            ptr::null_mut(),
            0,
            1000,
        )
    };
    start_rc >= 0
}

async fn run_aoa_session(
    aoa: AoaHandle,
    client_id: String,
    host_name: String,
    cancel: CancellationToken,
    inbound_tx: mpsc::UnboundedSender<ClientEvent>,
    mut outbound_rx: broadcast::Receiver<OutboundPacket>,
) {
    let aoa = Arc::new(aoa);
    let session_alive = Arc::new(AtomicBool::new(true));

    // Send initial Welcome frame
    let welcome = ServerMessage::Welcome {
        host_name,
        protocol_version: crate::protocol::PROTOCOL_VERSION,
        session_id: uuid::Uuid::new_v4().to_string(),
        service_active: true,
    };
    if let Ok(json) = serde_json::to_string(&welcome) {
        let framed = encode_aoa_frame(AOA_CHANNEL_JSON, json.as_bytes());
        let aoa_w = aoa.clone();
        let _ = tokio::task::spawn_blocking(move || write_bulk_all(&aoa_w, &framed)).await;
    }

    // Reader thread (blocking libusb bulk IN)
    let aoa_r = aoa.clone();
    let alive_r = session_alive.clone();
    let cancel_r = cancel.clone();
    let cid_r = client_id.clone();
    let reader_handle = std::thread::spawn(move || {
        let mut stream_buf = Vec::<u8>::with_capacity(64 * 1024);
        let mut chunk = vec![0u8; 16 * 1024];

        while alive_r.load(Ordering::Relaxed) && !cancel_r.is_cancelled() {
            let mut transferred: c_int = 0;
            let rc = unsafe {
                libusb_bulk_transfer(
                    aoa_r.handle,
                    aoa_r.ep_in,
                    chunk.as_mut_ptr(),
                    chunk.len() as c_int,
                    &mut transferred,
                    250,
                )
            };
            if rc == LIBUSB_ERROR_TIMEOUT {
                continue;
            }
            if rc != 0 {
                warn!("USB AOA bulk read ended: {}", err_str(rc));
                break;
            }
            if transferred > 0 {
                stream_buf.extend_from_slice(&chunk[..transferred as usize]);
                while stream_buf.len() >= 5 {
                    let channel = stream_buf[0];
                    let len = u32::from_be_bytes([
                        stream_buf[1],
                        stream_buf[2],
                        stream_buf[3],
                        stream_buf[4],
                    ]) as usize;
                    if len > 16 * 1024 * 1024 {
                        alive_r.store(false, Ordering::Relaxed);
                        break;
                    }
                    if stream_buf.len() < 5 + len {
                        break;
                    }
                    let payload = stream_buf[5..5 + len].to_vec();
                    stream_buf.drain(..5 + len);

                    if channel == AOA_CHANNEL_JSON
                        && let Ok(text) = String::from_utf8(payload)
                        && let Ok(msg) = serde_json::from_str::<ClientMessage>(&text)
                    {
                        let _ = inbound_tx.send(ClientEvent {
                            client_id: cid_r.clone(),
                            transport: "USB AOA".to_string(),
                            message: Some(msg),
                            disconnected: false,
                        });
                    } else if channel == AOA_CHANNEL_PING {
                        debug!("Received AOA ping");
                    }
                }
            }
        }
        alive_r.store(false, Ordering::Relaxed);
    });

    // Writer loop
    while session_alive.load(Ordering::Relaxed) && !cancel.is_cancelled() {
        tokio::select! {
            _ = cancel.cancelled() => break,
            pkt = outbound_rx.recv() => {
                match pkt {
                    Ok(OutboundPacket::Json(text)) => {
                        let framed = encode_aoa_frame(AOA_CHANNEL_JSON, text.as_bytes());
                        let aoa_w = aoa.clone();
                        let ok = tokio::task::spawn_blocking(move || write_bulk_all(&aoa_w, &framed)).await.unwrap_or(false);
                        if !ok {
                            break;
                        }
                    }
                    Ok(OutboundPacket::Binary(bytes)) => {
                        let framed = encode_aoa_frame(AOA_CHANNEL_SCREEN, &bytes);
                        let aoa_w = aoa.clone();
                        let ok = tokio::task::spawn_blocking(move || write_bulk_all(&aoa_w, &framed)).await.unwrap_or(false);
                        if !ok {
                            break;
                        }
                    }
                    Err(broadcast::error::RecvError::Lagged(_)) => continue,
                    Err(broadcast::error::RecvError::Closed) => break,
                }
            }
        }
    }

    session_alive.store(false, Ordering::Relaxed);
    let _ = tokio::task::spawn_blocking(move || {
        let _ = reader_handle.join();
    })
    .await;
}

fn write_bulk_all(aoa: &AoaHandle, data: &[u8]) -> bool {
    let Ok(_guard) = aoa.write_guard.lock() else {
        return false;
    };
    let mut offset = 0usize;
    while offset < data.len() {
        let end = (offset + 16384).min(data.len());
        let slice = &data[offset..end];
        let mut transferred: c_int = 0;
        let rc = unsafe {
            libusb_bulk_transfer(
                aoa.handle,
                aoa.ep_out,
                slice.as_ptr() as *mut c_uchar,
                slice.len() as c_int,
                &mut transferred,
                1000,
            )
        };
        if rc != 0 || transferred <= 0 {
            return false;
        }
        offset += transferred as usize;
    }
    true
}

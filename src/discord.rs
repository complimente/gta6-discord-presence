use crate::{config::Config, game, log, QUIT};
use std::{sync::atomic::{AtomicU64, Ordering}, thread, time::{Duration, Instant}};
use windows_sys::Win32::{
    Foundation::{CloseHandle, GetLastError, HANDLE, ERROR_NO_DATA, INVALID_HANDLE_VALUE},
    Storage::FileSystem::{CreateFileW, ReadFile, WriteFile, FILE_ATTRIBUTE_NORMAL, OPEN_EXISTING},
    System::Pipes::SetNamedPipeHandleState,
};

const GENERIC_READ: u32 = 0x8000_0000;
const GENERIC_WRITE: u32 = 0x4000_0000;
const PIPE_READMODE_BYTE: u32 = 0x0000_0000;
const PIPE_NOWAIT: u32 = 0x0000_0001;
const MAX_FRAME: usize = 1024 * 1024;
static NONCE: AtomicU64 = AtomicU64::new(1);

struct Pipe(HANDLE);
impl Drop for Pipe { fn drop(&mut self) { unsafe { CloseHandle(self.0); } } }

pub fn run(cfg: Config, start_epoch: u64, image: usize) {
    if !cfg.enabled { log("config: enabled = false; Discord presence is off"); return; }
    if cfg.client_id.is_empty() {
        log("config: client_id is empty; Discord RPC requires an Application ID, so no presence is sent");
        return;
    }
    if !cfg.client_id.bytes().all(|b| b.is_ascii_digit()) {
        log("config: client_id must contain only the Discord Application ID digits; RPC is off");
        return;
    }

    let interval = Duration::from_secs(cfg.update_interval_seconds.max(10));
    let mut reported_offline = false;
    while !QUIT.load(Ordering::SeqCst) {
        let Some(pipe) = connect(&cfg.client_id) else {
            if !reported_offline { log("Discord IPC is unavailable; retrying quietly"); reported_offline = true; }
            sleep_interruptible(interval);
            continue;
        };
        if reported_offline { log("Discord IPC connected"); }
        reported_offline = false;
        log("Discord IPC connected");

        let mut lost = false;
        while !QUIT.load(Ordering::SeqCst) {
            let in_vehicle = game::in_vehicle(image);
            let payload = activity_payload(&cfg, start_epoch, in_vehicle);
            if !send_activity(&pipe, &payload) {
                lost = true;
                break;
            }
            if !sleep_interruptible(interval) { break; }
        }
        if lost {
            if !reported_offline { log("Discord IPC disconnected; retrying quietly"); reported_offline = true; }
            // Do not send a fresh activity immediately after reconnecting.
            if !sleep_interruptible(interval) { break; }
        }
    }
}

fn connect(client_id: &str) -> Option<Pipe> {
    for i in 0..10 {
        if QUIT.load(Ordering::SeqCst) { return None; }
        let path: Vec<u16> = format!(r"\\.\pipe\discord-ipc-{i}").encode_utf16().chain(Some(0)).collect();
        let h = unsafe { CreateFileW(path.as_ptr(), GENERIC_READ | GENERIC_WRITE, 0, std::ptr::null(), OPEN_EXISTING, FILE_ATTRIBUTE_NORMAL, std::ptr::null_mut()) };
        if h == INVALID_HANDLE_VALUE { continue; }
        let pipe = Pipe(h);
        let mut mode = PIPE_READMODE_BYTE | PIPE_NOWAIT;
        if unsafe { SetNamedPipeHandleState(pipe.0, &mut mode, std::ptr::null(), std::ptr::null()) } == 0 { continue; }
        let hello = format!(r#"{{"v":1,"client_id":"{}"}}"#, json_escape(client_id));
        if !write_frame(&pipe, 0, hello.as_bytes()) { continue; }
        let Some((op, response)) = read_frame(&pipe, Duration::from_secs(3)) else { continue; };
        if op == 1 && String::from_utf8_lossy(&response).contains("READY") { return Some(pipe); }
    }
    None
}

fn send_activity(pipe: &Pipe, payload: &str) -> bool {
    if !write_frame(pipe, 1, payload.as_bytes()) { return false; }
    // Discord acknowledges SET_ACTIVITY. Reading the response also keeps the named-pipe buffer drained.
    read_frame(pipe, Duration::from_secs(3)).is_some()
}

fn write_frame(pipe: &Pipe, opcode: u32, payload: &[u8]) -> bool {
    if payload.len() > MAX_FRAME { return false; }
    write_all(pipe.0, &encode_frame(opcode, payload))
}

fn encode_frame(opcode: u32, payload: &[u8]) -> Vec<u8> {
    let mut frame = Vec::with_capacity(8 + payload.len());
    frame.extend_from_slice(&opcode.to_le_bytes());
    frame.extend_from_slice(&(payload.len() as u32).to_le_bytes());
    frame.extend_from_slice(payload);
    frame
}

fn decode_header(header: [u8; 8]) -> (u32, usize) {
    let opcode = u32::from_le_bytes(header[..4].try_into().unwrap());
    let len = u32::from_le_bytes(header[4..].try_into().unwrap()) as usize;
    (opcode, len)
}

fn write_all(handle: HANDLE, mut bytes: &[u8]) -> bool {
    while !bytes.is_empty() {
        let mut written = 0u32;
        let ok = unsafe { WriteFile(handle, bytes.as_ptr(), bytes.len().min(u32::MAX as usize) as u32, &mut written, std::ptr::null_mut()) };
        if ok == 0 || written == 0 { return false; }
        bytes = &bytes[written as usize..];
    }
    true
}

fn read_frame(pipe: &Pipe, timeout: Duration) -> Option<(u32, Vec<u8>)> {
    let deadline = Instant::now() + timeout;
    let mut header = [0u8; 8];
    if !read_exact(pipe.0, &mut header, deadline) { return None; }
    let (opcode, len) = decode_header(header);
    if len > MAX_FRAME { return None; }
    let mut payload = vec![0u8; len];
    if len > 0 && !read_exact(pipe.0, &mut payload, deadline) { return None; }
    Some((opcode, payload))
}

fn read_exact(handle: HANDLE, out: &mut [u8], deadline: Instant) -> bool {
    let mut pos = 0;
    while pos < out.len() {
        if Instant::now() >= deadline { return false; }
        let mut got = 0u32;
        let ok = unsafe { ReadFile(handle, out[pos..].as_mut_ptr(), (out.len() - pos).min(u32::MAX as usize) as u32, &mut got, std::ptr::null_mut()) };
        if ok != 0 {
            if got == 0 { return false; }
            pos += got as usize;
        } else {
            let err = unsafe { GetLastError() };
            if err != ERROR_NO_DATA { return false; }
            thread::sleep(Duration::from_millis(10));
        }
    }
    true
}

fn activity_payload(cfg: &Config, start_epoch: u64, in_vehicle: Option<bool>) -> String {
    // `show_zone` is deliberately honored only as a reservation: no verified zone source exists in v0.1.0.
    let _zone_requested_but_unavailable = cfg.show_zone;
    let mut activity = format!("\"details\":\"{}\"", json_escape(&cfg.details));
    if cfg.show_vehicle {
        if let Some(in_car) = in_vehicle {
            let label = if in_car { &cfg.in_vehicle_text } else { &cfg.on_foot_text };
            activity.push_str(&format!(",\"state\":\"{}\"", json_escape(label)));
        }
    }
    if cfg.show_playtime {
        activity.push_str(&format!(",\"timestamps\":{{\"start\":{start_epoch}}}"));
    }
    let mut assets = Vec::new();
    if !cfg.large_image_key.is_empty() {
        assets.push(format!("\"large_image\":\"{}\",\"large_text\":\"Grand Theft Auto VI\"", json_escape(&cfg.large_image_key)));
    }
    if cfg.show_vehicle && in_vehicle == Some(true) && !cfg.vehicle_image_key.is_empty() {
        assets.push(format!("\"small_image\":\"{}\",\"small_text\":\"In a vehicle\"", json_escape(&cfg.vehicle_image_key)));
    }
    if !assets.is_empty() { activity.push_str(&format!(",\"assets\":{{{}}}", assets.join(","))); }
    let nonce = NONCE.fetch_add(1, Ordering::Relaxed);
    format!(r#"{{"cmd":"SET_ACTIVITY","args":{{"pid":{},"activity":{{{}}}}},"nonce":"{}"}}"#, std::process::id(), activity, nonce)
}

fn json_escape(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for c in input.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if c.is_control() => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out
}

fn sleep_interruptible(duration: Duration) -> bool {
    let end = Instant::now() + duration;
    while Instant::now() < end {
        if QUIT.load(Ordering::SeqCst) { return false; }
        thread::sleep(Duration::from_millis(100));
    }
    !QUIT.load(Ordering::SeqCst)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn frame_header_is_opcode_then_byte_length() {
        let payload = "Привет".as_bytes();
        let frame = encode_frame(1, payload);
        assert_eq!(&frame[..4], &[1, 0, 0, 0]);
        assert_eq!(&frame[4..8], &(payload.len() as u32).to_le_bytes());
        assert_eq!(decode_header(frame[..8].try_into().unwrap()), (1, payload.len()));
        assert_eq!(&frame[8..], payload);
    }
    #[test]
    fn json_escapes_quotes_and_controls() { assert_eq!(json_escape("a\"\\\n"), "a\\\"\\\\\\n"); }
    #[test]
    fn generated_activity_has_no_coordinates_or_music_metadata() {
        let mut c = Config::default();
        c.large_image_key.clear(); c.vehicle_image_key.clear();
        let s = activity_payload(&c, 1234, Some(true));
        assert!(s.contains("GTA VI · Story Mode"));
        assert!(s.contains("В транспорте"));
        assert!(!s.contains("coordinates"));
        assert!(!s.contains("Spotify"));
        assert!(s.contains("\"start\":1234"));
    }
}

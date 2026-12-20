#![allow(clippy::missing_safety_doc)]

mod config;
#[cfg(windows)] mod build;
#[cfg(windows)] mod discord;
#[cfg(windows)] mod game;

#[cfg(windows)] use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
#[cfg(windows)] static QUIT: AtomicBool = AtomicBool::new(false);
#[cfg(windows)] static OUR_MODULE: AtomicUsize = AtomicUsize::new(0);

#[cfg(windows)]
struct InstanceGuard(windows_sys::Win32::Foundation::HANDLE);
#[cfg(windows)]
impl Drop for InstanceGuard { fn drop(&mut self) { unsafe { windows_sys::Win32::Foundation::CloseHandle(self.0); } } }

#[cfg(windows)]
fn our_dir() -> std::path::PathBuf {
    use windows_sys::Win32::System::LibraryLoader::GetModuleFileNameW;
    let module = OUR_MODULE.load(Ordering::SeqCst) as windows_sys::Win32::Foundation::HMODULE;
    let mut buf = [0u16; 2048];
    let n = unsafe { GetModuleFileNameW(module, buf.as_mut_ptr(), buf.len() as u32) } as usize;
    let path = std::path::PathBuf::from(String::from_utf16_lossy(&buf[..n.min(buf.len())]));
    path.parent().map(std::path::Path::to_path_buf).unwrap_or_else(|| ".".into())
}

#[cfg(windows)]
fn log(message: &str) {
    use std::{io::Write, time::{SystemTime, UNIX_EPOCH}};
    let path = our_dir().join("gta6_discord_presence.log");
    if let Ok(mut file) = std::fs::OpenOptions::new().create(true).append(true).open(path) {
        let now = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
        let _ = writeln!(file, "{now} {message}");
    }
}

#[cfg(windows)]
unsafe extern "system" fn worker_thread(_: *mut std::ffi::c_void) -> u32 {
    worker();
    0
}

#[cfg(windows)]
fn worker() {
    use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
    use windows_sys::Win32::{
        Foundation::{CloseHandle, GetLastError, ERROR_ALREADY_EXISTS},
        System::Threading::CreateMutexW,
    };

    let mutex_name: Vec<u16> = format!("Local\\gta6_discord_presence_{}", std::process::id())
        .encode_utf16().chain(Some(0)).collect();
    let mutex = unsafe { CreateMutexW(std::ptr::null(), 0, mutex_name.as_ptr()) };
    if mutex.is_null() || unsafe { GetLastError() } == ERROR_ALREADY_EXISTS {
        log("another Discord Presence instance is active; this copy stays idle");
        if !mutex.is_null() { unsafe { CloseHandle(mutex); } }
        return;
    }
    let _instance = InstanceGuard(mutex);

    let config_path = our_dir().join("discord_presence.toml");
    let cfg = config::Config::load(&config_path);
    log(&format!("loaded config from {}", config_path.display()));
    if !cfg.enabled { log("enabled = false; exiting"); return; }
    if cfg.client_id.is_empty() {
        log("client_id is blank; Discord RPC cannot publish without an Application ID");
        return;
    }

    let mut unsupported_since: Option<Instant> = None;
    let mut waiting_logged = false;
    let mut image = 0usize;
    while !QUIT.load(Ordering::SeqCst) {
        match unsafe { build::scan_modules() } {
            build::Scan::Game(found) => {
                log(&format!("recognized game image {} at {:#x}, build 1.0.2.1 code signatures {}/{}",
                    found.name, found.base, found.hits, found.sites));
                image = found.base;
                break;
            }
            build::Scan::Unsupported { name, hits, sites } => {
                let start = *unsupported_since.get_or_insert_with(Instant::now);
                if start.elapsed() >= Duration::from_secs(60) {
                    log(&format!("unsupported game image {name}: signatures {hits}/{sites}; no game data was read and no patches were applied"));
                    return;
                }
            }
            build::Scan::None => unsupported_since = None,
        }
        if !waiting_logged {
            log("waiting for the supported game image; only read-only module/signature checks are active");
            waiting_logged = true;
        }
        thread_sleep(Duration::from_secs(1));
    }
    if image == 0 || QUIT.load(Ordering::SeqCst) { return; }
    let start_epoch = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    discord::run(cfg, start_epoch, image);
}

#[cfg(windows)]
fn thread_sleep(duration: std::time::Duration) {
    let end = std::time::Instant::now() + duration;
    while std::time::Instant::now() < end && !QUIT.load(Ordering::SeqCst) {
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
}

#[cfg(windows)]
#[no_mangle]
pub unsafe extern "system" fn DllMain(
    module: windows_sys::Win32::Foundation::HINSTANCE,
    reason: u32,
    _: *mut std::ffi::c_void,
) -> windows_sys::Win32::Foundation::BOOL {
    use windows_sys::Win32::System::{
        LibraryLoader::DisableThreadLibraryCalls,
        SystemServices::{DLL_PROCESS_ATTACH, DLL_PROCESS_DETACH},
        Threading::CreateThread,
    };
    match reason {
        DLL_PROCESS_ATTACH => {
            OUR_MODULE.store(module as usize, Ordering::SeqCst);
            DisableThreadLibraryCalls(module);
            let thread = CreateThread(std::ptr::null(), 0, Some(worker_thread), std::ptr::null_mut(), 0, std::ptr::null_mut());
            if !thread.is_null() { windows_sys::Win32::Foundation::CloseHandle(thread); }
        }
        DLL_PROCESS_DETACH => QUIT.store(true, Ordering::SeqCst),
        _ => {}
    }
    1
}

#[cfg(test)]
mod tests {
    #[test]
    fn package_version_is_v010() { assert_eq!(env!("CARGO_PKG_VERSION"), "0.1.0"); }
}

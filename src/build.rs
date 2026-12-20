//! Read-only build identification adapted from the supplied vi_radio signature check.
use windows_sys::Win32::{
    Foundation::{HANDLE, HMODULE},
    System::{
        Memory::{VirtualQuery, MEMORY_BASIC_INFORMATION, MEM_COMMIT, PAGE_GUARD, PAGE_NOACCESS},
        ProcessStatus::{EnumProcessModules, GetModuleFileNameExW, GetModuleInformation, MODULEINFO},
        Threading::GetCurrentProcess,
    },
};

const IMAGE_MIN_SIZE: usize = 0x0100_0000;
const FN_STREAM_FOR: usize = 0x1775ab0;
const FN_STATION_STREAM: usize = 0x5103000;
const PROLOGUE_CREATE_STREAM: &[u8] = &[0x41, 0x56, 0x56, 0x57, 0x55, 0x53];
const PROLOGUE_TEXT_RESOLVE: &[u8] = &[0x41, 0x57, 0x41, 0x56, 0x41, 0x55];
const PROLOGUE_KEY: &[u8] = &[0x56, 0x48, 0x83, 0xec, 0x50];
const PROLOGUE_STREAM_KEY: &[u8] = &[0x56, 0x57, 0x48, 0x83, 0xec, 0x38];
const DANCE_SITES: [usize; 10] = [
    0x1775609, 0x1775912, 0x4330683, 0x20c4bdc, 0x20c4d0c,
    0x245db60, 0x433081e, 0x4331a6b, 0x4342ebf, 0x43e2d25,
];
const DIRECT_SITES: [usize; 2] = [0xfbbb52, 0x8dc1dd];

#[derive(Debug, Clone)]
pub struct GameImage { pub base: usize, pub name: String, pub hits: usize, pub sites: usize }

#[derive(Debug)]
pub enum Scan { Game(GameImage), Unsupported { name: String, hits: usize, sites: usize }, None }

pub unsafe fn readable(address: usize, len: usize) -> bool {
    if address < 0x10000 || len == 0 || address.checked_add(len).is_none() { return false; }
    let mut mbi: MEMORY_BASIC_INFORMATION = std::mem::zeroed();
    if VirtualQuery(address as *const _, &mut mbi, std::mem::size_of::<MEMORY_BASIC_INFORMATION>()) == 0 { return false; }
    mbi.State == MEM_COMMIT
        && (mbi.Protect & (PAGE_NOACCESS | PAGE_GUARD)) == 0
        && (mbi.BaseAddress as usize).checked_add(mbi.RegionSize).is_some_and(|end| end >= address + len)
}

fn rel32_call(site: usize, target: usize) -> [u8; 5] {
    let rel = (target as i64 - (site as i64 + 5)) as i32;
    let mut b = [0xe8; 5];
    b[1..].copy_from_slice(&rel.to_le_bytes());
    b
}

unsafe fn bytes_match(base: usize, size: usize, rva: usize, expected: &[u8]) -> bool {
    rva.checked_add(expected.len()).is_some_and(|end| end <= size)
        && readable(base + rva, expected.len())
        && std::slice::from_raw_parts((base + rva) as *const u8, expected.len()) == expected
}

unsafe fn signature(base: usize, size: usize) -> (usize, usize) {
    let mut sites: Vec<(usize, Vec<u8>)> = vec![
        (0x245e150, PROLOGUE_CREATE_STREAM.to_vec()),
        (0x37580d0, PROLOGUE_TEXT_RESOLVE.to_vec()),
        (0x4c0bbd0, PROLOGUE_KEY.to_vec()),
        (0x4c0bd00, PROLOGUE_KEY.to_vec()),
        (0x4c0bc70, PROLOGUE_STREAM_KEY.to_vec()),
        (0x4c0bda0, PROLOGUE_STREAM_KEY.to_vec()),
    ];
    for site in DANCE_SITES { sites.push((site, rel32_call(base + site, base + FN_STREAM_FOR).to_vec())); }
    for site in DIRECT_SITES { sites.push((site, rel32_call(base + site, base + FN_STATION_STREAM).to_vec())); }
    let total = sites.len();
    let hits = sites.iter().filter(|(rva, want)| bytes_match(base, size, *rva, want)).count();
    (hits, total)
}

fn is_supported(hits: usize, total: usize) -> bool { hits * 4 >= total * 3 }

unsafe fn module_name(process: HANDLE, module: HMODULE) -> String {
    let mut buf = [0u16; 512];
    let len = GetModuleFileNameExW(process, module, buf.as_mut_ptr(), buf.len() as u32) as usize;
    String::from_utf16_lossy(&buf[..len.min(buf.len())]).rsplit(['\\', '/']).next().unwrap_or("").to_string()
}

pub unsafe fn scan_modules() -> Scan {
    let process = GetCurrentProcess();
    let mut modules: [HMODULE; 1024] = [std::ptr::null_mut(); 1024];
    let mut needed = 0u32;
    if EnumProcessModules(process, modules.as_mut_ptr(), (std::mem::size_of_val(&modules)) as u32, &mut needed) == 0 { return Scan::None; }
    let count = (needed as usize / std::mem::size_of::<HMODULE>()).min(modules.len());
    let mut unsupported = None;
    for &module in &modules[..count] {
        if module.is_null() { continue; }
        let mut info: MODULEINFO = std::mem::zeroed();
        if GetModuleInformation(process, module, &mut info, std::mem::size_of::<MODULEINFO>() as u32) == 0 { continue; }
        let base = info.lpBaseOfDll as usize;
        let size = info.SizeOfImage as usize;
        if size < IMAGE_MIN_SIZE { continue; }
        let name = module_name(process, module);
        let (hits, sites) = signature(base, size);
        if is_supported(hits, sites) { return Scan::Game(GameImage { base, name, hits, sites }); }
        if name.to_ascii_lowercase().contains("-image-") {
            unsupported = Some(Scan::Unsupported { name, hits, sites });
        }
    }
    unsupported.unwrap_or(Scan::None)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn build_threshold_matches_reference_three_quarters() {
        assert!(is_supported(14, 18));
        assert!(!is_supported(13, 18));
    }
    #[test]
    fn rel32_call_is_a_call_instruction() {
        assert_eq!(rel32_call(0x1000, 0x2000)[0], 0xe8);
        assert_eq!(rel32_call(0x1000, 0x2000), [0xe8, 0xfb, 0x0f, 0, 0]);
    }
}

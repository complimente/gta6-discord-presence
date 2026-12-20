//! Read-only player vehicle presence from the supplied GTA VI radio-object layout.
use crate::build::readable;

const GLOBAL_RVA: usize = 0xab5cdf8;
const VTABLE_RVA: usize = 0x61da110;
const O_PLAYER_VEH: usize = 0xf90;

#[inline]
unsafe fn read_usize(address: usize) -> Option<usize> {
    if !readable(address, std::mem::size_of::<usize>()) { return None; }
    Some(std::ptr::read_unaligned(address as *const usize))
}

/// `Some(true)` means the game radio object holds a readable player-vehicle pointer;
/// `Some(false)` means it is null; `None` means the object is not ready or not trustworthy.
pub fn in_vehicle(image: usize) -> Option<bool> {
    unsafe {
        let radio = read_usize(image.checked_add(GLOBAL_RVA)?)?;
        if radio == 0 || !readable(radio, 0x1008) { return None; }
        if read_usize(radio)? != image.checked_add(VTABLE_RVA)? { return None; }
        let vehicle = read_usize(radio.checked_add(O_PLAYER_VEH)?)?;
        if vehicle == 0 { return Some(false); }
        readable(vehicle, std::mem::size_of::<usize>()).then_some(true)
    }
}

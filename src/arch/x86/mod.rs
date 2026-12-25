//! IA32 firmware owns its 32-bit descriptor tables and address space.
#[path = "../com1.rs"]
mod com1;
pub use com1::serial;

pub fn ticks() -> u64 {
    unsafe { core::arch::x86::_rdtsc() }
}

pub fn init() -> u64 {
    let start = ticks();
    uefi::boot::stall(core::time::Duration::from_millis(20));
    ticks().wrapping_sub(start) / 20
}

pub fn kernel(f: impl FnOnce()) {
    f()
}

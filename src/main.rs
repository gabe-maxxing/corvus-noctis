#![no_std]
#![no_main]

#[cfg(feature = "direct")]
include!("direct.rs");

mod calc;
#[cfg_attr(
    all(feature = "direct", any(target_arch = "x86", target_arch = "aarch64")),
    allow(dead_code)
)]
mod console;
mod frames;
mod ramfb;
#[cfg_attr(feature = "direct", allow(dead_code))]
mod shell;
#[cfg(all(target_os = "none", not(feature = "direct")))]
#[path = "arch/aarch64/tablet.rs"]
mod tablet;
#[cfg(all(target_os = "none", not(feature = "direct")))]
#[path = "arch/aarch64/uart.rs"]
mod uart;
#[cfg(all(target_os = "none", not(feature = "direct")))]
include!("arch/aarch64/virt.rs");

#[cfg(target_os = "uefi")]
mod arch;
#[cfg(target_os = "uefi")]
include!("firmware.rs");

use console::Console;
use core::cell::UnsafeCell;
use frames::Frames;
use shell::{banner, Shell};

/// Only the main loop accesses this state: plain global state is sound here.
struct Global<T>(UnsafeCell<T>);
unsafe impl<T> Sync for Global<T> {}

static SHELL: Global<Shell> = Global(UnsafeCell::new(Shell::new()));

static CONSOLE: Global<Option<Console>> = Global(UnsafeCell::new(None));

fn screen() -> Option<&'static mut Console> {
    unsafe { (*CONSOLE.0.get()).as_mut() }
}

/// Shell output (used by shell.rs): serial (for QEMU debugging and the browser console) and the
/// bitmap terminal receive the same bytes.
pub(crate) fn print(text: &str) {
    #[cfg(all(target_os = "none", not(feature = "direct")))]
    uart::print(text);
    #[cfg(feature = "direct")]
    uart::protocol(text);
    #[cfg(target_os = "uefi")]
    arch::serial(text);
    if let Some(console) = screen() {
        for byte in text.bytes() {
            console.write_byte(byte);
        }
    }
}

#![no_std]
#![no_main]

mod calc;
mod console;
mod frames;
mod ramfb;
mod shell;
#[cfg(target_os = "none")]
#[path = "arch/aarch64/tablet.rs"]
mod tablet;
#[cfg(target_os = "none")]
#[path = "arch/aarch64/uart.rs"]
mod uart;
#[cfg(target_os = "none")]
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
    #[cfg(target_os = "none")]
    uart::print(text);
    #[cfg(target_os = "uefi")]
    arch::serial(text);
    if let Some(console) = screen() {
        for byte in text.bytes() {
            console.write_byte(byte);
        }
    }
}

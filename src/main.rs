#![no_std]
#![no_main]

#[cfg(target_os = "none")]
mod calc;
#[cfg(target_os = "none")]
mod console;
#[cfg(target_os = "none")]
mod frames;
#[cfg(target_os = "none")]
mod ramfb;
#[cfg(target_os = "none")]
mod shell;
#[cfg(target_os = "none")]
mod tablet;
#[cfg(target_os = "none")]
mod uart;
#[cfg(target_os = "none")]
include!("arch/aarch64/virt.rs");

#[cfg(target_os = "uefi")]
mod arch;
#[cfg(target_os = "uefi")]
include!("firmware.rs");

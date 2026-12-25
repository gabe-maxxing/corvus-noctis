use core::arch::asm;
use uefi::{boot, proto::console::serial::Serial};

pub fn ticks() -> u64 {
    let count;
    unsafe { asm!("isb","mrs {}, cntvct_el0",out(reg) count) };
    count
}

pub fn init() -> u64 {
    let frequency: u64;
    unsafe { asm!("mrs {}, cntfrq_el0",out(reg) frequency) };
    frequency / 1000
}

pub fn kernel(f: impl FnOnce()) {
    f()
}

// Use the firmware UART binding instead of assuming virt's PL011 address.
pub fn serial(text: &str) {
    if let Ok(handle) = boot::get_handle_for_protocol::<Serial>() {
        let params = boot::OpenProtocolParams {
            handle,
            agent: boot::image_handle(),
            controller: None,
        };
        // Borrow only for this synchronous write, without disconnecting ConIn.
        if let Ok(mut port) = unsafe {
            boot::open_protocol::<Serial>(params, boot::OpenProtocolAttributes::GetProtocol)
        } {
            let _ = port.write(text.as_bytes());
        }
    }
}

// Single-core shell for direct boot protocols, with optional simple-framebuffer.
#[cfg(target_arch = "riscv64")]
#[path = "arch/riscv64/direct.rs"]
mod platform;
#[cfg(target_arch = "arm")]
#[path = "arch/arm/direct.rs"]
mod platform;
#[cfg(target_arch = "aarch64")]
#[path = "arch/aarch64/direct.rs"]
mod platform;
#[cfg(target_arch = "x86")]
#[path = "arch/x86/bios.rs"]
mod platform;

mod uart {
    pub fn protocol(text: &str) {
        for byte in text.bytes() {
            if !cfg!(target_arch = "riscv64") && byte == b'\n' {
                super::platform::send(b'\r');
            }
            super::platform::send(byte);
        }
    }

    // Preserve a pending byte across interpreter cancellation polls.
    static mut PENDING: Option<u8> = None;
    #[cfg(target_os = "none")]
    pub fn interrupt_requested() -> bool {
        unsafe {
            if let None = PENDING {
                PENDING = super::platform::receive();
            }
            if PENDING == Some(3) {
                PENDING = None;
                return true;
            }
        }
        false
    }
    pub fn next() -> Option<u8> {
        unsafe { core::ptr::replace(&raw mut PENDING, None) }.or_else(super::platform::receive)
    }
}

// The loader owns the DTB and must supply a valid immutable blob outside the
// kernel and stack. No disks are discovered or accessed by this entry point.
#[no_mangle]
unsafe extern "C" fn direct_main(dtb: *const u8) -> ! {
    let tree = if dtb.is_null() {
        None
    } else {
        fdt::Fdt::from_ptr(dtb).ok()
    };
    let frequency = platform::init(tree.as_ref());
    let start = platform::ticks();
    let mut logo = None;
    let mut next = 0;
    if tree
        .as_ref()
        .and_then(|tree| ramfb::backend::init(tree))
        .is_some()
    {
        let mut console = Console::new();
        logo = Frames::load().filter(|f| f.width <= 112 && f.height <= 84);
        console.draw_chrome(logo.as_ref());
        *CONSOLE.0.get() = Some(console);
    }
    banner();
    print("CORVUS READY\ncorvus> ");
    let shell = &mut *SHELL.0.get();
    loop {
        let ms = platform::ticks().wrapping_sub(start) / (frequency / 1000).max(1);
        shell.tick(ms);
        if let Some(byte) = uart::next() {
            shell.feed(byte);
        }
        if let Some(console) = screen() {
            console.update_chrome(ms, false);
            if let Some(f) = &logo {
                if ms >= next {
                    let delay = (f.delay_ms as u64).max(1);
                    console.frame(f, (ms / delay) as usize % f.count);
                    next = ms + delay;
                }
            }
        }
        core::hint::spin_loop();
    }
}

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    uart::protocol("CORVUS PANIC\n");
    loop {
        core::hint::spin_loop()
    }
}

// Decode cells before casting so ARMv7 cannot truncate a 64-bit MMIO address.
fn physical_reg(node: fdt::node::FdtNode) -> Option<(usize, usize)> {
    fn number(bytes: &[u8]) -> Option<usize> {
        match bytes.len() {
            4 => Some(u32::from_be_bytes(bytes.try_into().ok()?) as usize),
            8 => usize::try_from(u64::from_be_bytes(bytes.try_into().ok()?)).ok(),
            _ => None,
        }
    }
    let raw = node.raw_reg()?.next()?;
    let (base, len) = (number(raw.address)?, number(raw.size)?);
    base.checked_add(len)?;
    if base == 0 || base % 4 != 0 || len > isize::MAX as usize {
        return None;
    }
    Some((base, len))
}

// Iterate siblings explicitly. fdt 0.1.5 path lookup missed root children
// in a QEMU device tree modified with fdtput.
fn root_child<'a, 'b: 'a>(
    tree: &'a fdt::Fdt<'b>,
    name: &str,
) -> Option<fdt::node::FdtNode<'a, 'b>> {
    tree.find_node("/")?
        .children()
        .find(|node| node.name == name)
}

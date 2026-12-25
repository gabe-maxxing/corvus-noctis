//! Use only a firmware-initialized PL011 in the root physical address space.
//! A bus-relative reg requires ranges translation and is deliberately skipped.
static mut UART: *mut u32 = core::ptr::null_mut();

pub fn bind(tree: Option<&fdt::Fdt>) -> Option<()> {
    let tree = tree?;
    let path = tree
        .find_node("/chosen")?
        .property("stdout-path")?
        .as_str()?
        .split(':')
        .next()?;
    if path.strip_prefix('/')?.contains('/') {
        return None;
    }
    let node = tree.find_node(path)?;
    if !node.compatible()?.all().any(|name| name == "arm,pl011") {
        return None;
    }
    if !matches!(
        node.property("status").and_then(|p| p.as_str()),
        None | Some("okay" | "ok")
    ) {
        return None;
    }
    let area = node.reg()?.next()?;
    if area.size? < 28 || area.starting_address.is_null() || area.starting_address as usize % 4 != 0
    {
        return None;
    }
    unsafe {
        UART = area.starting_address as *mut u32;
    }
    Some(())
}
pub fn send(byte: u8) {
    unsafe {
        if UART.is_null() {
            return;
        }
        for _ in 0..100_000 {
            if UART.add(6).read_volatile() & (1 << 5) == 0 {
                UART.write_volatile(byte.into());
                return;
            }
        }
    }
}
pub fn receive() -> Option<u8> {
    unsafe {
        if UART.is_null() || UART.add(6).read_volatile() & (1 << 4) != 0 {
            None
        } else {
            Some(UART.read_volatile() as u8)
        }
    }
}

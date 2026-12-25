//! Optional diagnostics. Use only configuration reads and firmware-owned protocols.
use crate::arch::serial;
use uefi::{
    boot, mem::memory_map::MemoryMap, proto::pci::root_bridge::PciRootBridgeIo,
    table::cfg::ConfigTableEntry as Table,
};

fn number(n: u32) {
    serial(crate::calc::format(n as i64, &mut [0; 20]));
}

fn checksum(bytes: &[u8]) -> bool {
    bytes.iter().fold(0u8, |s, b| s.wrapping_add(*b)) == 0
}

// Follow only ACPI 2+ pointers inside firmware ACPI memory. Bound every
// variable-size table before dereferencing and reject invalid checksums.
fn table(map: &impl MemoryMap, address: u64, len: usize) -> Option<&[u8]> {
    use boot::MemoryType as M;
    let end = address.checked_add(len as u64)?;
    if address == 0
        || len > 1024 * 1024
        || !map.entries().any(|d| {
            matches!(d.ty, M::ACPI_RECLAIM | M::ACPI_NON_VOLATILE)
                && d.phys_start <= address
                && end
                    <= d.phys_start
                        .saturating_add(d.page_count.saturating_mul(4096))
        })
    {
        return None;
    }
    Some(unsafe { core::slice::from_raw_parts(address as *const u8, len) })
}

fn sdt(map: &impl MemoryMap, addr: u64) -> Option<&[u8]> {
    let header = table(map, addr, 36)?;
    let len = u32::from_le_bytes(header[4..8].try_into().ok()?) as usize;
    if len < 36 {
        return None;
    }
    let bytes = table(map, addr, len)?;
    checksum(bytes).then_some(bytes)
}

fn acpi(map: &impl MemoryMap) -> Option<()> {
    let addr = uefi::system::with_config_table(|tables| {
        tables
            .iter()
            .find(|t| t.guid == Table::ACPI2_GUID)
            .map(|t| t.address as u64)
    })?;
    let root = table(map, addr, 36)?;
    if &root[..8] != b"RSD PTR " || root[15] < 2 || !checksum(&root[..20]) || !checksum(root) {
        return None;
    }
    let xsdt = sdt(map, u64::from_le_bytes(root[24..32].try_into().ok()?))?;
    if &xsdt[..4] != b"XSDT" {
        return None;
    }
    serial("ACPI XSDT");
    for entry in xsdt[36..].chunks_exact(8).take(256) {
        if let Some(t) = sdt(map, u64::from_le_bytes(entry.try_into().ok()?)) {
            if t[..4].iter().all(u8::is_ascii_graphic) {
                serial(" ");
                serial(core::str::from_utf8(&t[..4]).ok()?);
            }
        }
    }
    serial("\n");
    Some(())
}

fn params(handle: uefi::Handle) -> boot::OpenProtocolParams {
    boot::OpenProtocolParams {
        handle,
        agent: boot::image_handle(),
        controller: None,
    }
}

pub fn scan(map: &impl MemoryMap) {
    if acpi(map).is_none() {
        serial("ACPI unavailable\n")
    }
    let Ok(handles) = boot::find_handles::<PciRootBridgeIo>() else {
        return;
    };
    for h in handles {
        // Synchronous configuration reads only. Never disconnect drivers.
        let Ok(mut root) = (unsafe {
            boot::open_protocol::<PciRootBridgeIo>(
                params(h),
                boot::OpenProtocolAttributes::GetProtocol,
            )
        }) else {
            continue;
        };
        if let Ok(tree) = root.enumerate() {
            for addr in tree.iter() {
                let Ok(class) = root.pci().read_one::<u32>(addr.with_register(8)) else {
                    continue;
                };
                serial("PCI ");
                number(tree.segment_nr());
                serial(":");
                number(addr.bus.into());
                serial(":");
                number(addr.dev.into());
                serial(".");
                number(addr.fun.into());
                match class >> 8 {
                    0x010802 => serial(" NVMe"),
                    0x010601 => serial(" AHCI"),
                    0x0c0330 => serial(" xHCI"),
                    _ => {}
                }
                serial("\n");
            }
        }
    }
}

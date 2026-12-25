// OVMF configures COM1. Skip absent ports and never wait indefinitely.
pub fn serial(text: &str) {
    for byte in text.bytes() {
        for _ in 0..10000 {
            let status: u8;
            unsafe { core::arch::asm!("in al, dx", in("dx") 0x3fdu16, out("al") status) };
            if status == 0xff {
                return;
            }
            if status & 32 != 0 {
                unsafe { core::arch::asm!("out dx, al", in("dx") 0x3f8u16, in("al") byte) };
                break;
            }
        }
    }
}

use core::arch::asm;
use core::ptr::addr_of_mut;

#[repr(C, align(4096))]
struct Root([u64; 512]);
static mut ROOT: Root = Root([0; 512]);
static mut GDT: [u64; 8192] = [0; 8192];
static mut IDT: [u128; 256] = [0; 256];

#[repr(C, packed)]
#[derive(Default)]
struct Register {
    limit: u16,
    base: u64,
}

#[unsafe(naked)]
extern "C" fn breakpoint() {
    core::arch::naked_asm!("mov eax, 42", "iretq");
}
#[unsafe(naked)]
extern "C" fn fault() {
    core::arch::naked_asm!("cli","cld","and rsp, -16","sub rsp, 32","call {}", "ud2",sym exception);
}
extern "C" fn exception() -> ! {
    crate::fatal()
}

fn gate(handler: extern "C" fn(), cs: u16) -> u128 {
    let p = handler as usize as u128;
    (p & 65535) | ((cs as u128) << 16) | (0x8e00u128 << 32) | ((p >> 16) << 48)
}

// Run a bounded kernel section without calling firmware. Keep the firmware's
// identity mappings and selectors, including TSS, IST and external IRQ gates.
// Restore all original tables before returning to boot services.
pub fn kernel(f: impl FnOnce()) {
    let (mut gd, mut id) = (Register::default(), Register::default());
    unsafe {
        let (flags, cr3, cs): (u64, u64, u16);
        asm!("pushfq","pop {}","cli","mov {}, cr3","mov {:x}, cs","sgdt [{}]","sidt [{}]",
             out(reg) flags,out(reg) cr3,out(reg) cs,in(reg) &mut gd,in(reg) &mut id);
        let root = addr_of_mut!(ROOT) as u64;
        let gdt = addr_of_mut!(GDT) as u64;
        let idt = addr_of_mut!(IDT) as u64;
        if id.limit > 4095 || id.limit < 511 || gd.base == 0 || id.base == 0 {
            crate::fatal()
        }
        core::ptr::copy_nonoverlapping(
            (cr3 & 0x000f_ffff_ffff_f000) as *const u8,
            root as *mut u8,
            4096,
        );
        core::ptr::copy_nonoverlapping(gd.base as *const u8, gdt as *mut u8, gd.limit as usize + 1);
        core::ptr::copy_nonoverlapping(id.base as *const u8, idt as *mut u8, id.limit as usize + 1);
        for n in [0, 3, 6, 13, 14] {
            IDT[n] = gate(if n == 3 { breakpoint } else { fault }, cs);
        }
        let new_gd = Register {
            limit: gd.limit,
            base: gdt,
        };
        let new_id = Register {
            limit: id.limit,
            base: idt,
        };
        asm!("mov cr3, {}","lgdt [{}]","lidt [{}]",in(reg) root,in(reg) &new_gd,in(reg) &new_id);
        f();
        asm!("lidt [{}]","lgdt [{}]","mov cr3, {}","push {}","popfq",in(reg) &id,in(reg) &gd,in(reg) cr3,in(reg) flags);
    }
}

pub fn ticks() -> u64 {
    unsafe { core::arch::x86_64::_rdtsc() }
}

pub fn init() -> u64 {
    kernel(|| {
        let result: u32;
        unsafe { asm!("int3", inout("eax") 0u32=>result) }
        assert_eq!(result, 42);
        #[cfg(feature = "fault-test")]
        unsafe {
            asm!("ud2");
        }
    });
    let start = ticks();
    uefi::boot::stall(core::time::Duration::from_millis(20));
    (ticks() - start) / 20
}

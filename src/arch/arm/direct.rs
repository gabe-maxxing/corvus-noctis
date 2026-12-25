//! ARMv7-A raw kernel entry. The bootloader passes a DTB in r2.
use core::arch::{asm, global_asm};
#[path = "../pl011.rs"]
mod pl011;
pub use pl011::{receive, send};

global_asm!(
    r#"
.section .text.boot,"ax"
.arm
.global _start
_start:
    cpsid if
    ldr sp, =__stack_top
    ldr r0, =__bss_start
    ldr r1, =__bss_end
    mov r3, #0
1:  cmp r0,r1
    strlo r3,[r0],#4
    blo 1b
    mov r0,r2
    bl direct_main
"#
);

pub fn init(tree: Option<&fdt::Fdt>) -> u64 {
    pl011::bind(tree);
    let hz: u32;
    unsafe { asm!("mrc p15, 0, {}, c14, c0, 0",out(reg)hz) };
    hz as u64
}
pub fn ticks() -> u64 {
    let (lo, hi): (u32, u32);
    unsafe { asm!("mrrc p15, 1, {}, {}, c14",out(reg)lo,out(reg)hi) };
    (hi as u64) << 32 | lo as u64
}

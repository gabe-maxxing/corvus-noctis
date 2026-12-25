//! AArch64 Image ABI. x0 holds the DTB. The loader supplies RAM with MMU off.
//! The binary is linked at zero and fixes up only R_AARCH64_RELATIVE entries.
use core::arch::{asm, global_asm};
#[path = "../pl011.rs"]
mod pl011;
pub use pl011::{receive, send};

global_asm!(
    r#"
.section .text.boot,"ax"
.global _start
_start:
    b entry
    .word 0
    .quad 0x80000
    .quad __image_size
    .quad 8
    .quad 0,0,0
    .word 0x644d5241
    .word 0
entry:
    msr daifset,#15
    adr x1,__stack_top
    mov sp,x1
    adr x1,__bss_start
    adr x2,__bss_end
1:  cmp x1,x2
    b.hs 2f
    stp xzr,xzr,[x1],#16
    b 1b
2:  adr x1,__rela_start
    adr x2,__rela_end
    adr x3,_start
3:  cmp x1,x2
    b.hs 4f
    ldp x4,x5,[x1],#16
    ldr x6,[x1],#8
    cmp x5,#1027
    b.ne 5f
    add x6,x6,x3
    str x6,[x3,x4]
    b 3b
4:  bl direct_main
5:  wfe
    b 5b
"#
);

pub fn init(tree: Option<&fdt::Fdt>) -> u64 {
    pl011::bind(tree);
    let hz;
    unsafe { asm!("mrs {},cntfrq_el0",out(reg)hz) };
    hz
}
pub fn ticks() -> u64 {
    let count;
    unsafe { asm!("mrs {},cntvct_el0",out(reg)count) };
    count
}

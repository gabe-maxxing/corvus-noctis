//! OpenSBI enters S-mode with the hart ID in a0 and the DTB in a1.
use core::arch::{asm, global_asm};
global_asm!(
    r#"
.section .text.boot,"ax"
.global _start
_start:
    .option push
    .option norelax
    la sp, __stack_top
    la t0, __bss_start
    la t1, __bss_end
    .option pop
1:  bgeu t0,t1,2f
    sd zero,0(t0)
    addi t0,t0,8
    j 1b
2:  mv a0,a1
    call direct_main
"#
);

pub fn init(tree: Option<&fdt::Fdt>) -> u64 {
    tree.and_then(|t| {
        crate::root_child(t, "cpus")?
            .property("timebase-frequency")?
            .as_usize()
    })
    .expect("DTB timebase required") as u64
}
pub fn ticks() -> u64 {
    let t;
    unsafe { asm!("rdtime {}",out(reg)t) };
    t
}
// Legacy SBI console calls preserve every register except a0.
fn console(id: usize, arg: usize) -> usize {
    let result;
    unsafe { asm!("ecall",in("a7")id,inlateout("a0")arg=>result) };
    result
}
pub fn send(b: u8) {
    console(1, b.into());
}
pub fn receive() -> Option<u8> {
    u8::try_from(console(2, 0)).ok()
}

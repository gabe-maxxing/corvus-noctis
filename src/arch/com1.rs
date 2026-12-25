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

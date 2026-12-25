//! Legacy PC, VGA text mode, translated PS/2 set 1 and COM1.
use core::arch::{asm, global_asm};
global_asm!(
    r#"
.section .text.boot,"ax"
.global _start
_start:
    cld
    lea esp,[__stack_top]
    lea edi,[__bss_start]
    lea ecx,[__bss_end]
    sub ecx,edi
    xor eax,eax
    rep stosb
    sub esp,12
    push eax
    call direct_main

.text
.global memcpy
memcpy:
    push edi
    push esi
    mov edi,[esp+12]
    mov esi,[esp+16]
    mov ecx,[esp+20]
    mov eax,edi
    rep movsb
    pop esi
    pop edi
    ret
.global memmove
memmove:
    mov eax,[esp+4]
    cmp eax,[esp+8]
    jbe memcpy
    push edi
    push esi
    mov ecx,[esp+20]
    lea edi,[eax+ecx-1]
    mov esi,[esp+16]
    lea esi,[esi+ecx-1]
    std
    rep movsb
    cld
    pop esi
    pop edi
    ret
.global memset
memset:
    push edi
    mov edi,[esp+8]
    mov eax,[esp+12]
    mov ecx,[esp+16]
    rep stosb
    mov eax,[esp+8]
    pop edi
    ret
"#
);

fn input(port: u16) -> u8 {
    let b;
    unsafe { asm!("in al,dx",in("dx")port,out("al")b) };
    b
}
fn output(port: u16, b: u8) {
    unsafe { asm!("out dx,al",in("dx")port,in("al")b) }
}
pub fn init(_: Option<&fdt::Fdt>) -> u64 {
    for (port, value) in [
        (0x3f9, 0),
        (0x3fb, 128),
        (0x3f8, 1),
        (0x3f9, 0),
        (0x3fb, 3),
        (0x3fa, 7),
        (0x3fc, 3),
    ] {
        output(port, value);
    }
    // PIT channel 0, mode 2, divisor 65536. Sample before each wrap.
    output(0x43, 0x34);
    output(0x40, 0);
    output(0x40, 0);
    1_193_182
}

pub fn ticks() -> u64 {
    static mut LAST: u16 = 0;
    static mut COUNT: u64 = 0;
    output(0x43, 0);
    let value = u16::from_le_bytes([input(0x40), input(0x40)]);
    unsafe {
        COUNT += LAST.wrapping_sub(value) as u64;
        LAST = value;
        COUNT
    }
}

pub fn send(b: u8) {
    for _ in 0..10000 {
        let status = input(0x3fd);
        if status == 255 {
            break;
        }
        if status & 32 != 0 {
            output(0x3f8, b);
            break;
        }
    }
    const VGA: *mut u16 = 0xb8000 as *mut u16;
    static mut POS: usize = 0;
    static mut ESC: bool = false;
    unsafe {
        if ESC {
            if b == b'J' {
                for i in 0..2000 {
                    VGA.add(i).write_volatile(0x0720)
                }
                POS = 0;
            }
            if b.is_ascii_alphabetic() {
                ESC = false;
            }
            return;
        }
        match b {
            27 => ESC = true,
            8 => POS = POS.saturating_sub(1),
            b'\r' => POS -= POS % 80,
            b'\n' => POS += 80 - POS % 80,
            32..=126 => {
                VGA.add(POS).write_volatile(0x0f00 | b as u16);
                POS += 1;
            }
            _ => {}
        }
        if POS >= 2000 {
            for i in 0..1920 {
                VGA.add(i).write_volatile(VGA.add(i + 80).read_volatile());
            }
            for i in 1920..2000 {
                VGA.add(i).write_volatile(0x0720);
            }
            POS = 1920;
        }
        for (reg, val) in [(14, (POS >> 8) as u8), (15, POS as u8)] {
            output(0x3d4, reg);
            output(0x3d5, val);
        }
    }
}

pub fn receive() -> Option<u8> {
    let status = input(0x3fd);
    if status != 255 && status & 1 != 0 {
        return Some(input(0x3f8));
    }
    if input(0x64) & 0x21 != 1 {
        return None;
    }
    static mut SHIFT: u8 = 0;
    static mut CTRL: bool = false;
    let code = input(0x60);
    unsafe {
        match code {
            42 => SHIFT |= 1,
            54 => SHIFT |= 2,
            170 => SHIFT &= !1,
            182 => SHIFT &= !2,
            29 => CTRL = true,
            157 => CTRL = false,
            46 if CTRL => return Some(3),
            _ => {
                let table: &[u8] = if SHIFT == 0 {
                    b"\0\x1b1234567890-=\x08\tqwertyuiop[]\r\0asdfghjkl;'\x60\0\\zxcvbnm,./\0*\0 "
                } else {
                    b"\0\x1b!@#$%^&*()_+\x08\tQWERTYUIOP{}\r\0ASDFGHJKL:\x22~\0|ZXCVBNM<>?\0*\0 "
                };
                return table.get(code as usize).copied().filter(|b| *b != 0);
            }
        }
    }
    None
}

// Freestanding i686 uses the compiler's ELF ABI without libc.
#[no_mangle]
unsafe extern "C" fn bcmp(a: *const u8, b: *const u8, n: usize) -> i32 {
    for i in 0..n {
        if a.add(i).read_volatile() != b.add(i).read_volatile() {
            return 1;
        }
    }
    0
}

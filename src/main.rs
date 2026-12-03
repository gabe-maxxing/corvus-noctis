#![no_std]
#![no_main]

mod calc;
mod console;
mod frames;
mod ramfb;
mod shell;
mod tablet;
mod uart;

use core::arch::{asm, global_asm};
use core::cell::UnsafeCell;
use core::panic::PanicInfo;

use console::Console;
use frames::Frames;
use shell::{banner, Shell};
use tablet::{Tablet, ABS_MAX, ABS_X, ABS_Y, BTN_LEFT, BTN_TOUCH, EV_ABS, EV_KEY};

global_asm!(
    ".section .text.boot,\"ax\"",
    ".global _start",
    "_start:",
    "ldr x0, =__stack_top",
    "mov sp, x0",
    "ldr x0, =__bss_start",
    "ldr x1, =__bss_end",
    "1:",
    "cmp x0, x1",
    "b.hs 2f",
    "str xzr, [x0], #8",
    "b 1b",
    "2:",
    "bl kernel_main",
);

/// Single-core, interrupt-free kernel: plain global state is sound here.
struct Global<T>(UnsafeCell<T>);
unsafe impl<T> Sync for Global<T> {}

static SHELL: Global<Shell> = Global(UnsafeCell::new(Shell::new()));

static CONSOLE: Global<Option<Console>> = Global(UnsafeCell::new(None));

fn screen() -> Option<&'static mut Console> {
    unsafe { (*CONSOLE.0.get()).as_mut() }
}

/// Shell output (used by shell.rs): serial (for QEMU debugging and the browser console) and the
/// bitmap terminal receive the same bytes.
pub(crate) fn print(text: &str) {
    uart::print(text);
    if let Some(console) = screen() {
        for byte in text.bytes() {
            console.write_byte(byte);
        }
    }
}

fn ticks() -> (u64, u64) {
    let (count, frequency): (u64, u64);
    unsafe {
        asm!("mrs {}, cntpct_el0", out(reg) count, options(nomem, nostack));
        asm!("mrs {}, cntfrq_el0", out(reg) frequency, options(nomem, nostack));
    }
    (count, frequency)
}

#[no_mangle]
extern "C" fn kernel_main() -> ! {
    let display = ramfb::init();
    let logo = if display { Frames::load().filter(|f| f.width <= 112 && f.height <= 84) } else { None };
    if display {
        let mut console = Console::new();
        let (start, frequency) = ticks();
        let mut previous = u64::MAX;
        while ticks().0.saturating_sub(start) < frequency * 3 / 2 {
            let elapsed = ticks().0.saturating_sub(start) / (frequency / 1000).max(1);
            if elapsed / 120 != previous { console.splash(elapsed); previous = elapsed / 120; }
        }
        console.draw_chrome(logo.as_ref());
        unsafe { *CONSOLE.0.get() = Some(console) };
    }
    let mut pointer = Tablet::init();

    banner();
    uart::print(if display { "[ramfb] 800x600 XRGB8888 up\n" } else { "[ramfb] not present, serial only\n" });
    match &pointer {
        Some(tablet) => {
            uart::print("[input] ");
            uart::print(core::str::from_utf8(&tablet.name[..tablet.name_len]).unwrap_or("virtio-input"));
            uart::print("\n");
        }
        None => uart::print("[input] no virtio tablet\n"),
    }
    if let Some(frames) = &logo {
        uart::print("[logo] ");
        uart::print_u32(frames.count as u32);
        uart::print(" bounded frames\n");
    }
    print("corvus> ");

    let shell = unsafe { &mut *SHELL.0.get() };
    let (mut x, mut y) = (0u32, 0u32);
    let mut pointer_down = false;
    let mut pressed: Option<&str> = None;
    let mut frame = 0usize;
    let mut next_frame = 0u64;

    loop {
        let (now, frequency) = ticks();
        shell.tick(now / (frequency / 1000).max(1));
        if let Some(byte) = uart::try_receive() {
            shell.feed(byte);
        }

        if let Some(event) = pointer.as_mut().and_then(Tablet::poll) {
            match (event.kind, event.code) {
                (EV_ABS, ABS_X) => x = event.value.min(ABS_MAX) * ramfb::WIDTH as u32 / (ABS_MAX + 1),
                (EV_ABS, ABS_Y) => y = event.value.min(ABS_MAX) * ramfb::HEIGHT as u32 / (ABS_MAX + 1),
                (EV_KEY, BTN_LEFT | BTN_TOUCH) => {
                    if event.value == 1 && !pointer_down {
                        pointer_down = true;
                        if shell.nest.page != shell::nest::Page::Closed {
                            let action = shell.nest.hit(x as usize, y as usize).unwrap_or(shell::nest::Action::Character(0));
                            shell.nest_action(action);
                        } else if let Some(command) = Console::hit_button(x as usize, y as usize) {
                            pressed = Some(command);
                            if let Some(console) = screen() { console.draw_button(command,true); }
                            uart::print("\n[pointer] ");
                            for byte in command.bytes() { uart::send(byte.to_ascii_uppercase()); }
                            uart::print(" pressed at "); uart::print_u32(x); uart::print(","); uart::print_u32(y);
                            uart::print("\ncorvus> "); shell.action(command);
                        }
                    } else if event.value == 0 {
                        pointer_down = false;
                        if let Some(command) = pressed.take() {
                            if let Some(console) = screen() { console.draw_button(command,false); }
                        }
                    }
                }
                _ => {}
            }
        }

        if shell.nest.page != shell::nest::Page::Closed { continue; }
        if let Some(console) = screen() { console.update_chrome(now / (frequency / 1000).max(1), shell.dio_online); }
        if let (Some(frames), Some(console)) = (&logo, screen()) {
            if console.logo_requested {
                console.logo_requested = false; frame = 0; next_frame = 0;
                console.frame(frames, 0);
            }
            if frames.count > 1 {
                let (now, frequency) = ticks();
                if now >= next_frame {
                    frame = (frame + 1) % frames.count;
                    console.frame(frames, frame);
                    next_frame = now + frequency * frames.delay_ms as u64 / 1000;
                }
            }
        }
    }
}

#[panic_handler]
fn panic(_: &PanicInfo) -> ! {
    uart::print("\nKernel panic.\n");
    loop {
        unsafe { asm!("wfe", options(nomem, nostack)) };
    }
}

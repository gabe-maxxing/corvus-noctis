mod discovery;
use uefi::{boot, entry, proto::console::gop::GraphicsOutput, Status};

#[entry]
fn main() -> Status {
    boot::set_watchdog_timer(0, 0x10000, None).unwrap();
    let handle = boot::get_handle_for_protocol::<GraphicsOutput>().unwrap();
    let mut gop = boot::open_protocol_exclusive::<GraphicsOutput>(handle).unwrap();
    unsafe { ramfb::backend::init(&mut gop) };
    use uefi::mem::memory_map::MemoryMap;
    let map = boot::memory_map(boot::MemoryType::LOADER_DATA).unwrap();
    assert!(map
        .entries()
        .any(|d| d.ty == boot::MemoryType::CONVENTIONAL));
    let rate = arch::init();
    assert!(rate > 0);
    arch::serial("CPU OK\n");
    discovery::scan(&map);
    discovery::storage();
    let start = arch::ticks();
    let logo = Frames::load().filter(|f| f.width <= 112 && f.height <= 84);
    let mut console = Console::new();
    console.draw_chrome(logo.as_ref());
    unsafe {
        *CONSOLE.0.get() = Some(console);
    }
    banner();
    ramfb::backend::flush(&mut gop);
    arch::serial("CORVUS READY\n");
    print("corvus> ");
    let shell = unsafe { &mut *SHELL.0.get() };
    let mut next = 0;
    loop {
        ramfb::backend::flush(&mut gop);
        let ms = arch::ticks().wrapping_sub(start) / rate;
        shell.tick(ms);
        if let Some(byte) = key() {
            arch::kernel(|| shell.feed(byte));
        } else {
            boot::stall(core::time::Duration::from_millis(2));
        }
        let console = screen().unwrap();
        console.update_chrome(ms, false);
        if let Some(f) = &logo {
            if ms >= next {
                let delay = (f.delay_ms as u64).max(1);
                console.frame(f, (ms / delay) as usize % f.count);
                next = ms + delay;
            }
        }
    }
}

#[panic_handler]
fn panic(info: &core::panic::PanicInfo) -> ! {
    if let Some(loc) = info.location() {
        arch::serial(loc.file());
        arch::serial(calc::format(loc.line() as i64, &mut [0; 20]));
    }
    fatal()
}

fn fatal() -> ! {
    arch::serial("PANIC\n");
    use embedded_graphics::{
        mono_font::{ascii::FONT_10X20, MonoTextStyle},
        prelude::*,
        text::Text,
    };
    let mut fb = ramfb::Framebuffer;
    fb.fill(0, 0, 800, 600, 0x9c0020);
    let _ = Text::new(
        "CORVUS PANIC",
        Point::new(12, 30),
        MonoTextStyle::new(&FONT_10X20, ramfb::rgb(0xffffff)),
    )
    .draw(&mut fb);
    loop {
        core::hint::spin_loop()
    }
}

// PS/2 and USB boot keyboards share the firmware console input queue.
fn key() -> Option<u8> {
    use uefi::proto::console::text::Key;
    uefi::system::with_stdin(|input| match input.read_key().ok()?? {
        Key::Printable(c) => u8::try_from(u16::from(c)).ok().filter(u8::is_ascii),
        _ => None,
    })
}

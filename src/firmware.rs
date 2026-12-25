use uefi::{boot, entry, proto::console::gop::GraphicsOutput, Status};

#[entry]
fn main() -> Status {
    boot::set_watchdog_timer(0, 0x10000, None).unwrap();
    let handle = boot::get_handle_for_protocol::<GraphicsOutput>().unwrap();
    let mut gop = boot::open_protocol_exclusive::<GraphicsOutput>(handle).unwrap();
    let mode = gop.current_mode_info();
    let mut fb = gop.frame_buffer();
    assert!(mode.stride() >= 320 && fb.size() >= mode.stride() * 64 * 4);
    unsafe {
        PANIC_FB = (fb.as_mut_ptr().cast(), mode.stride());
    }
    use uefi::mem::memory_map::MemoryMap;
    let map = boot::memory_map(boot::MemoryType::LOADER_DATA).unwrap();
    assert!(map
        .entries()
        .any(|d| d.ty == boot::MemoryType::CONVENTIONAL));
    assert!(arch::init() > 0);
    arch::serial("CPU OK\n");
    message("CORVUS UEFI");
    arch::serial("CORVUS UEFI\n");
    loop {
        if key() == Some(b"a"[0]) {
            arch::serial("KEY OK\n");
        }
        boot::stall(core::time::Duration::from_millis(10));
    }
}

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    fatal()
}

static mut PANIC_FB: (*mut u32, usize) = (core::ptr::null_mut(), 0);
fn fatal() -> ! {
    unsafe {
        let (base, stride) = PANIC_FB;
        if !base.is_null() {
            for y in 0..64 {
                for x in 0..320 {
                    base.add(y * stride + x).write_volatile(0x9c0020);
                }
            }
        }
    }
    message("CORVUS PANIC");
    arch::serial("PANIC\n");
    loop {
        core::hint::spin_loop()
    }
}

fn message(text: &str) {
    use embedded_graphics::mono_font::ascii::FONT_10X20;
    use embedded_graphics::mono_font::MonoTextStyle;
    use embedded_graphics::prelude::*;
    use embedded_graphics::text::Text;
    struct Output<'a>(&'a mut [u8], usize);
    impl OriginDimensions for Output<'_> {
        fn size(&self) -> Size {
            Size::new(320, 64)
        }
    }
    impl DrawTarget for Output<'_> {
        type Color = embedded_graphics::pixelcolor::Rgb888;
        type Error = core::convert::Infallible;
        fn draw_iter<I: IntoIterator<Item = Pixel<Self::Color>>>(
            &mut self,
            pixels: I,
        ) -> Result<(), Self::Error> {
            for Pixel(p, _) in pixels {
                let i = (p.y as usize * self.1 + p.x as usize) * 4;
                self.0[i..i + 3].fill(255);
            }
            Ok(())
        }
    }
    let (ptr, stride) = unsafe { PANIC_FB };
    if ptr.is_null() {
        return;
    }
    let mut out = Output(
        unsafe { core::slice::from_raw_parts_mut(ptr.cast(), stride * 64 * 4) },
        stride,
    );
    Text::new(
        text,
        Point::new(12, 30),
        MonoTextStyle::new(&FONT_10X20, embedded_graphics::pixelcolor::Rgb888::WHITE),
    )
    .draw(&mut out)
    .unwrap();
}

// PS/2 and USB boot keyboards share the firmware console input queue.
fn key() -> Option<u8> {
    use uefi::proto::console::text::Key;
    uefi::system::with_stdin(|input| match input.read_key().ok()?? {
        Key::Printable(c) => u8::try_from(u16::from(c)).ok().filter(u8::is_ascii),
        _ => None,
    })
}

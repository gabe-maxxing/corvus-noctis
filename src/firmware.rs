use uefi::{boot, entry, proto::console::gop::GraphicsOutput, Status};

#[entry]
fn main() -> Status {
    boot::set_watchdog_timer(0, 0x10000, None).unwrap();
    let handle = boot::get_handle_for_protocol::<GraphicsOutput>().unwrap();
    let mut gop = boot::open_protocol_exclusive::<GraphicsOutput>(handle).unwrap();
    let mode = gop.current_mode_info();
    let mut fb = gop.frame_buffer();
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
    let size = fb.size();
    let mut out = Output(
        unsafe { core::slice::from_raw_parts_mut(fb.as_mut_ptr(), size) },
        mode.stride(),
    );
    Text::new(
        "CORVUS UEFI",
        Point::new(12, 30),
        MonoTextStyle::new(&FONT_10X20, embedded_graphics::pixelcolor::Rgb888::WHITE),
    )
    .draw(&mut out)
    .unwrap();
    arch::serial("CORVUS UEFI\n");
    loop {
        boot::stall(core::time::Duration::from_millis(10));
    }
}

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    arch::serial("PANIC\n");
    loop {
        core::hint::spin_loop()
    }
}

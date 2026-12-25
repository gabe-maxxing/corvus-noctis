use embedded_graphics::pixelcolor::{Rgb888, RgbColor};
use embedded_graphics::prelude::*;
use embedded_graphics::primitives::Rectangle;

#[cfg(feature = "direct")]
#[path = "simplefb.rs"]
pub mod backend;

pub const WIDTH: usize = 800;
pub const HEIGHT: usize = 600;

#[cfg(all(target_os = "none", not(feature = "direct")))]
#[path = "arch/aarch64/ramfb.rs"]
mod backend;
#[cfg(all(target_os = "none", not(feature = "direct")))]
pub use backend::init;
#[cfg(target_os = "uefi")]
#[path = "gop.rs"]
pub mod backend;

pub const fn rgb(value: u32) -> Rgb888 {
    Rgb888::new((value >> 16) as u8, (value >> 8) as u8, value as u8)
}

fn pack(color: Rgb888) -> u32 {
    (color.r() as u32) << 16 | (color.g() as u32) << 8 | color.b() as u32
}

/// embedded-graphics drawing target backed by the ramfb pixels.
pub struct Framebuffer;

impl Framebuffer {
    #[inline]
    pub fn put(&mut self, x: usize, y: usize, value: u32) {
        if x < WIDTH && y < HEIGHT {
            backend::put(x, y, value);
        }
    }

    pub fn fill(&mut self, x: usize, y: usize, w: usize, h: usize, value: u32) {
        for row in y..(y + h).min(HEIGHT) {
            for col in x..(x + w).min(WIDTH) {
                self.put(col, row, value);
            }
        }
    }
}

impl OriginDimensions for Framebuffer {
    fn size(&self) -> Size {
        Size::new(WIDTH as u32, HEIGHT as u32)
    }
}

impl DrawTarget for Framebuffer {
    type Color = Rgb888;
    type Error = core::convert::Infallible;

    fn draw_iter<I: IntoIterator<Item = Pixel<Rgb888>>>(
        &mut self,
        pixels: I,
    ) -> Result<(), Self::Error> {
        for Pixel(point, color) in pixels {
            if point.x >= 0 && point.y >= 0 {
                self.put(point.x as usize, point.y as usize, pack(color));
            }
        }
        Ok(())
    }

    fn fill_solid(&mut self, area: &Rectangle, color: Rgb888) -> Result<(), Self::Error> {
        let area = area.intersection(&self.bounding_box());
        self.fill(
            area.top_left.x as usize,
            area.top_left.y as usize,
            area.size.width as usize,
            area.size.height as usize,
            pack(color),
        );
        Ok(())
    }
}

/// Draws into `inner` with every pixel scaled to an `s`×`s` block, used for
/// the large CORVUS title and the HELP label.
pub struct Scaled<'a> {
    pub inner: &'a mut Framebuffer,
    pub scale: u32,
    pub origin: Point,
}

impl OriginDimensions for Scaled<'_> {
    fn size(&self) -> Size {
        Size::new(WIDTH as u32 / self.scale, HEIGHT as u32 / self.scale)
    }
}

impl DrawTarget for Scaled<'_> {
    type Color = Rgb888;
    type Error = core::convert::Infallible;

    fn draw_iter<I: IntoIterator<Item = Pixel<Rgb888>>>(
        &mut self,
        pixels: I,
    ) -> Result<(), Self::Error> {
        let s = self.scale as i32;
        for Pixel(point, color) in pixels {
            let x = self.origin.x + point.x * s;
            let y = self.origin.y + point.y * s;
            if x >= 0 && y >= 0 {
                self.inner
                    .fill(x as usize, y as usize, s as usize, s as usize, pack(color));
            }
        }
        Ok(())
    }
}

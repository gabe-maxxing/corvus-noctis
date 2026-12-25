//! Center the logical Corvus canvas, scaling pixel boundaries rather than
//! rounding a scale factor. This also covers fractional scales and portrait.
use super::{HEIGHT, WIDTH};
use uefi::proto::console::gop::{GraphicsOutput, PixelFormat};

#[derive(Clone, Copy)]
struct Surface {
    base: *mut u32,
    stride: usize,
    width: usize,
    height: usize,
    rgb: bool,
}
static mut DISPLAY: Option<Surface> = None;

// The caller keeps the GOP mode and protocol alive for the entire main loop.
pub unsafe fn init(gop: &mut GraphicsOutput) {
    let mode = gop.current_mode_info();
    let (w, h) = mode.resolution();
    let stride = mode.stride();
    let rgb = match mode.pixel_format() {
        PixelFormat::Rgb => true,
        PixelFormat::Bgr => false,
        _ => panic!("need direct 32-bit GOP"),
    };
    let mut fb = gop.frame_buffer();
    assert!(w > 0 && h > 0 && stride >= w && stride <= fb.size() / 4 / h);
    let width = w.min(h * WIDTH / HEIGHT);
    let height = h.min(w * HEIGHT / WIDTH);
    let base = fb.as_mut_ptr().cast::<u32>();
    for y in 0..h {
        for x in 0..w {
            base.add(y * stride + x).write_volatile(0);
        }
    }
    DISPLAY = Some(Surface {
        base: base.add((h - height) / 2 * stride + (w - width) / 2),
        stride,
        width,
        height,
        rgb,
    });
}

pub fn put(x: usize, y: usize, value: u32) {
    unsafe {
        let Some(s) = DISPLAY else { return };
        let color = if s.rgb {
            value.swap_bytes() >> 8
        } else {
            value
        };
        for row in y * s.height / HEIGHT..(y + 1) * s.height / HEIGHT {
            for col in x * s.width / WIDTH..(x + 1) * s.width / WIDTH {
                s.base.add(row * s.stride + col).write_volatile(color);
            }
        }
    }
}

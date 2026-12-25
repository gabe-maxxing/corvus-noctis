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
static mut SHADOW: *mut u32 = core::ptr::null_mut();
static mut DIRTY: bool = false;
static mut DISPLAY: Option<Surface> = None;

// The caller keeps the GOP mode and protocol alive for the entire main loop.
pub unsafe fn init(gop: &mut GraphicsOutput) {
    let mode = gop.current_mode_info();
    let (w, h) = mode.resolution();
    assert!(w > 0 && h > 0);
    let rgb = mode.pixel_format() == PixelFormat::Rgb;
    let (base, stride) = match mode.pixel_format() {
        PixelFormat::Rgb | PixelFormat::Bgr => {
            let mut fb = gop.frame_buffer();
            assert!(mode.stride() >= w && mode.stride() <= fb.size() / 4 / h);
            (fb.as_mut_ptr().cast::<u32>(), mode.stride())
        }
        _ => {
            use uefi::boot::{allocate_pages, AllocateType, MemoryType};
            let bytes = w.checked_mul(h).and_then(|n| n.checked_mul(4)).unwrap();
            SHADOW = allocate_pages(
                AllocateType::AnyPages,
                MemoryType::LOADER_DATA,
                bytes.div_ceil(4096),
            )
            .unwrap()
            .as_ptr()
            .cast();
            (SHADOW, w)
        }
    };
    let width = w.min(h * WIDTH / HEIGHT);
    let height = h.min(w * HEIGHT / WIDTH);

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
        DIRTY = true;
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

// Call boot services outside the x86 interrupt-masked section.
pub fn flush(gop: &mut GraphicsOutput) {
    use uefi::proto::console::gop::{BltOp, BltRegion};
    unsafe {
        if SHADOW.is_null() || !DIRTY {
            return;
        }
        let dims = gop.current_mode_info().resolution();
        let buffer = core::slice::from_raw_parts(SHADOW.cast(), dims.0 * dims.1);
        gop.blt(BltOp::BufferToVideo {
            buffer,
            src: BltRegion::Full,
            dest: (0, 0),
            dims,
        })
        .unwrap();
        DIRTY = false;
    }
}

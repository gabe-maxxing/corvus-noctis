//! Direct boot accepts a firmware-initialized, CPU-addressable linear surface.
use super::{HEIGHT, WIDTH};

#[derive(Copy, Clone)]
struct Surface {
    base: *mut u32,
    stride: usize,
    w: usize,
    h: usize,
    rgb: bool,
}
static mut FB: Option<Surface> = None;

pub unsafe fn init(tree: &fdt::Fdt) -> Option<()> {
    // Only accept direct children of the root or /chosen. Nested buses
    // may need address translation before a register is CPU accessible.
    let node = tree
        .find_node("/")?
        .children()
        .chain(
            crate::root_child(tree, "chosen")
                .into_iter()
                .flat_map(|n| n.children()),
        )
        .find(|n| {
            n.compatible()
                .is_some_and(|c| c.all().any(|name| name == "simple-framebuffer"))
        })?;
    if !matches!(
        node.property("status").and_then(|p| p.as_str()),
        None | Some("okay" | "ok")
    ) {
        return None;
    }
    let (address, capacity) = crate::physical_reg(node)?;
    let prop = |name| node.property(name)?.as_usize();
    let (width, height, bytes) = (prop("width")?, prop("height")?, prop("stride")?);
    let rgb = match node.property("format")?.as_str()? {
        "a8r8g8b8" | "x8r8g8b8" => false,
        "a8b8g8r8" | "x8b8g8r8" => true,
        _ => return None,
    };
    let len = bytes.checked_mul(height)?;
    if bytes % 4 != 0
        || bytes / 4 < width
        || len > capacity
        || width == 0
        || height == 0
        || width > 16384
        || height > 16384
    {
        return None;
    }
    let stride = bytes / 4;
    let (w, h) = (
        width.min(height * WIDTH / HEIGHT),
        height.min(width * HEIGHT / WIDTH),
    );
    let offset = (height - h) / 2 * stride + (width - w) / 2;
    FB = Some(Surface {
        base: (address as *mut u32).add(offset),
        stride,
        w,
        h,
        rgb,
    });
    Some(())
}
pub fn put(x: usize, y: usize, color: u32) {
    unsafe {
        let Some(s) = FB else { return };
        let pixel = 0xff000000
            | if s.rgb {
                color.swap_bytes() >> 8
            } else {
                color
            };
        for r in y * s.h / HEIGHT..(y + 1) * s.h / HEIGHT {
            for c in x * s.w / WIDTH..(x + 1) * s.w / WIDTH {
                s.base.add(r * s.stride + c).write_volatile(pixel);
            }
        }
    }
}

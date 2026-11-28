//! Full-screen ramfb and browser views. Hit-testing uses the same row geometry.
use super::*;
use crate::shell::nest::BANNER;
use crate::shell::nest::{count, Nest, Page, Unit, FOOTER, ROW_HEIGHT, ROW_TOP, VISIBLE};
use crate::shell::nest_kb::Badge;
use embedded_graphics::mono_font::ascii::FONT_5X7;
use embedded_graphics::primitives::{Circle, PrimitiveStyle};

#[cfg(target_arch = "wasm32")]
const LAUNCHER: (usize, usize, usize, usize) = (398, 48, 148, 62);
#[cfg(not(target_arch = "wasm32"))]
const LAUNCHER: (usize, usize, usize, usize) = (614, 56, 168, 46);

impl Console {
    pub fn hits_nest(x: usize, y: usize) -> bool {
        let (left, top, w, h) = LAUNCHER;
        (left..left + w).contains(&x) && (top..top + h).contains(&y)
    }

    pub fn nest_launcher(&mut self) {
        let (x, y, w, h) = LAUNCHER;
        self.fb.fill(x, y, w, h, PURPLE_DARK);
        self.fb.fill(x, y, 4, h, GOLD);
        self.big_text("NEST", x + (w - 80) / 2, y + (h - 40) / 2, 2, GOLD);
    }

    pub fn restore_terminal(&mut self) {
        let logo = if self.has_logo { Frames::load() } else { None };
        self.draw_chrome(logo.as_ref());
        for row in 0..ROWS {
            for col in 0..COLS {
                self.draw_cell(row, col);
            }
        }
        self.redraw_cursor(true);
        #[cfg(not(target_arch = "wasm32"))]
        {
            self.status_second = u64::MAX;
        }
    }

    fn nest_button(&mut self, x: usize, w: usize, label: &str) {
        self.fb.fill(x, FOOTER, w, 52, PURPLE_DARK);
        self.big_text(label, x + (w - label.len() * 10) / 2, FOOTER + 16, 1, GOLD);
    }

    fn nest_paragraph(&mut self, text: &str, y: usize, lines: usize) {
        // Inputs are printable ASCII. Wrap long process names/words as well.
        let mut rest = text;
        for row in 0..lines {
            if rest.is_empty() {
                break;
            }
            let limit = rest.len().min(72);
            let end = if limit == rest.len() {
                limit
            } else {
                rest[..limit].rfind(' ').filter(|&n| n > 0).unwrap_or(limit)
            };
            self.big_text(&rest[..end], 32, y + row * 21, 1, TEXT);
            rest = rest[end..].trim_start();
        }
    }

    pub fn draw_nest(&mut self, view: &Nest) {
        count(Unit::Display);
        self.fb.fill(0, 0, WIDTH, HEIGHT, BACKGROUND);
        let style = MonoTextStyle::new(&FONT_5X7, rgb(GOLD));
        for (i, line) in BANNER.lines().enumerate() {
            let _ =
                Text::with_baseline(line, Point::new(16, 4 + i as i32 * 8), style, Baseline::Top)
                    .draw(&mut self.fb);
        }
        self.big_text(view.source(), 350, 24, 1, TEXT);
        let mut env_x = 350;
        view.environment(|part| {
            self.big_text(part, env_x, 42, 1, MUTED);
            env_x += part.len() * 10;
        });
        self.fb.fill(16, 64, WIDTH - 32, 2, PURPLE);
        self.nest_button(16, 126, "Back  Q");
        match view.page {
            Page::List => {
                self.big_text("Up/Down   Enter details", 526, 26, 1, MUTED);
                self.big_text("NAME", 38, 76, 1, MUTED);
                self.big_text("TICKS | %CPU/%MEM", 405, 76, 1, MUTED);
                self.big_text("STOP BADGE", 606, 76, 1, MUTED);
                for index in view.first()..view.len().min(view.first() + VISIBLE) {
                    let y = ROW_TOP + (index - view.first()) * ROW_HEIGHT;
                    let selected = index == view.selected;
                    self.fb.fill(
                        16,
                        y,
                        768,
                        ROW_HEIGHT - 3,
                        if selected { PURPLE } else { PURPLE_DARK },
                    );
                    if selected {
                        self.fb.fill(16, y, 5, ROW_HEIGHT - 3, GOLD);
                    }
                    let info = view.info(index);
                    let name = view.name(index);
                    if name.len() > 35 {
                        self.big_text(&name[..32], 38, y + 14, 1, TEXT);
                        self.big_text("...", 358, y + 14, 1, MUTED);
                    } else {
                        self.big_text(name, 38, y + 14, 1, TEXT);
                    }
                    let mut x = 405;
                    view.metric(index, &mut [0; 20], |text| {
                        self.big_text(text, x, y + 14, 1, TEXT);
                        x += text.len() * 10;
                    });
                    let color = match info.badge {
                        Badge::Safe => PALETTE[10],
                        Badge::Careful => GOLD,
                        Badge::System => PALETTE[12],
                    };
                    let _ = Circle::new(Point::new(606, (y + 17) as i32), 15)
                        .into_styled(PrimitiveStyle::with_fill(rgb(color)))
                        .draw(&mut self.fb);
                    self.big_text(info.badge.label(), 630, y + 14, 1, color);
                }
                self.big_text(view.footer(), 20, 505, 1, MUTED);
                self.nest_button(320, 138, view.sort_button());
                self.nest_button(158, 146, "Refresh  R");
                if view.first() > 0 {
                    self.nest_button(476, 142, "Previous");
                }
                if view.first() + VISIBLE < view.len() {
                    self.nest_button(635, 149, "Next");
                }
            }
            Page::Detail => {
                self.nest_button(158, 198, "Ask dio    ");
                // Return glyph for the ASCII bitmap font.
                self.fb.fill(305, FOOTER + 19, 2, 12, GOLD);
                self.fb.fill(292, FOOTER + 29, 15, 2, GOLD);
                for i in 0..5 {
                    self.fb.fill(291 + i, FOOTER + 29 - i, 2, 2, GOLD);
                    self.fb.fill(291 + i, FOOTER + 29 + i, 2, 2, GOLD);
                }
                self.big_text(view.attribution(), 510, 26, 1, GOLD);
                let [what, why, stop] = view.lines();
                let name = view.name(view.selected);
                self.big_text(name, 26, 84, if name.len() <= 36 { 2 } else { 1 }, TEXT);
                for (i, (label, text)) in [("WHAT", what), ("WHY", why), ("STOP", stop)]
                    .iter()
                    .enumerate()
                {
                    let y = 156 + i * 116;
                    self.big_text(label, 32, y, 1, GOLD);
                    self.nest_paragraph(text, y + 28, 4);
                }
            }
            Page::More => {
                self.big_text("Ask dio", 26, 84, 2, GOLD);
                self.big_text(view.name(view.selected), 32, 148, 1, TEXT);
                self.nest_paragraph(view.more_text(), 192, 15);
            }
            Page::Closed => {}
        }
    }
}

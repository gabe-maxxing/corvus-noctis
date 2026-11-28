//! Full-screen ramfb and browser views. Hit-testing uses the same row geometry.
use super::*;
use crate::shell::nest::{count, Nest, Page, Unit, FOOTER, ROW_HEIGHT, ROW_TOP, VISIBLE};
use crate::shell::nest_kb::Badge;

impl Console {
    pub fn restore_terminal(&mut self) {
        self.draw_chrome(Frames::load().as_ref());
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
        self.big_text("NEST", 20, 12, 2, GOLD);
        self.big_text(view.source(), 124, 26, 1, TEXT);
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
                        if selected { PURPLE_DARK } else { 0x17131e },
                    );
                    if selected {
                        self.fb.fill(16, y, 5, ROW_HEIGHT - 3, GOLD);
                    }
                    let info = view.info(index);
                    let name = view.name(index);
                    self.big_text(&name[..name.len().min(35)], 38, y + 14, 1, TEXT);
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
                    self.fb.fill(608, y + 20, 10, 10, color);
                    self.big_text(info.badge.label(), 630, y + 14, 1, color);
                }
                self.nest_button(158, 146, "Refresh  R");
                if view.first() > 0 {
                    self.nest_button(476, 142, "Previous");
                }
                if view.first() + VISIBLE < view.len() {
                    self.nest_button(635, 149, "Next");
                }
            }
            Page::Detail => {
                self.nest_button(158, 198, "Ask dio  Enter");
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

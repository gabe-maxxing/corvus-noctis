//! Full-screen ramfb and browser views. Hit-testing uses the same row geometry.
use super::*;
use crate::shell::nest::{count, Nest, Page, Unit, FOOTER, ROW_HEIGHT, ROW_TOP, VISIBLE};
use crate::shell::nest::{
    eggs::{self, Scene},
    BANNER,
};
use crate::shell::nest_kb::Badge;
use embedded_graphics::mono_font::ascii::{FONT_5X7, FONT_8X13};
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
        let label_x = x + (w - 80) / 2 + if cfg!(target_arch = "wasm32") { 16 } else { 0 };
        self.big_text("NEST", label_x, y + (h - 40) / 2, 2, GOLD);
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

    fn nest_small(&mut self, text: &str, x: i32, y: i32, color: u32) {
        let style = MonoTextStyle::new(&FONT_8X13, rgb(color));
        let _ =
            Text::with_baseline(text, Point::new(x, y), style, Baseline::Top).draw(&mut self.fb);
    }

    fn nest_banner(&mut self, view: &Nest) {
        let (scene, frame) = view.scene();
        let style = MonoTextStyle::new(&FONT_5X7, rgb(GOLD));
        for (row, line) in BANNER.lines().enumerate() {
            let split = line.len().min(20);
            let (crow, caption) = line.split_at(split);
            let mut origin = Point::new(16, 4 + row as i32 * 8);
            let _ = Text::with_baseline(
                caption,
                origin + Point::new(split as i32 * 5, 0),
                style,
                Baseline::Top,
            )
            .draw(&mut self.fb);
            if scene == Scene::Peck {
                // Hop down onto the selected row, dip the beak twice, then return.
                let reach = [0, 2, 5, 8, 8, 8, 8, 8, 8, 5, 2, 0][frame as usize];
                let target = ROW_TOP + (view.selected - view.first()) * ROW_HEIGHT;
                origin += Point::new(36 * reach, (target as i32 + 2) * reach / 8);
                if matches!(frame, 4 | 7) {
                    origin.y += 6;
                }
            }
            let _ = Text::with_baseline(crow, origin, style, Baseline::Top).draw(&mut self.fb);
            if scene == Scene::Blink && frame == 1 {
                if let Some(col) = crow.find('o') {
                    let x = origin.x as usize + col * 5;
                    self.fb.fill(x, origin.y as usize, 5, 7, BACKGROUND);
                    self.fb.fill(x, origin.y as usize + 4, 4, 1, GOLD);
                }
            }
        }
    }

    fn flock(&mut self, frame: u8) {
        let logo = Frames::load();
        for bird in 0..8 {
            let x = frame as i32 * 68 - (bird % 4) * 46 + (bird / 4) * 21;
            if x < 0 || x >= WIDTH as i32 {
                continue;
            }
            let y = 126 + (bird / 4) * 150 + (bird % 4) * 15 + (frame as i32 + bird) % 3 * 3;
            if let Some(frames) = &logo {
                frames.draw(
                    frame as usize % frames.count,
                    &mut self.fb,
                    x as usize,
                    y as usize,
                );
            } else {
                self.mark(
                    x as usize,
                    y as usize,
                    2,
                    (frame as usize + bird as usize) % 2,
                );
            }
        }
    }

    fn nest_footer(&mut self, view: &Nest) {
        let text = view.footer();
        if text == eggs::CREDITS {
            let x = 20 - i32::from(view.scene().1) * 16;
            self.nest_small(text, x, 508, GOLD);
        } else {
            self.big_text(text, 20, 505, 1, MUTED);
        }
    }

    pub fn draw_nest(&mut self, view: &Nest) {
        count(Unit::Display);
        self.fb.fill(0, 0, WIDTH, HEIGHT, BACKGROUND);
        self.big_text(view.source(), 350, 24, 1, TEXT);
        let mut env_x = 350;
        view.environment(|part| {
            self.big_text(part, env_x, 42, 1, MUTED);
            env_x += part.len() * 10;
        });
        self.fb.fill(16, 64, WIDTH - 32, 2, PURPLE);
        self.nest_button(16, 126, "Back  Q");
        if view.cold() {
            if view.cold_flash() {
                self.fb.fill(523, 14, 245, 36, PALETTE[12]);
            }
            self.big_text(
                "THE NEST IS COLD",
                535,
                22,
                1,
                if view.cold_flash() {
                    BACKGROUND
                } else {
                    PALETTE[12]
                },
            );
        }
        match view.page {
            Page::List => {
                if !view.cold() {
                    self.big_text("Up/Down   Enter details", 526, 26, 1, MUTED);
                }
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
                        if selected {
                            PURPLE
                        } else if view.dim(index) {
                            BACKGROUND
                        } else {
                            PURPLE_DARK
                        },
                    );
                    if selected {
                        self.fb.fill(16, y, 5, ROW_HEIGHT - 3, GOLD);
                    }
                    let dim = view.dim(index);
                    let ink = if dim {
                        MUTED
                    } else if view.lantern() && selected {
                        GOLD
                    } else {
                        TEXT
                    };
                    let note = view.row_note(index);
                    let name_y = if note.is_empty() { y + 14 } else { y + 4 };
                    let info = view.info(index);
                    let name = view.name(index);
                    if name.len() > 35 {
                        self.big_text(&name[..32], 38, name_y, 1, ink);
                        self.big_text("...", 358, name_y, 1, ink);
                    } else {
                        self.big_text(name, 38, name_y, 1, ink);
                    }
                    let mut x = 405;
                    view.metric(index, &mut [0; 20], |text| {
                        self.big_text(text, x, y + 14, 1, ink);
                        x += text.len() * 10;
                    });
                    if !note.is_empty() {
                        let label = if note == eggs::DOG {
                            "U o.o U  woof. hotspot secured."
                        } else {
                            note
                        };
                        self.nest_small(label, 38, (y + 27) as i32, if dim { MUTED } else { GOLD });
                    }
                    let color = if dim {
                        MUTED
                    } else {
                        match info.badge {
                            Badge::Safe => PALETTE[10],
                            Badge::Careful => GOLD,
                            Badge::System => PALETTE[12],
                        }
                    };
                    let _ = Circle::new(Point::new(606, (y + 17) as i32), 15)
                        .into_styled(PrimitiveStyle::with_fill(rgb(color)))
                        .draw(&mut self.fb);
                    self.big_text(info.badge.label(), 630, y + 14, 1, color);
                }
                if let (Scene::Flock, frame) = view.scene() {
                    self.flock(frame);
                }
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
                self.nest_small(view.attribution(), 350, 3, GOLD);
                let [what, why, stop] = view.lines();
                let name = view.name(view.selected);
                self.big_text(name, 26, 84, if name.len() <= 36 { 2 } else { 1 }, TEXT);
                for (i, (label, text)) in [("WHAT", what), ("WHY", why), ("STOP", stop)]
                    .iter()
                    .enumerate()
                {
                    let y = 132 + i * 112;
                    self.big_text(label, 32, y, 1, GOLD);
                    self.nest_paragraph(text, y + 28, 4);
                }
            }
            Page::More => {
                self.big_text("Ask dio", 26, 84, 2, GOLD);
                self.big_text(view.name(view.selected), 32, 148, 1, TEXT);
                self.big_text(view.dio_intro(), 32, 181, 1, GOLD);
                self.nest_paragraph(view.more_text(), 210, 14);
            }
            Page::Closed => {}
        }
        if view.page == Page::Detail && view.celebrates_vm() {
            self.nest_small(eggs::MIRROR, 24, 478, GOLD);
        }
        self.nest_banner(view);
        self.nest_footer(view);
    }
}

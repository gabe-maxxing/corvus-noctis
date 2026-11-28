//! Read-only task viewer. Ticks count subsystem activity since boot.
use super::nest_kb::{Info, LOCAL};
use crate::{calc, print};
use core::sync::atomic::{AtomicU32, Ordering};

pub enum Unit {
    Shell,
    Display,
    Pointer,
    Serial,
    Timer,
    Bridge,
}
static COUNTS: [AtomicU32; 6] = [const { AtomicU32::new(0) }; 6];

pub fn count(unit: Unit) {
    // Each guest has a single event loop and a single writer.
    let slot = &COUNTS[unit as usize];
    slot.store(
        slot.load(Ordering::Relaxed).saturating_add(1),
        Ordering::Relaxed,
    );
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Page {
    Closed,
    List,
    Detail,
}
#[derive(Clone, Copy)]
pub enum Action {
    Up,
    Down,
    Enter,
    Back,
}

pub struct Nest {
    pub page: Page,
    pub selected: usize,
}

impl Nest {
    pub const fn new() -> Self {
        Self {
            page: Page::Closed,
            selected: 0,
        }
    }

    pub fn open(&mut self) {
        self.page = Page::List;
        self.selected = 0;
        print("\x1b[?1049h");
        self.render();
    }

    pub fn act(&mut self, action: Action) {
        match (self.page, action) {
            (Page::List, Action::Up) => self.selected = self.selected.saturating_sub(1),
            (Page::List, Action::Down) => self.selected = (self.selected + 1).min(LOCAL.len() - 1),
            (Page::List, Action::Enter) => self.page = Page::Detail,
            (Page::Detail, Action::Back) => self.page = Page::List,
            (Page::List, Action::Back) => {
                self.page = Page::Closed;
                print("\x1b[?1049l");
                return;
            }
            _ => return,
        }
        self.render();
    }

    fn render(&self) {
        print("\x1b[2J\x1b[HNEST  /  Corvus\n\n");
        match self.page {
            Page::List => {
                for (index, entry) in LOCAL.iter().enumerate() {
                    print(if index == self.selected { "> " } else { "  " });
                    print(entry.name);
                    print("  ");
                    let mut digits = [0; 20];
                    print(calc::format(
                        COUNTS[index].load(Ordering::Relaxed) as i64,
                        &mut digits,
                    ));
                    print(" ticks  ");
                    print(entry.badge.label());
                    print("\n");
                }
                print("\nUp/Down  Enter details  Esc/q back\n");
            }
            Page::Detail => {
                let Info {
                    name,
                    what,
                    why,
                    stop,
                    ..
                } = &LOCAL[self.selected];
                print(name);
                print("\nWHAT  ");
                print(what);
                print("\nWHY   ");
                print(why);
                print("\nSTOP  ");
                print(stop);
                print("\n\nEsc/q back\n");
            }
            Page::Closed => {}
        }
    }
}

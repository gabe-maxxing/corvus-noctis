//! Read-only task viewer. Ticks count subsystem activity since boot.
use super::nest_kb::{Info, LOCAL};
use super::platform::{nest_screen, nest_serial as print};
use crate::calc;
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
    Open(usize),
    PreviousPage,
    NextPage,
    Refresh,
}

pub const ROW_TOP: usize = 104;
pub const ROW_HEIGHT: usize = 50;
pub const VISIBLE: usize = 8;
pub const FOOTER: usize = 528;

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

    pub fn len(&self) -> usize {
        LOCAL.len()
    }

    pub fn first(&self) -> usize {
        self.selected / VISIBLE * VISIBLE
    }

    pub fn info(&self, index: usize) -> &Info {
        &LOCAL[index]
    }

    pub fn metric(&self, index: usize, digits: &mut [u8; 20], mut emit: impl FnMut(&str)) {
        emit(calc::format(
            COUNTS[index].load(Ordering::Relaxed) as i64,
            digits,
        ));
        emit(" ticks");
    }

    pub fn hit(&self, x: usize, y: usize) -> Option<Action> {
        if !(16..784).contains(&x) {
            return None;
        }
        if (FOOTER..FOOTER + 52).contains(&y) {
            return match x {
                16..=141 => Some(Action::Back),
                158..=303 if self.page == Page::List => Some(Action::Refresh),
                476..=617 if self.page == Page::List && self.first() > 0 => {
                    Some(Action::PreviousPage)
                }
                635..=783 if self.page == Page::List && self.first() + VISIBLE < self.len() => {
                    Some(Action::NextPage)
                }
                _ => None,
            };
        }
        if self.page == Page::List && (ROW_TOP..ROW_TOP + VISIBLE * ROW_HEIGHT).contains(&y) {
            let index = self.first() + (y - ROW_TOP) / ROW_HEIGHT;
            if index < self.len() {
                return Some(Action::Open(index));
            }
        }
        None
    }

    pub fn act(&mut self, action: Action) {
        match (self.page, action) {
            (Page::List, Action::Up) => self.selected = self.selected.saturating_sub(1),
            (Page::List, Action::Down) => self.selected = (self.selected + 1).min(self.len() - 1),
            (Page::List, Action::Open(index)) if index < self.len() => {
                self.selected = index;
                self.page = Page::Detail;
            }
            (Page::List, Action::PreviousPage) => {
                self.selected = self.first().saturating_sub(VISIBLE)
            }
            (Page::List, Action::NextPage) => {
                self.selected = (self.first() + VISIBLE).min(self.len() - 1)
            }
            (Page::List, Action::Refresh) => {}
            (Page::List, Action::Enter) => self.page = Page::Detail,
            (Page::Detail, Action::Back) => self.page = Page::List,
            (Page::List, Action::Back) => {
                self.page = Page::Closed;
                nest_screen(self);
                print("\x1b[?1049l");
                return;
            }
            _ => return,
        }
        self.render();
    }

    fn render(&self) {
        nest_screen(self);
        print("\x1b[2J\x1b[HNEST  /  Corvus\n\n");
        match self.page {
            Page::List => {
                for index in self.first()..self.len().min(self.first() + VISIBLE) {
                    let entry = self.info(index);
                    print(if index == self.selected { "> " } else { "  " });
                    print(entry.name);
                    print("  ");
                    let mut digits = [0; 20];
                    self.metric(index, &mut digits, print);
                    print("  ");
                    print(entry.badge.symbol());
                    print(" ");
                    print(entry.badge.label());
                    print("\n");
                }
                print("\nUp/Down  Enter details  R refresh  Esc/q back\n");
            }
            Page::Detail => {
                let Info {
                    name,
                    what,
                    why,
                    stop,
                    ..
                } = self.info(self.selected);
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

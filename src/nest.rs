//! Read-only task viewer. Ticks count subsystem activity since boot.
#[path = "nest_host.rs"]
mod host;
use super::nest_kb::{lookup, Info, LOCAL, UNKNOWN};
use super::platform::{nest_request, nest_screen, nest_serial as print};
use crate::calc;
use core::sync::atomic::{AtomicU32, Ordering};
use host::Snapshot;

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
    hosts: Snapshot,
    list_id: u32,
    awaiting_list: bool,
}

impl Nest {
    pub const fn new() -> Self {
        Self {
            page: Page::Closed,
            selected: 0,
            hosts: Snapshot::EMPTY,
            list_id: 0,
            awaiting_list: false,
        }
    }

    pub fn open(&mut self) {
        self.page = Page::List;
        self.selected = 0;
        print("\x1b[?1049h");
        self.refresh();
        self.render();
    }

    pub fn len(&self) -> usize {
        LOCAL.len() + self.hosts.len
    }

    fn refresh(&mut self) {
        self.selected = 0;
        self.hosts.len = 0;
        self.list_id = self.list_id.wrapping_add(1);
        self.awaiting_list = true;
        nest_request("LIST", self.list_id, "");
    }

    pub fn receive(&mut self, frame: &str) {
        let (header, data) = frame.split_once('\n').unwrap_or((frame, ""));
        let Some(id) = header
            .strip_prefix("NEST_LIST ")
            .and_then(|s| s.parse::<u32>().ok())
        else {
            return;
        };
        if !self.awaiting_list || self.page == Page::Closed || self.list_id != id {
            return;
        }
        if let Some(snapshot) = Snapshot::parse(data) {
            self.awaiting_list = false;
            self.hosts = snapshot;
            self.render();
        }
    }

    pub fn source(&self) -> &'static str {
        if self.hosts.len > 0 {
            "Corvus + host"
        } else {
            "Corvus only"
        }
    }

    pub fn name(&self, index: usize) -> &str {
        if index < LOCAL.len() {
            LOCAL[index].name
        } else {
            self.hosts.get(index - LOCAL.len()).name.get()
        }
    }

    pub fn first(&self) -> usize {
        self.selected / VISIBLE * VISIBLE
    }

    pub fn info(&self, index: usize) -> &Info {
        if index < LOCAL.len() {
            &LOCAL[index]
        } else {
            lookup(self.name(index)).unwrap_or(&UNKNOWN)
        }
    }

    pub fn metric(&self, index: usize, digits: &mut [u8; 20], mut emit: impl FnMut(&str)) {
        if index >= LOCAL.len() {
            let row = self.hosts.get(index - LOCAL.len());
            emit(row.cpu.get());
            emit("% / ");
            emit(row.mem.get());
            emit("%");
            return;
        }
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
            (Page::List, Action::Refresh) => self.refresh(),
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
        print("\x1b[2J\x1b[HNEST  /  ");
        print(self.source());
        print("  /  ticks or host %CPU / %MEM\n\n");
        match self.page {
            Page::List => {
                for index in self.first()..self.len().min(self.first() + VISIBLE) {
                    let entry = self.info(index);
                    print(if index == self.selected { "> " } else { "  " });
                    print(self.name(index));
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
                    what, why, stop, ..
                } = self.info(self.selected);
                print(self.name(self.selected));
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

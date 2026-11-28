//! Read-only task viewer. Ticks count subsystem activity since boot.
#[path = "nest_host.rs"]
mod host;
use super::nest_kb::{lookup, Info, LOCAL, UNKNOWN};
use super::platform::{nest_request, nest_screen, nest_serial as print};
use crate::calc;
use core::sync::atomic::{AtomicU32, Ordering};
use host::{Snapshot, Text};

#[derive(Clone, Copy)]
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
    More,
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

struct Guess([Text<192>; 3]);

impl Guess {
    fn parse(data: &str) -> Option<Self> {
        let mut lines = data.lines();
        let mut parsed = [Text::EMPTY; 3];
        for (i, label) in ["WHAT: ", "WHY: ", "STOP: "].iter().enumerate() {
            let value = lines.next()?.strip_prefix(label)?.trim();
            if value.split_ascii_whitespace().count() > 20 {
                return None;
            }
            parsed[i] = Text::parse(value)?;
        }
        lines.next().is_none().then_some(Self(parsed))
    }
}

pub struct Nest {
    pub page: Page,
    pub selected: usize,
    hosts: Snapshot,
    list_id: u32,
    awaiting_list: bool,
    query_id: u32,
    deadline: Option<u64>,
    guess: Option<Guess>,
    more: Text<600>,
}

impl Nest {
    pub const fn new() -> Self {
        Self {
            page: Page::Closed,
            selected: 0,
            hosts: Snapshot::EMPTY,
            list_id: 0,
            awaiting_list: false,
            query_id: 0,
            deadline: None,
            guess: None,
            more: Text::EMPTY,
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
        nest_request("LIST", self.list_id, "", &[]);
    }

    pub fn receive(&mut self, frame: &str) {
        let (header, data) = frame.split_once('\n').unwrap_or((frame, ""));
        let Some((op, tag)) = header.split_once(' ') else {
            return;
        };
        let Ok(id) = tag.parse::<u32>() else {
            return;
        };
        if self.page == Page::Closed {
            return;
        }
        match op {
            "NEST_LIST" if self.awaiting_list && self.list_id == id => {
                let Some(snapshot) = Snapshot::parse(data) else {
                    return;
                };
                self.awaiting_list = false;
                self.hosts = snapshot;
            }
            "NEST_GUESS"
                if self.page == Page::Detail && self.query_id == id && self.deadline.is_some() =>
            {
                self.guess = Guess::parse(data);
                self.deadline = None;
            }
            "NEST_MORE"
                if self.page == Page::More && self.query_id == id && self.deadline.is_some() =>
            {
                self.more = Text::parse(data).unwrap_or(Text::EMPTY);
                self.deadline = None;
            }
            _ => return,
        }
        self.render();
    }

    pub fn tick(&mut self, now: u64) -> bool {
        if self.deadline.is_some_and(|end| now >= end) {
            self.deadline = None;
            self.render();
            return true;
        }
        false
    }

    fn query(&mut self, op: &str, now: u64) {
        self.query_id = self.query_id.wrapping_add(1);
        // Allow a first-time browser model download before the loopback fallback.
        let timeout = if cfg!(target_arch = "wasm32") {
            300_000
        } else {
            45_000
        };
        self.deadline = Some(now.saturating_add(timeout));
        let [what, why, stop] = self.lines();
        let source = if self.guess.is_some() { "(AI guess) " } else { "" };
        let facts = [source, "WHAT: ", what, " WHY: ", why, " STOP: ", stop];
        let context = if op == "MORE" { &facts[..] } else { &[] };
        nest_request(op, self.query_id, self.name(self.selected), context);
    }

    fn detail(&mut self, index: usize, now: u64) {
        self.selected = index;
        self.page = Page::Detail;
        self.guess = None;
        if core::ptr::eq(self.info(index), &UNKNOWN) {
            self.query("GUESS", now);
        }
    }

    pub fn lines(&self) -> [&str; 3] {
        if let Some(Guess(lines)) = &self.guess {
            [lines[0].get(), lines[1].get(), lines[2].get()]
        } else {
            let info = self.info(self.selected);
            [info.what, info.why, info.stop]
        }
    }

    pub fn attribution(&self) -> &'static str {
        if self.guess.is_some() {
            "(AI guess)"
        } else if self.deadline.is_some() {
            "Asking locally..."
        } else {
            ""
        }
    }

    pub fn more_text(&self) -> &str {
        if self.deadline.is_some() {
            "Asking dio locally..."
        } else if self.more.get().is_empty() {
            "Dio is offline."
        } else {
            self.more.get()
        }
    }

    #[cfg(target_arch = "wasm32")]
    pub fn import_snapshot(&mut self, data: &str) -> bool {
        if self.page != Page::List || data.len() > 2048 {
            return false;
        }
        let Some(snapshot) = Snapshot::parse(data) else {
            return false;
        };
        if snapshot.len == 0 {
            return false;
        }
        self.hosts = snapshot;
        self.selected = LOCAL.len();
        self.awaiting_list = false;
        self.render();
        true
    }

    #[cfg(target_arch = "wasm32")]
    pub fn pending(&self, id: u32) -> bool {
        self.query_id == id && self.deadline.is_some()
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

    pub fn info(&self, index: usize) -> &'static Info {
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
        #[cfg(target_arch = "wasm32")]
        let index = [
            Unit::Shell,
            Unit::Display,
            Unit::Pointer,
            Unit::Timer,
            Unit::Bridge,
        ][index] as usize;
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
                158..=355 if self.page == Page::Detail => Some(Action::Enter),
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

    pub fn act(&mut self, action: Action, now: u64) {
        match (self.page, action) {
            (Page::List, Action::Up) => self.selected = self.selected.saturating_sub(1),
            (Page::List, Action::Down) => self.selected = (self.selected + 1).min(self.len() - 1),
            (Page::List, Action::Open(index)) if index < self.len() => {
                self.detail(index, now);
            }
            (Page::List, Action::PreviousPage) => {
                self.selected = self.first().saturating_sub(VISIBLE)
            }
            (Page::List, Action::NextPage) => {
                self.selected = (self.first() + VISIBLE).min(self.len() - 1)
            }
            (Page::List, Action::Refresh) => self.refresh(),
            (Page::List, Action::Enter) => self.detail(self.selected, now),
            (Page::Detail, Action::Enter) => {
                self.page = Page::More;
                self.more = Text::EMPTY;
                self.query("MORE", now);
            }
            (Page::More, Action::Back) => {
                self.deadline = None;
                self.page = Page::Detail;
            }
            (Page::Detail, Action::Back) => {
                self.deadline = None;
                self.page = Page::List;
            }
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
        #[cfg(not(target_arch = "wasm32"))]
        {
            print("\x1b[2J\x1b[H");
            self.describe(print);
        }
    }

    pub fn describe(&self, mut emit: impl FnMut(&str)) {
        emit("NEST  /  ");
        emit(self.source());
        emit("  /  ticks or host %CPU / %MEM\n\n");
        match self.page {
            Page::List => {
                for index in self.first()..self.len().min(self.first() + VISIBLE) {
                    let entry = self.info(index);
                    emit(if index == self.selected { "> " } else { "  " });
                    emit(self.name(index));
                    emit("  ");
                    let mut digits = [0; 20];
                    self.metric(index, &mut digits, &mut emit);
                    emit("  ");
                    emit(entry.badge.symbol());
                    emit(" ");
                    emit(entry.badge.label());
                    emit("\n");
                }
                emit("\nUp/Down  Enter details  R refresh  Esc/q back\n");
            }
            Page::Detail => {
                let [what, why, stop] = self.lines();
                emit(self.name(self.selected));
                emit("\nWHAT  ");
                emit(what);
                emit("\nWHY   ");
                emit(why);
                emit("\nSTOP  ");
                emit(stop);
                emit("\n");
                emit(self.attribution());
                emit("\nAsk dio ⏎    Esc/q back\n");
            }
            Page::More => {
                emit(self.name(self.selected));
                emit("  /  Ask dio\n");
                emit(self.more_text());
                emit("\nEsc/q back\n");
            }
            Page::Closed => {}
        }
    }
}

//! Read-only task viewer. Ticks count subsystem activity since boot.
#[path = "nest_eggs.rs"]
pub mod eggs;
#[path = "nest_host.rs"]
mod host;
use super::nest_kb::{lookup, Info, LOCAL, UNKNOWN};
use super::platform::{nest_request, nest_screen, nest_serial as print};
use crate::calc;
use core::sync::atomic::{AtomicU32, Ordering};
use eggs::{Eggs, Scene};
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
    Escape,
    Character(u8),
    Left,
    Right,
    Up,
    Down,
    Enter,
    Back,
    Open(usize),
    PreviousPage,
    NextPage,
    Refresh,
    Sort,
    Ask,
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

pub const BANNER: &str = include_str!("nest_art/banner.txt");
const TAGLINES: &str = include_str!("nest_art/taglines.txt");
const CAPACITY: usize = LOCAL.len() + host::LIMIT;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Sort {
    Snapshot,
    Name,
    Activity,
}

pub struct Nest {
    pub page: Page,
    pub selected: usize,
    hosts: Snapshot,
    eggs: Eggs,
    order: [usize; CAPACITY],
    sort: Sort,
    seed: u32,
    tagline: &'static str,
    now: u64,
    env_poll: u64,
    clock_sample: Option<(u32, u64)>,
    pub battery: Option<u8>,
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
            eggs: Eggs::new(0, false),
            order: [0; CAPACITY],
            sort: Sort::Snapshot,
            seed: 1,
            tagline: "",
            now: 0,
            env_poll: 0,
            clock_sample: None,
            battery: None,
            list_id: 0,
            awaiting_list: false,
            query_id: 0,
            deadline: None,
            guess: None,
            more: Text::EMPTY,
        }
    }

    pub fn open(&mut self, now: u64, lantern: bool) {
        self.eggs = Eggs::new(now, lantern);
        self.now = now;
        self.battery = None;
        self.clock_sample = None;
        self.sort = Sort::Snapshot;
        self.tagline = self.pick_tagline(now);
        self.page = Page::List;
        self.selected = 0;
        print("\x1b[?1049h");
        self.refresh();
        self.render();
    }

    pub fn pick_tagline(&mut self, now: u64) -> &'static str {
        self.seed = self
            .seed
            .wrapping_add(now as u32)
            .wrapping_mul(1664525)
            .wrapping_add(1013904223);
        TAGLINES
            .lines()
            .nth(self.seed as usize % TAGLINES.lines().count())
            .unwrap_or("Caw.")
    }

    pub fn sort_button(&self) -> &'static str {
        if self.sort == Sort::Name {
            "Sort CPU"
        } else {
            "Sort A-Z"
        }
    }

    fn reorder(&mut self, keep: usize) {
        let len = self.len();
        let mut rows = [0; CAPACITY];
        for (id, slot) in rows[..len].iter_mut().enumerate() {
            *slot = id;
        }
        match self.sort {
            Sort::Snapshot => {}
            Sort::Name => rows[..len].sort_unstable_by(|&a, &b| {
                let letters = |id| self.raw_name(id).bytes().map(|b| b.to_ascii_lowercase());
                letters(a).cmp(letters(b)).then(a.cmp(&b))
            }),
            Sort::Activity => rows[..len].sort_unstable_by_key(|&id| {
                // CPU percentages and guest counters have different units.
                let guest = id < LOCAL.len();
                let activity = if guest {
                    Self::ticks(id)
                } else {
                    self.hosts
                        .get(id - LOCAL.len())
                        .cpu
                        .get()
                        .bytes()
                        .filter(u8::is_ascii_digit)
                        .fold(0, |total, b| total * 10 + u32::from(b - b'0'))
                };
                (guest, core::cmp::Reverse(activity), id)
            }),
        }
        self.selected = rows[..len].iter().position(|&id| id == keep).unwrap_or(0);
        self.order = rows;
    }

    pub fn len(&self) -> usize {
        LOCAL.len() + self.hosts.len
    }

    fn refresh(&mut self) {
        self.selected = 0;
        self.hosts.len = 0;
        self.reorder(0);
        self.list_id = self.list_id.wrapping_add(1);
        self.awaiting_list = true;
        self.env_poll = self.now.saturating_add(30_000);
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
            "NEST_ENV" if self.list_id == id => {
                let Some((seconds, percent)) = data.split_once(' ') else {
                    return;
                };
                let Ok(seconds @ 0..=86_399) = seconds.parse() else {
                    return;
                };
                let battery = match percent {
                    "-" => None,
                    number => match number.parse() {
                        Ok(n @ 0..=100) => Some(n),
                        _ => return,
                    },
                };
                let changed = self.host_minute() != Some(seconds / 60) || self.battery != battery;
                self.clock_sample = Some((seconds, self.now));
                let was_cold = self.cold();
                self.battery = battery;
                if self.cold() && !was_cold {
                    self.eggs.cold_since = Some(self.now);
                    self.sort = Sort::Activity;
                    self.reorder(self.order[self.selected]);
                    if self.page == Page::List {
                        self.selected = 0;
                    }
                } else if !self.cold() {
                    self.eggs.cold_since = None;
                }
                if !changed || self.awaiting_list {
                    return;
                }
            }
            "NEST_LIST" if self.awaiting_list && self.list_id == id => {
                let Some(snapshot) = Snapshot::parse(data) else {
                    return;
                };
                self.awaiting_list = false;
                let keep = self.order[self.selected];
                self.hosts = snapshot;
                self.reorder(keep);
                if self.cold() && self.sort == Sort::Activity && self.page == Page::List {
                    self.selected = 0;
                }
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

    pub fn host_minute(&self) -> Option<u32> {
        let (seconds, sampled_at) = self.clock_sample?;
        Some(
            (((u64::from(seconds) + self.now.saturating_sub(sampled_at) / 1000) % 86_400) / 60)
                as u32,
        )
    }

    pub fn environment(&self, mut emit: impl FnMut(&str)) {
        if let Some(minute) = self.host_minute() {
            let two_digits = |n: u32| [b'0' + (n / 10) as u8, b'0' + (n % 10) as u8];
            emit(core::str::from_utf8(&two_digits(minute / 60)).unwrap_or(""));
            emit(":");
            emit(core::str::from_utf8(&two_digits(minute % 60)).unwrap_or(""));
        }
        if let Some(percent) = self.battery {
            emit("  Battery ");
            emit(calc::format(percent.into(), &mut [0; 20]));
            emit("%");
        }
    }

    pub fn tick(&mut self, now: u64) -> bool {
        if self.page == Page::Closed {
            return false;
        }
        let minute = self.host_minute();
        let old = self.scene();
        let flash = self.cold_flash();
        self.now = now;
        if now >= self.env_poll {
            self.env_poll = now.saturating_add(30_000);
            nest_request("ENV", self.list_id, "", &[]);
        }
        if self.page == Page::List {
            self.eggs.idle(now);
        }
        let frame = self.scene();
        let text_changed =
            minute != self.host_minute() || (old.0 != frame.0 && !matches!(old.0, Scene::Blink));
        if self.deadline.is_some_and(|end| now >= end) {
            self.deadline = None;
        } else if !text_changed {
            if old != frame || flash != self.cold_flash() {
                nest_screen(self);
                return true;
            }
            return false;
        }
        self.render();
        true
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
        if op == "GUESS" {
            let host = self.hosts.get(self.order[self.selected] - LOCAL.len());
            let sample = ["CPU ", host.cpu.get(), "%, memory ", host.mem.get(), "%"];
            nest_request(op, self.query_id, host.name.get(), &sample);
            return;
        }
        let [what, why, stop] = self.lines();
        let source = if self.guess.is_some() {
            "(AI guess) "
        } else {
            ""
        };
        let facts = [source, "WHAT: ", what, " WHY: ", why, " STOP: ", stop];
        nest_request(op, self.query_id, self.name(self.selected), &facts);
    }

    fn detail(&mut self, index: usize, now: u64) {
        self.leave_effect();
        self.selected = index;
        self.page = Page::Detail;
        self.guess = None;
        if self.celebrates_vm() {
            self.eggs.play(Scene::Blink, now);
        }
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
        self.reorder(LOCAL.len());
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
        self.raw_name(self.order[index])
    }

    fn raw_name(&self, index: usize) -> &str {
        if index < LOCAL.len() {
            LOCAL[index].name
        } else {
            self.hosts.get(index - LOCAL.len()).name.get()
        }
    }

    pub fn first(&self) -> usize {
        self.selected / VISIBLE * VISIBLE
    }

    pub fn info(&self, position: usize) -> &'static Info {
        let index = self.order[position];
        if index < LOCAL.len() {
            &LOCAL[index]
        } else {
            lookup(self.raw_name(index)).unwrap_or(&UNKNOWN)
        }
    }

    pub fn metric(&self, index: usize, digits: &mut [u8; 20], mut emit: impl FnMut(&str)) {
        let index = self.order[index];
        if index >= LOCAL.len() {
            let row = self.hosts.get(index - LOCAL.len());
            emit(row.cpu.get());
            emit("% / ");
            emit(row.mem.get());
            emit("%");
            return;
        }
        emit(calc::format(Self::ticks(index) as i64, digits));
        emit(" ticks");
    }

    fn ticks(index: usize) -> u32 {
        #[cfg(target_arch = "wasm32")]
        let index = [
            Unit::Shell,
            Unit::Display,
            Unit::Pointer,
            Unit::Timer,
            Unit::Bridge,
        ][index] as usize;
        COUNTS[index].load(Ordering::Relaxed)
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
                320..=457 if self.page == Page::List => Some(Action::Sort),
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
        if self.gesture(action, now) {
            return;
        }
        let action = if matches!(action, Action::Escape) {
            Action::Back
        } else {
            action
        };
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
            (Page::List, Action::Sort) => {
                self.sort = if self.sort == Sort::Name {
                    Sort::Activity
                } else {
                    Sort::Name
                };
                self.reorder(self.order[self.selected]);
            }
            (Page::List, Action::Refresh) => self.refresh(),
            (Page::List, Action::Enter) => self.detail(self.selected, now),
            (Page::Detail, Action::Enter | Action::Ask) | (Page::List, Action::Ask) => {
                if self.page == Page::List {
                    self.guess = None;
                }
                self.leave_effect();
                self.page = Page::More;
                self.more = Text::EMPTY;
                self.query("MORE", now);
            }
            (Page::More, Action::Back) => {
                self.deadline = None;
                self.page = Page::Detail;
            }
            (Page::Detail, Action::Back) => {
                self.leave_effect();
                self.deadline = None;
                self.page = Page::List;
            }
            (Page::List, Action::Back) => {
                self.leave_effect();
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
        emit(BANNER);
        emit("NEST  /  ");
        emit(self.source());
        if self.cold() {
            emit("  THE NEST IS COLD");
        }
        emit("  /  ticks or host %CPU / %MEM  ");
        self.environment(&mut emit);
        emit("\n\n");
        match self.page {
            Page::List => {
                for index in self.first()..self.len().min(self.first() + VISIBLE) {
                    let entry = self.info(index);
                    #[cfg(not(target_arch = "wasm32"))]
                    if self.dim(index) {
                        emit("\x1b[2m");
                    } else if self.lantern() && index == self.selected {
                        emit("\x1b[93m");
                    }
                    emit(if index == self.selected { "> " } else { "  " });
                    emit(self.name(index));
                    emit("  ");
                    let mut digits = [0; 20];
                    self.metric(index, &mut digits, &mut emit);
                    emit("  ");
                    emit(entry.badge.symbol());
                    emit(" ");
                    emit(entry.badge.label());
                    let note = self.row_note(index);
                    if !note.is_empty() {
                        emit("  ");
                        emit(note);
                    }
                    #[cfg(not(target_arch = "wasm32"))]
                    if self.lantern() {
                        emit("\x1b[0m");
                    }
                    emit("\n");
                }
                match self.scene().0 {
                    Scene::Flock => {
                        for _ in 0..8 {
                            emit("(o)> ");
                        }
                        emit("\n");
                    }
                    Scene::Peck => emit("(o)>  peck, peck.\n"),
                    _ => {}
                }
                emit(self.footer());
                emit("\nUp/Down  Enter details  S sort  D ask dio  R refresh  Esc/q back\n");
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
                if self.celebrates_vm() {
                    emit(eggs::MIRROR);
                }
                emit("\n");
                emit(self.footer());
                emit("\nAsk dio ⏎    Esc/q back\n");
            }
            Page::More => {
                emit(self.name(self.selected));
                emit("  /  Ask dio\n");
                if !self.dio_intro().is_empty() {
                    emit(self.dio_intro());
                    emit("\n");
                }
                emit(self.more_text());
                emit("\n");
                emit(self.footer());
                emit("\nEsc/q back\n");
            }
            Page::Closed => {}
        }
    }
}

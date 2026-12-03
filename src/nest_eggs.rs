//! Time-bounded interactions. The event loop advances these without sleeping.
use super::{Action, Nest, Page};

pub const MIRROR: &str =
    "That's me. You're looking at the machine that runs the machine that's looking at you.";
pub const CREDITS: &str = "NEST · Corvus OS · built by Gabriel (Corvus, corvus.gent) · crows: Codex · review: Claude · philosophy: Diogenes, unpaid";
pub const DOG: &str = "U・ᴥ・U  woof. hotspot secured.";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Scene {
    Still,
    Flock,
    Blink,
    Peck,
    Credits,
}

pub(super) struct Eggs {
    pub lantern: bool,
    sequence: [u8; 10],
    questions: u8,
    questions_since: u64,
    last_input: u64,
    pecked: bool,
    scene: Scene,
    since: u64,
    pub cold_since: Option<u64>,
}

impl Eggs {
    pub const fn new(now: u64, lantern: bool) -> Self {
        Self {
            lantern,
            sequence: [0; 10],
            questions: 0,
            questions_since: 0,
            last_input: now,
            pecked: false,
            scene: Scene::Still,
            since: now,
            cold_since: None,
        }
    }

    pub fn play(&mut self, scene: Scene, now: u64) {
        self.scene = scene;
        self.since = now;
    }

    pub fn frame(&self, now: u64) -> (Scene, u8) {
        let frame = now.saturating_sub(self.since) / 100;
        let frames = match self.scene {
            Scene::Still => 0,
            Scene::Blink => 4,
            Scene::Flock => 16,
            Scene::Peck => 12,
            Scene::Credits => 18,
        };
        if frame < frames {
            (self.scene, frame as u8)
        } else {
            (Scene::Still, 0)
        }
    }

    pub fn idle(&mut self, now: u64) {
        if !self.pecked && now.saturating_sub(self.last_input) >= 60_000 {
            self.pecked = true;
            self.play(Scene::Peck, now);
        }
    }

    pub fn input(&mut self, key: Action, now: u64) -> Option<Scene> {
        self.last_input = now;
        self.pecked = false;
        self.sequence.copy_within(1.., 0);
        self.sequence[9] = match key {
            Action::Up => b'U',
            Action::Down => b'D',
            Action::Left => b'L',
            Action::Right => b'R',
            Action::Character(c @ (b'b' | b'a')) => c,
            _ => 0,
        };
        if self.sequence == *b"UUDDLRLRba" {
            return Some(Scene::Flock);
        }
        if matches!(key, Action::Character(b'?')) {
            if self.questions == 0 || now.saturating_sub(self.questions_since) > 1500 {
                self.questions = 0;
                self.questions_since = now;
            }
            self.questions += 1;
            if self.questions == 7 {
                self.questions = 0;
                return Some(Scene::Credits);
            }
        } else {
            self.questions = 0;
        }
        None
    }
}

impl Nest {
    pub fn scene(&self) -> (Scene, u8) {
        self.eggs.frame(self.now)
    }

    pub fn celebrates_vm(&self) -> bool {
        matches!(
            self.info(self.selected).name,
            "QEMULauncher" | "Virtual Machine Service"
        )
    }

    pub fn row_note(&self, index: usize) -> &'static str {
        match self.info(index).name {
            "cargo" | "rustc" => "(building me)",
            "harrie" if index == self.selected => DOG,
            _ => "",
        }
    }

    pub fn dim(&self, index: usize) -> bool {
        self.eggs.lantern && index != self.selected && self.info(index).name != "whitney"
    }

    pub fn cold(&self) -> bool {
        self.battery.is_some_and(|p| p <= 5)
    }

    pub fn cold_flash(&self) -> bool {
        self.eggs.cold_since.is_some_and(|start| {
            let elapsed = self.now.saturating_sub(start);
            elapsed < 1200 && elapsed / 200 % 2 == 1
        })
    }

    pub fn footer(&self) -> &str {
        if self.host_minute() == Some(3 * 60 + 33) {
            return "caw.";
        }
        match self.scene().0 {
            Scene::Flock => "MURDER MODE",
            Scene::Credits => CREDITS,
            _ if self.info(self.selected).name == "whitney" => {
                "Whitney doesn't sleep. Neither should you (you should)."
            }
            _ if self.cold() => "Feed the crow. Or close the top 3.",
            _ if self.eggs.lantern => "I am looking for a man.",
            _ => self.tagline,
        }
    }

    pub fn dio_intro(&self) -> &'static str {
        if self.info(self.selected).name == "kernel_task" {
            "Stand out of my light."
        } else {
            ""
        }
    }

    pub fn lantern(&self) -> bool {
        self.eggs.lantern
    }
    pub(super) fn leave_effect(&mut self) {
        self.eggs.play(Scene::Still, self.now);
    }

    pub(super) fn gesture(&mut self, action: Action, now: u64) -> bool {
        let previous = self.scene().0;
        self.now = now;
        if let Some(scene) = self.eggs.input(action, now) {
            self.page = Page::List;
            self.deadline = None;
            self.guess = None;
            self.eggs.play(scene, now);
            self.render();
            return true;
        }
        if previous == Scene::Peck
            || matches!(action, Action::Escape) && matches!(previous, Scene::Flock | Scene::Credits)
        {
            self.leave_effect();
            self.render();
            if matches!(action, Action::Escape) {
                return true;
            }
        }
        false
    }
}

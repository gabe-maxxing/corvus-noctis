//! Short explanations used by both the graphical and serial task viewers.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Badge {
    Safe,
    Careful,
    System,
}

impl Badge {
    pub fn symbol(self) -> &'static str {
        match self {
            Self::Safe => "🟢",
            Self::Careful => "🟡",
            Self::System => "🔴",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Safe => "safe to stop",
            Self::Careful => "careful",
            Self::System => "system",
        }
    }
}

pub struct Info {
    pub name: &'static str,
    pub badge: Badge,
    pub what: &'static str,
    pub why: &'static str,
    pub stop: &'static str,
}

macro_rules! entry {
    ($name:literal, $badge:ident, $what:literal, $why:literal, $stop:literal) => {
        Info {
            name: $name,
            badge: Badge::$badge,
            what: $what,
            why: $why,
            stop: $stop,
        }
    };
}

// Order matches the activity counters in nest.rs.
pub static LOCAL: &[Info] = &[
    entry!(
        "shell",
        System,
        "Reads commands and runs the Corvus dispatcher.",
        "Each submitted command counts once. Evaluation and drawing take CPU time.",
        "You would lose the command prompt."
    ),
    entry!(
        "ramfb",
        System,
        "Draws the bitmap console in guest memory.",
        "Console writes and viewer redraws update pixels. Larger draws cost more.",
        "The display would freeze. Serial debugging would still work."
    ),
    entry!(
        "tablet",
        Careful,
        "Receives absolute pointer events from the virtual tablet.",
        "Each event requires reading and recycling a virtqueue buffer.",
        "Mouse and touch controls would stop. Serial keys would still work."
    ),
    entry!(
        "uart",
        System,
        "Carries serial keyboard input, debug output and host replies.",
        "Each received byte needs a device read and dispatch.",
        "The serial prompt and host bridge would lose their connection."
    ),
    entry!(
        "timer",
        System,
        "Supplies monotonic time for deadlines and animation.",
        "Ticks count observed millisecond changes in the kernel event loop.",
        "Sleep, timeouts and scheduled screen updates would stall."
    ),
    entry!(
        "dio bridge",
        Safe,
        "Connects the guest to local host services over serial.",
        "Requests and replies cost work. Model inference runs on the host.",
        "Host answers would stop. The guest shell would keep working."
    ),
];

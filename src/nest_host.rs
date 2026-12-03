//! A snapshot fits inside one existing 2048-byte serial frame.
pub const LIMIT: usize = 15;

#[derive(Clone, Copy)]
pub struct Text<const N: usize> {
    bytes: [u8; N],
    len: usize,
}

impl<const N: usize> Text<N> {
    pub const EMPTY: Self = Self {
        bytes: [0; N],
        len: 0,
    };

    pub fn parse(value: &str) -> Option<Self> {
        if value.is_empty() || value.len() > N || !value.bytes().all(|b| (32..=126).contains(&b)) {
            return None;
        }
        let mut out = Self::EMPTY;
        out.bytes[..value.len()].copy_from_slice(value.as_bytes());
        out.len = value.len();
        Some(out)
    }

    pub fn get(&self) -> &str {
        core::str::from_utf8(&self.bytes[..self.len]).unwrap_or("")
    }
}

#[derive(Clone, Copy)]
pub struct Process {
    pub name: Text<64>,
    pub cpu: Text<7>,
    pub mem: Text<5>,
}

impl Process {
    const EMPTY: Self = Self {
        name: Text::EMPTY,
        cpu: Text::EMPTY,
        mem: Text::EMPTY,
    };

    fn parse(line: &str) -> Option<Self> {
        fn percent<const N: usize>(text: &str) -> Option<Text<N>> {
            let (whole, frac) = text.split_once('.')?;
            if whole.is_empty()
                || !whole.bytes().all(|b| b.is_ascii_digit())
                || frac.len() != 1
                || !frac.as_bytes()[0].is_ascii_digit()
            {
                return None;
            }
            Text::parse(text)
        }
        let (cpu, tail) = line.split_once(' ')?;
        let (mem, name) = tail.split_once(' ')?;
        Some(Self {
            name: Text::parse(name.trim())?,
            cpu: percent(cpu)?,
            mem: percent(mem)?,
        })
    }
}

pub struct Snapshot {
    rows: [Process; LIMIT],
    pub len: usize,
}

impl Snapshot {
    pub const EMPTY: Self = Self {
        rows: [Process::EMPTY; LIMIT],
        len: 0,
    };

    pub fn parse(text: &str) -> Option<Self> {
        let mut out = Self::EMPTY;
        for line in text.lines() {
            *out.rows.get_mut(out.len)? = Process::parse(line)?;
            out.len += 1;
        }
        Some(out)
    }

    pub fn get(&self, index: usize) -> &Process {
        &self.rows[..self.len][index]
    }
}

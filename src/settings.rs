//! Everything that survives a restart. One line of text: the original
//! `best on|off` pair first, then optional tagged fields.
use crate::game::Cause;
use std::fmt::Write;

const GRAVES: usize = 64;

/// Where an earlier solo run ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Grave {
    pub row: u16,
    pub col: u8,
    pub cause: Cause,
}

/// The most recent deaths, oldest first.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Graves {
    items: [Option<Grave>; GRAVES],
    next: u8,
}
impl Default for Graves {
    fn default() -> Self {
        Self {
            items: [None; GRAVES],
            next: 0,
        }
    }
}
impl Graves {
    pub fn iter(&self) -> impl Iterator<Item = Grave> + '_ {
        let (new, old) = self.items.split_at(self.next as usize);
        old.iter().chain(new).copied().flatten()
    }
    pub fn dig(&mut self, grave: Grave) {
        self.items[self.next as usize] = Some(grave);
        self.next = (self.next + 1) % GRAVES as u8;
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Settings {
    pub best: i32,
    pub muted: bool,
    /// Fewest foxes used to finish Nine Lives. Zero until the first delivery.
    pub fewest: u8,
    /// Most foxes run over in one shift behind the wheel.
    pub kills: u16,
    /// Lifetime losses to the river. The fish keep count.
    pub fed: u16,
    pub graves: Graves,
}

fn code(cause: Cause) -> char {
    match cause {
        Cause::Traffic => 'c',
        Cause::Train => 't',
        Cause::Water => 'w',
        Cause::Drift => 'd',
    }
}

fn grave(s: &str) -> Option<Grave> {
    let (at, cause) = s.split_at_checked(s.len().checked_sub(1)?)?;
    let (row, col) = at.split_once(':')?;
    Some(Grave {
        row: row.parse().ok()?,
        col: col.parse().ok().filter(|c| *c < 9)?,
        cause: match cause {
            "c" => Cause::Traffic,
            "t" => Cause::Train,
            "w" => Cause::Water,
            "d" => Cause::Drift,
            _ => return None,
        },
    })
}

impl Settings {
    pub fn load(s: &str) -> Self {
        let mut words = s.split_whitespace();
        let mut settings = Self {
            best: words
                .next()
                .and_then(|s| s.parse::<i32>().ok())
                .unwrap_or_default()
                .max(0),
            muted: words.next() == Some("off"),
            ..Self::default()
        };
        // Skip a damaged field without giving up on the rest.
        for word in words {
            match word.split_once('=') {
                Some(("nine", n)) => {
                    settings.fewest = n.parse().ok().filter(|n| *n <= 9).unwrap_or_default();
                }
                Some(("kills", n)) => settings.kills = n.parse().unwrap_or_default(),
                Some(("fed", n)) => settings.fed = n.parse().unwrap_or_default(),
                Some(("grave", g)) => {
                    if let Some(g) = grave(g) {
                        settings.graves.dig(g);
                    }
                }
                _ => {}
            }
        }
        settings
    }

    pub fn save(self) -> String {
        let mut s = format!("{} {}", self.best, if self.muted { "off" } else { "on" });
        for (name, value) in [
            ("nine", self.fewest.into()),
            ("kills", self.kills),
            ("fed", self.fed),
        ] {
            if value > 0 {
                let _ = write!(s, " {name}={value}");
            }
        }
        for g in self.graves.iter() {
            let _ = write!(s, " grave={}:{}{}", g.row, g.col, code(g.cause));
        }
        s.push('\n');
        s
    }

    pub(crate) fn bury(&mut self, row: i32, x: f64, cause: Cause) {
        self.graves.dig(Grave {
            row: row.clamp(0, u16::MAX.into()) as u16,
            col: x.round().clamp(0., 8.) as u8,
            cause,
        });
        if matches!(cause, Cause::Water | Cause::Drift) {
            self.fed = self.fed.saturating_add(1);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn old_files_load_and_new_fields_round_trip() {
        assert_eq!(Settings::load("27 off\n").save(), "27 off\n");
        assert_eq!(Settings::load("").save(), "0 on\n");
        let mut s = Settings::load("12 on nine=4 kills=17");
        s.bury(16, 8.5, Cause::Drift);
        s.bury(3, 2.4, Cause::Traffic);
        assert_eq!(
            s.save(),
            "12 on nine=4 kills=17 fed=1 grave=16:8d grave=3:2c\n"
        );
        assert_eq!(Settings::load(&s.save()).save(), s.save());
    }

    #[test]
    fn damaged_fields_are_skipped() {
        let s = Settings::load("5 on nine=44 fed=x grave= grave=1:9c grave=é grave=4:4t huh");
        assert_eq!((s.best, s.fewest, s.fed), (5, 0, 0));
        assert_eq!(s.graves.iter().count(), 1);
    }

    #[test]
    fn the_oldest_graves_make_room_for_new_ones() {
        let mut s = Settings::default();
        for row in 0..70 {
            s.bury(row, 4., Cause::Train);
        }
        let rows: Vec<_> = s.graves.iter().map(|g| g.row).collect();
        assert_eq!(rows, (6..70).collect::<Vec<_>>());
        assert_eq!(Settings::load(&s.save()).save(), s.save());
    }
}

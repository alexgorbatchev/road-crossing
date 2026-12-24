//! The states and motions in the glossary, by name.
use super::*;
use Direction::{Down, Left, Right, Up};
use road_crossing::{
    input::DuoStage,
    update::{Notes, Reason, Update},
};

pub type Scene = fn(Option<Film>) -> Outcome<Set>;

/// A saved best that no scene beats by accident.
const SAVED: &str = "42 on";
const SEED: u64 = 7;

fn phone() -> Set {
    Set::new(Phone, SEED, SAVED)
}
/// A run that has reached a bank.
fn at(row: i32) -> Outcome<Set> {
    let mut set = phone();
    set.run(1200)?;
    set.walk(0, row)?;
    Ok(set)
}
fn bloody_at(row: i32, saved: &str) -> Outcome<Set> {
    let mut set = Set::new(Phone, SEED, saved);
    set.bloody();
    set.run(1200)?;
    set.walk(0, row)?;
    Ok(set)
}
fn paused() -> Outcome<Set> {
    let mut set = at(2)?;
    set.pause();
    Ok(set)
}
fn offer() -> Update {
    Update {
        version: "9.9.9".into(),
        notes: Notes::parse(
            "• Logs float a little higher.\n• Trains ring twice before they arrive.",
        ),
        size: 8_000_000,
    }
}
fn checked(state: State) -> Outcome<Set> {
    let mut set = paused()?;
    set.update(state);
    Ok(set)
}
/// The update card, opened from the pause menu.
fn card(state: State) -> Outcome<Set> {
    let mut set = checked(State::Available(offer()))?;
    set.tap(set.s.layout.pause_row(3));
    set.update(state);
    Ok(set)
}
fn lost(mut set: Set, cause: Cause) -> Outcome<Set> {
    set.lose(0, cause)?;
    set.run(1600)?;
    Ok(set)
}
fn duo(mode: DuoMode) -> Outcome<Set> {
    let mut set = Set::new(Unfolded, SEED, SAVED);
    set.run(1200)?;
    set.duo(mode);
    Ok(set)
}
fn playing(mode: DuoMode) -> Outcome<Set> {
    let mut set = duo(mode)?;
    set.ready()?;
    Ok(set)
}
/// Take the wheel right after a fatal bumper.
fn driving() -> Outcome<Set> {
    let mut set = bloody_at(2, SAVED)?;
    set.lose(0, Cause::Traffic)?;
    set.run(1600)?;
    let [_, drive] = set.s.layout.report_buttons(true);
    set.tap(drive);
    set.run(600)?;
    Ok(set)
}
impl Set {
    fn press(&mut self) {
        self.touch(0, Phase::Down, 180., 560.);
    }
    fn lift(&mut self) {
        self.touch(0, Phase::Up, 180., 560.);
    }
}
/// Lose foxes until a number is left. A road with a body in it soon runs
/// empty, so each fox finds a road of its own.
fn nine_lives(left: u8) -> Outcome<Set> {
    let mut set = Set::new(Phone, SEED, SAVED);
    set.bloody();
    set.tap(set.s.layout.nine_lives());
    set.run(1200)?;
    while set.game(0).lives != Some(left) {
        while set.lose(0, Cause::Traffic).is_err() {
            set.walk(0, set.game(0).y as i32 + 1)?;
        }
        set.run(1300)?;
    }
    Ok(set)
}

pub const SCENES: &[(&str, Scene)] = &[
    ("start", |_| {
        let mut set = phone();
        set.run(2200)?;
        Ok(set)
    }),
    ("road", |_| at(5)),
    ("river", |_| {
        at(15).and_then(|mut set| {
            set.run(1000)?;
            Ok(set)
        })
    }),
    ("rails", |_| {
        let mut set = at(30)?;
        set.run(1000)?;
        set.wait_until(0, |g| g.course.lane(31).clock(g.time) > 4200)?;
        Ok(set)
    }),
    ("warning", |_| {
        let mut set = at(30)?;
        set.wait_until(0, |g| (720..760).contains(&g.course.lane(31).clock(g.time)))?;
        Ok(set)
    }),
    ("train", |_| {
        let mut set = at(30)?;
        set.wait_until(0, |g| {
            (2160..2200).contains(&g.course.lane(31).clock(g.time))
        })?;
        Ok(set)
    }),
    ("drift", |_| {
        let mut set = at(15)?;
        set.wait_for(0, Up, |g| g.y == 16. && g.mode == Mode::Play)?;
        set.hop(0, Up)?;
        set.wait_until(0, |g| g.edge != 0)?;
        set.run(200)?;
        Ok(set)
    }),
    ("level-up", |_| {
        let mut set = at(15)?;
        set.run(250)?;
        Ok(set)
    }),
    ("new-best", |_| {
        let mut set = Set::new(Phone, SEED, "4 on");
        set.walk(0, 5)?;
        Ok(set)
    }),
    ("resume", |_| {
        let mut set = at(5)?;
        set.pause();
        set.tap(set.s.layout.pause_row(0));
        set.run(1350)?;
        Ok(set)
    }),
    ("pause", |_| paused()),
    ("muted", |_| {
        let mut set = paused()?;
        set.tap(set.s.layout.pause_row(1));
        Ok(set)
    }),
    ("restart", |_| {
        let mut set = paused()?;
        let [restart, _] = set.s.layout.restart_or_exit();
        set.tap(restart);
        Ok(set)
    }),
    ("current-version", |_| checked(State::Current)),
    ("update-found", |_| checked(State::Available(offer()))),
    ("update-start", |_| {
        let mut set = phone();
        set.run(2200)?;
        set.update(State::Available(offer()));
        Ok(set)
    }),
    ("update-card", |_| card(State::Available(offer()))),
    ("update-progress", |_| {
        card(State::Downloading {
            update: offer(),
            done: 5_200_000,
        })
    }),
    ("update-permission", |_| card(State::Permission(offer()))),
    ("update-failed", |_| {
        card(State::Failed(offer(), Reason::Network))
    }),
    ("result", |_| lost(at(5)?, Cause::Traffic)),
    ("result-best", |_| {
        let mut set = Set::new(Phone, SEED, "4 on");
        set.walk(0, 5)?;
        lost(set, Cause::Traffic)
    }),
    ("hop", |film| {
        let mut set = at(2)?;
        set.run(600)?;
        set.record(film)?;
        set.run(400)?;
        set.swipe(0, Left);
        set.run(600)?;
        set.swipe(0, Down);
        set.run(600)?;
        set.swipe(0, Right);
        set.run(600)?;
        set.swipe(0, Up);
        set.run(800)?;
        Ok(set)
    }),
    ("bump", |film| {
        let mut set = at(1)?;
        for _ in 0..4 {
            set.hop(0, Left)?;
        }
        set.run(500)?;
        set.record(film)?;
        set.run(400)?;
        set.swipe(0, Left);
        set.run(600)?;
        set.swipe(0, Left);
        set.run(1000)?;
        Ok(set)
    }),
    ("stumble", |film| {
        let mut set = at(2)?;
        set.wait_before(0, Up, 400, |g| {
            g.y == 2. && g.mode == Mode::Play && g.cues.len() > 2
        })?;
        set.record(film)?;
        set.run(400)?;
        set.swipe(0, Up);
        set.run(1000)?;
        Ok(set)
    }),
    ("dip", |film| {
        let mut set = at(15)?;
        set.wait_before(0, Up, 400, |g| g.y == 16. && g.mode == Mode::Play)?;
        set.record(film)?;
        set.run(400)?;
        set.swipe(0, Up);
        set.run(1000)?;
        Ok(set)
    }),
    ("scroll", |film| {
        let mut set = at(2)?;
        let (_, wait) = crossing(set.game(0)).ok_or("no way across")?;
        set.run(wait.saturating_sub(300))?;
        set.record(film)?;
        set.run(300)?;
        for _ in 0..3 {
            set.swipe(0, Up);
            set.run(275)?;
        }
        set.run(675)?;
        Ok(set)
    }),
    ("train-passes", |film| {
        let mut set = at(30)?;
        set.wait_until(0, |g| g.course.lane(31).clock(g.time) > 6200)?;
        set.record(film)?;
        set.run(4000)?;
        Ok(set)
    }),
    ("splash", |film| {
        let mut set = at(15)?;
        set.wait_before(0, Up, 400, |g| {
            matches!(g.mode, Mode::Impact(Cause::Water, _))
        })?;
        set.record(film)?;
        set.run(400)?;
        set.swipe(0, Up);
        set.run(675)?;
        Ok(set)
    }),
    ("hit", |film| {
        let mut set = at(5)?;
        set.wait_before(0, Up, 400, |g| {
            matches!(g.mode, Mode::Impact(Cause::Traffic, _))
        })?;
        set.record(film)?;
        set.run(400)?;
        set.swipe(0, Up);
        set.run(675)?;
        Ok(set)
    }),
    ("two-players", |_| {
        let mut set = Set::new(Unfolded, SEED, SAVED);
        set.run(2200)?;
        Ok(set)
    }),
    ("choose", |_| {
        let mut set = Set::new(Unfolded, SEED, SAVED);
        set.run(1200)?;
        set.tap(set.s.layout.two_players());
        Ok(set)
    }),
    ("coop-lobby", |_| {
        let mut set = duo(DuoMode::Coop)?;
        set.poke(0);
        Ok(set)
    }),
    ("coop-countdown", |_| {
        let mut set = duo(DuoMode::Coop)?;
        set.poke(0);
        set.poke(1);
        set.run(1350)?;
        Ok(set)
    }),
    ("coop", |_| {
        let mut set = playing(DuoMode::Coop)?;
        set.walk(0, 2)?;
        set.walk(1, 1)?;
        Ok(set)
    }),
    ("coop-wait", |_| {
        let mut set = playing(DuoMode::Coop)?;
        set.walk(1, 1)?;
        // Walk ahead until the game holds the leader back.
        while set.walk(0, set.game(0).y as i32 + 1).is_ok() {}
        Ok(set)
    }),
    ("coop-hidden", |_| {
        let mut set = playing(DuoMode::Coop)?;
        let hidden = |g: &Game| {
            let mut hidden = false;
            let lane = g.course.lane(g.y as i32 - 1);
            lane.visit(g.time, g.x, g.x, |b| {
                hidden |= lane.kind == Kind::Road && b.len > 2. && (b.x - g.x).abs() < 0.5;
            });
            hidden
        };
        loop {
            set.walk(0, set.game(0).y as i32 + 1)?;
            set.walk(1, set.game(0).y as i32)?;
            if set.wait_until(0, hidden).is_ok() {
                return Ok(set);
            }
        }
    }),
    ("coop-over", |_| {
        let mut set = playing(DuoMode::Coop)?;
        set.walk(0, 2)?;
        set.walk(1, 2)?;
        set.lose(1, Cause::Traffic)?;
        set.run(1000)?;
        Ok(set)
    }),
    ("folded", |_| {
        let mut set = playing(DuoMode::Coop)?;
        set.walk(0, 2)?;
        set.walk(1, 2)?;
        set.screen = Phone;
        set.s.resize(360., 780.);
        Ok(set)
    }),
    ("race-lobby", |_| {
        let mut set = duo(DuoMode::Race)?;
        set.poke(0);
        Ok(set)
    }),
    ("race", |_| {
        let mut set = playing(DuoMode::Race)?;
        set.walk(0, 5)?;
        set.walk(1, 2)?;
        Ok(set)
    }),
    ("race-out", |_| {
        let mut set = playing(DuoMode::Race)?;
        set.walk(0, 5)?;
        set.walk(1, 2)?;
        set.lose(0, Cause::Traffic)?;
        set.run(700)?;
        Ok(set)
    }),
    ("race-over", |_| {
        let mut set = playing(DuoMode::Race)?;
        set.walk(0, 5)?;
        set.walk(1, 2)?;
        set.lose(0, Cause::Traffic)?;
        set.run(700)?;
        set.lose(1, Cause::Traffic)?;
        set.run(700)?;
        assert_eq!(set.s.duo.as_ref().unwrap().stage, DuoStage::Finished);
        Ok(set)
    }),
    ("leave-race", |_| {
        let mut set = playing(DuoMode::Race)?;
        set.walk(0, 5)?;
        set.pause();
        set.tap(set.layout().button(2));
        Ok(set)
    }),
    ("bloody-pause", |_| {
        let mut set = bloody_at(2, SAVED)?;
        set.pause();
        Ok(set)
    }),
    ("bloody-start", |_| {
        let mut set = Set::new(Phone, SEED, SAVED);
        set.bloody();
        set.run(2200)?;
        Ok(set)
    }),
    ("bandaged", |_| {
        let mut set = bloody_at(2, SAVED)?;
        for _ in 0..3 {
            set.wait_for(0, Up, |g| {
                g.y == 2. && g.mode == Mode::Play && g.cues.len() > 2
            })?;
            set.hop(0, Up)?;
            set.run(700)?;
        }
        for dir in [Down, Left, Left, Up] {
            set.hop(0, dir)?;
        }
        set.run(200)?;
        Ok(set)
    }),
    ("graves", |_| {
        bloody_at(2, "42 on fed=1 grave=3:2c grave=4:6c grave=3:5c grave=1:7c")
    }),
    ("fins", |_| {
        let mut set = bloody_at(15, "42 on fed=5 grave=16:3w grave=17:6w")?;
        // By now no log covers the wreath.
        set.run(2200)?;
        Ok(set)
    }),
    ("eye", |_| {
        let mut set = bloody_at(15, "42 on fed=9")?;
        set.run(900)?;
        Ok(set)
    }),
    ("report", |_| {
        let mut set = bloody_at(5, SAVED)?;
        set.lose(0, Cause::Traffic)?;
        set.run(1600)?;
        Ok(set)
    }),
    ("killcam", |_| {
        let mut set = bloody_at(5, SAVED)?;
        set.lose(0, Cause::Traffic)?;
        set.run(1600)?;
        let [watch, _] = set.s.layout.report_buttons(true);
        set.tap(watch);
        set.run(3500)?;
        Ok(set)
    }),
    ("gore", |film| {
        let mut set = bloody_at(5, SAVED)?;
        set.wait_before(0, Up, 400, |g| {
            matches!(g.mode, Mode::Impact(Cause::Traffic, _))
        })?;
        set.record(film)?;
        set.run(400)?;
        set.swipe(0, Up);
        set.run(1300)?;
        Ok(set)
    }),
    ("nine-switch", |_| {
        let mut set = Set::new(Phone, SEED, SAVED);
        set.bloody();
        set.tap(set.s.layout.nine_lives());
        set.run(2200)?;
        Ok(set)
    }),
    ("nine-lives", |_| {
        let mut set = nine_lives(7)?;
        set.walk(0, 2)?;
        set.run(2500)?;
        Ok(set)
    }),
    ("delivered", |_| {
        let mut set = nine_lives(7)?;
        set.walk(0, 45)?;
        Ok(set)
    }),
    ("drive", |_| {
        let mut set = driving()?;
        set.press();
        set.run(500)?;
        Ok(set)
    }),
    ("drive-later", |_| {
        let mut set = driving()?;
        while set
            .s
            .hunt
            .as_ref()
            .is_some_and(|h| h.kills < 3 && h.running())
        {
            set.press();
            set.run(900)?;
            set.lift();
            set.run(200)?;
        }
        Ok(set)
    }),
    ("shift-over", |_| {
        let mut set = driving()?;
        while set.s.hunt.as_ref().is_some_and(|h| h.running()) {
            set.press();
            set.run(900)?;
            set.lift();
            set.run(200)?;
        }
        Ok(set)
    }),
    ("fallen-partner", |_| {
        let mut set = Set::new(Unfolded, SEED, SAVED);
        set.bloody();
        set.duo(DuoMode::Coop);
        set.ready()?;
        set.walk(0, 2)?;
        set.walk(1, 2)?;
        set.lose(1, Cause::Traffic)?;
        set.run(1600)?;
        Ok(set)
    }),
    ("dragging", |_| {
        let mut set = Set::new(Unfolded, SEED, SAVED);
        set.bloody();
        set.duo(DuoMode::Coop);
        set.ready()?;
        set.walk(0, 2)?;
        set.walk(1, 2)?;
        set.lose(1, Cause::Traffic)?;
        set.run(1600)?;
        while set.game(1).x - set.game(0).x > 0.6 {
            set.hop(0, Right)?;
        }
        let safe = |g: &Game, wait| {
            let mut g = g.clone();
            g.advance(wait);
            g.command(Up);
            g.advance(900);
            g.mode == Mode::Play && g.y == 3.
        };
        let mut waits = (0..20_000).step_by(16);
        let wait = waits.find(|&wait| safe(set.game(0), wait));
        set.run(wait.ok_or("the rabbit is out of reach")?)?;
        set.hop(0, Up)?;
        Ok(set)
    }),
];

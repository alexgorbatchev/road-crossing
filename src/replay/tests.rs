use super::*;
use crate::game::Settings;
use crate::input::{Event, Phase, Session, Touch};

fn tap(s: &mut Session, x: f64, y: f64) {
    for phase in [Phase::Down, Phase::Up] {
        s.handle(Event::Touch(Touch {
            id: 0,
            phase,
            x,
            y,
            time: 0,
        }));
    }
}

/// Tap forward on an uneven beat until something ends the run.
fn finished(seed: u64) -> Session {
    let mut s = Session::new(Game::new(seed, Settings::default()));
    s.resize(400., 800.);
    s.game.bloody = true;
    let mut n = 0;
    while !matches!(s.game.mode, Mode::Result(_)) {
        if n % 23 == 0 {
            tap(&mut s, 200., 500.);
        }
        s.advance(11 + n % 13);
        n += 1;
        assert!(n < 20_000);
    }
    s
}

#[test]
fn the_replay_retraces_the_last_two_seconds_to_the_recorded_impact() {
    for seed in 0..12 {
        let s = finished(seed);
        let impact = s.game.time - BLOODY_MS;
        let mut r = s.tape().replay(&s.game).unwrap();
        assert_eq!(r.game.time, impact.saturating_sub(LEAD));
        let mut wall = 0;
        let mut last = (r.game.x, r.game.y);
        while r.game.mode == Mode::Play {
            assert!(r.advance(7));
            wall += 7;
            // A mismatched simulation would jump at the handover.
            let now = (r.game.x, r.game.y);
            assert!((now.0 - last.0).abs() < 0.1 && (now.1 - last.1).abs() < 0.1);
            last = now;
        }
        assert_eq!(last, (s.game.x, s.game.y));
        assert!(wall >= SLOWDOWN * impact.min(LEAD));
        while r.advance(16) {
            wall += 16;
        }
        assert!(wall >= SLOWDOWN * (impact.min(LEAD) + BLOODY_MS) - 16);
    }
}

#[test]
fn killcam_opens_from_the_report_and_a_tap_returns_to_it() {
    let mut s = finished(5);
    let Mode::Result(cause) = s.game.mode else {
        unreachable!()
    };
    let r = s.layout.report_buttons(cause.has_wheels())[0];
    let best = s.game.settings;
    tap(&mut s, r.0 + 5., r.1 + 5.);
    assert!(s.replay.is_some() && s.animate() && !s.can_leave());
    s.advance(900);
    tap(&mut s, 20., 700.);
    assert!(s.replay.is_none() && s.can_leave());
    assert_eq!(s.game.mode, Mode::Result(cause));
    tap(&mut s, r.0 + 5., r.1 + 5.);
    s.advance(20_000);
    assert!(s.replay.is_none());
    tap(&mut s, r.0 + 5., r.1 + 5.);
    s.handle(Event::Back);
    assert!(s.replay.is_none());
    tap(&mut s, r.0 + 5., r.1 + 5.);
    s.handle(Event::Focus(false));
    s.handle(Event::Focus(true));
    assert!(s.replay.is_none());
    assert_eq!(s.game.settings, best);
}

#[test]
fn a_long_run_keeps_only_a_few_snapshots() {
    let mut s = Session::new(Game::new(1, Settings::default()));
    s.game.bloody = true;
    for _ in 0..4000 {
        s.advance(16);
    }
    assert!(s.tape().states.len() <= 4);
}

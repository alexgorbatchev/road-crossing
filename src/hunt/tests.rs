use super::*;
use crate::input::{Event, Phase, Session, Touch};

fn crash(cause: Cause, speed: f64) -> Game {
    let mut g = Game::new(9, Settings::default());
    g.bloody = true;
    g.started = true;
    g.impact_speed = speed;
    g.time = 9000;
    g.mode = Mode::Result(cause);
    g
}

#[test]
fn only_something_with_wheels_can_be_driven() {
    for cause in [Cause::Water, Cause::Drift] {
        assert!(Hunt::after(&crash(cause, 1.), 1).is_none());
    }
    for (cause, speed) in [(Cause::Traffic, -3.), (Cause::Train, 12.)] {
        let h = Hunt::after(&crash(cause, speed), 1).unwrap();
        assert_eq!(h.direction, speed.signum());
        assert_eq!(h.train(), cause == Cause::Train);
    }
}

#[test]
fn a_parked_vehicle_hits_nobody_and_a_shift_lasts_thirty_seconds() {
    let mut h = Hunt::after(&crash(Cause::Traffic, 3.), 4).unwrap();
    let mut crossed = false;
    for _ in 0..1874 {
        h.advance(16);
        crossed |= h.foxes().any(|f| f.y > f64::from(ROW + 1));
        assert_eq!((h.kills, h.speed), (0, 0.));
    }
    assert!(h.running());
    assert!(crossed);
    h.advance(16);
    assert!(h.over());
    assert_eq!(h.left, 0);
}

/// Total hits over many shifts, with the pedal lagging behind the eye.
fn score(cause: Cause, lag: usize, policy: fn(&Hunt) -> bool) -> u32 {
    (0..SHIFTS)
        .map(|seed| {
            let mut h = Hunt::after(&crash(cause, 3.), seed).unwrap();
            let mut pedal = std::collections::VecDeque::from(vec![false; lag / 16]);
            while !h.over() {
                pedal.push_back(policy(&h));
                h.throttle = pedal.pop_front().unwrap();
                h.advance(16);
            }
            u32::from(h.kills)
        })
        .sum()
}
const SHIFTS: u64 = 24;

#[test]
fn an_ordinary_driver_hits_several_foxes_and_a_careful_one_hits_more() {
    let floored = score(Cause::Traffic, 0, |_| true);
    let tapping = score(Cause::Traffic, 0, |h| h.left % 1000 < 400);
    // Creep along, then go once a fox ahead is on the road. A quarter of a
    // second passes before the foot follows.
    let careful = score(Cause::Traffic, 250, |h| {
        h.speed < 1.5
            || h.foxes().any(|f| {
                let ahead = (f.x - h.body.x) * h.direction - h.body.len / 2.;
                f.mode == Mode::Play
                    && (f.y - f64::from(ROW)).abs() < 1.
                    && (0.0..5.).contains(&ahead)
            })
    });
    let n = SHIFTS as u32;
    assert!(floored >= 3 * n, "{floored} floored");
    assert!(tapping >= 7 * n, "{tapping} tapping");
    assert!(careful >= 7 * n, "{careful} careful");
    assert!(2 * careful > 3 * floored, "{careful} vs {floored}");
    let train = score(Cause::Train, 0, |h| h.left % 2000 < 1000);
    assert!(train >= 5 * n, "{train} by train");
}

#[test]
fn foxes_only_ever_arrive_from_below_and_never_disappear() {
    for cause in [Cause::Traffic, Cause::Train] {
        let mut h = Hunt::after(&crash(cause, 3.), 6).unwrap();
        let mut turned_back = false;
        while !h.over() {
            let before: Vec<_> = h.foxes().map(|f| (f.x, f.y)).collect();
            let kills = h.kills;
            h.throttle = h.left % 1000 < 400;
            h.advance(16);
            let after: Vec<_> = h.foxes().map(|f| (f.x, f.y)).collect();
            assert_eq!(after.len(), FOXES + usize::from(h.kills));
            for (x, y) in &before {
                assert!(
                    after.iter().any(|(u, v)| u == x && (v - y).abs() < 0.2),
                    "a fox at {x}, {y} disappeared"
                );
            }
            if h.kills == kills {
                assert!(after.iter().all(|(_, y)| *y >= 1.));
            }
            turned_back |= h
                .foxes()
                .any(|f| f.facing == Direction::Down && f.mode == Mode::Play);
        }
        assert!(h.kills > 2 && turned_back);
        // The last victims may still be in the air. The rest have settled.
        let settled = |f: &&Game| matches!(f.mode, Mode::Result(_));
        assert!(h.foxes().filter(settled).count() + 3 > usize::from(h.kills));
    }
}

#[test]
fn a_fox_that_runs_into_the_side_of_the_vehicle_is_a_hit() {
    let mut h = Hunt::after(&crash(Cause::Traffic, 3.), 2).unwrap();
    h.speed = 8.;
    h.throttle = true;
    let fox = &mut h.prey[0].game;
    fox.y = f64::from(ROW - 1);
    h.body.x = fox.x - 0.4;
    fox.command(Direction::Up);
    h.advance(120);
    assert_eq!(h.kills, 1);
}

#[test]
fn the_driving_hint_retires_after_one_real_press() {
    let mut h = Hunt::after(&crash(Cause::Traffic, 3.), 2).unwrap();
    let press = |h: &mut Hunt, ms| {
        h.throttle = true;
        h.advance(ms);
        assert!(!h.coached);
        h.throttle = false;
        h.advance(8);
        h.coached
    };
    assert!(!press(&mut h, 80));
    assert!(press(&mut h, 400));
    h.advance(5000);
    assert!(h.coached && h.speed == 0.);
    assert!(h.again(3).coached);
}

#[test]
fn the_same_seed_and_pedal_give_the_same_shift_at_any_frame_rate() {
    let run = |frame: u64| {
        let mut h = Hunt::after(&crash(Cause::Train, -12.), 3).unwrap();
        while !h.over() {
            h.throttle = (h.left / 1600).is_multiple_of(2);
            // Switch the pedal on frame boundaries both rates share.
            let mut left = 160;
            while left > 0 {
                h.advance(frame.min(left));
                left = left.saturating_sub(frame);
            }
        }
        (h.kills, h.body.x)
    };
    assert_eq!(run(8), run(16));
    assert_eq!(run(8), run(160));
}

fn touch(s: &mut Session, phase: Phase, (x, y): (f64, f64)) {
    s.handle(Event::Touch(Touch {
        id: 0,
        phase,
        x,
        y,
        time: 0,
    }));
}

#[test]
fn the_pedal_follows_the_finger_and_menus_lead_back_to_a_new_crossing() {
    let mut s = Session::new(crash(Cause::Traffic, 3.));
    s.resize(400., 800.);
    let press = |s: &mut Session, at| {
        touch(s, Phase::Down, at);
        touch(s, Phase::Up, at);
    };
    let button = |s: &Session, i| {
        let r = s.layout.button(i);
        (r.0 + 9., r.1 + 9.)
    };
    let drive = s.layout.report_buttons(true)[1];
    press(&mut s, (drive.0 + 9., drive.1 + 9.));
    let hunt = |s: &Session| s.hunt.as_ref().map(|h| (h.throttle, h.running()));
    assert_eq!(hunt(&s), Some((false, true)));
    touch(&mut s, Phase::Down, (200., 500.));
    touch(&mut s, Phase::Move, (260., 520.));
    s.advance(400);
    assert_eq!(hunt(&s), Some((true, true)));
    assert!(s.hunt.as_ref().unwrap().speed > 5.);
    touch(&mut s, Phase::Up, (260., 520.));
    assert_eq!(hunt(&s), Some((false, true)));
    touch(&mut s, Phase::Down, (200., 500.));
    s.handle(Event::Focus(false));
    s.handle(Event::Focus(true));
    assert_eq!(hunt(&s), Some((false, false)));
    assert!(!s.animate());
    let at = button(&s, 1);
    press(&mut s, at);
    assert!(s.game.settings.muted);
    let at = button(&s, 0);
    press(&mut s, at);
    assert!(s.animate());
    s.hunt.as_mut().unwrap().kills = 6;
    s.advance(60_000);
    assert!(s.hunt.as_ref().unwrap().over());
    assert_eq!(s.game.settings.kills, 6);
    let at = button(&s, 1);
    press(&mut s, at);
    let again = s.hunt.as_ref().unwrap();
    assert!(again.running() && again.kills == 0);
    assert_eq!(again.stage.settings.kills, 6);
    s.handle(Event::Back);
    let at = button(&s, 2);
    press(&mut s, at);
    assert!(s.hunt.is_none() && s.can_leave());
    assert_eq!((s.game.mode, s.game.settings.kills), (Mode::Play, 6));
}

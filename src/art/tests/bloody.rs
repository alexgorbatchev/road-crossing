//! Everything the red pause button unlocks, drawn from simulated scenes.
use super::*;
use crate::{
    game::{BLOODY_MS, Grave, Print, Role, Settings},
    input::{Event, Phase, Session, Touch},
};

const FIN: Color = 0x2b3f58;
const EYE: Color = 0xffd13b;

fn bloody(settings: Settings) -> Game {
    let mut g = Game::new(7, settings);
    g.bloody = true;
    g.started = true;
    g.time = 3000;
    g
}
fn shot(g: &Game) -> Vec<u8> {
    Renderer::default().render(g, PHONE, 360, 640)
}
fn changed(a: &[u8], b: &[u8]) -> usize {
    let (a, b) = (a.as_chunks::<4>().0, b.as_chunks::<4>().0);
    a.iter().zip(b).filter(|(a, b)| a != b).count()
}
fn session(g: Game) -> Session {
    let mode = g.mode;
    let mut s = Session::new(g);
    s.resize(412., 732.);
    s.handle(Event::Insets(39., 48.));
    s.game.mode = mode;
    s
}
fn board_of(s: &Session, w: u32, h: u32) -> Vec<u8> {
    Renderer::default().board(s, 0, w, h).to_vec()
}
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

#[test]
fn memorials_mark_visible_graves_in_bloody_solo_runs_alone() {
    let mut settings = Settings::default();
    // Three on one spot, one far beyond the horizon.
    for (row, col) in [(3, 4), (4, 2), (4, 6), (7, 5), (7, 5), (7, 5), (60, 4)] {
        settings.graves.dig(Grave {
            row,
            col,
            cause: Cause::Traffic,
        });
    }
    let clean = shot(&bloody(Settings::default()));
    let mut g = bloody(settings);
    let haunted = shot(&g);
    assert!(changed(&clean, &haunted) > 400);
    g.role = Role::Rabbit;
    let mut partner = bloody(Settings::default());
    partner.role = Role::Rabbit;
    assert!(shot(&g) == shot(&partner), "a partner saw solo graves");
    let mut normal = Game::new(7, settings);
    let mut fresh = Game::new(7, Settings::default());
    for g in [&mut normal, &mut fresh] {
        g.started = true;
        g.time = 3000;
    }
    assert!(
        shot(&normal) == shot(&fresh),
        "the normal game shows graves"
    );
}

#[test]
fn wreaths_float_where_the_river_won() {
    let scene = |settings| {
        let mut g = bloody(settings);
        g.y = 15.;
        g.score = 15;
        g.course.prepare(15);
        g
    };
    let mut settings = Settings::default();
    settings.graves.dig(Grave {
        row: 17,
        col: 3,
        cause: Cause::Water,
    });
    let mut g = scene(settings);
    let with = shot(&g);
    assert!(changed(&with, &shot(&scene(Settings::default()))) > 60);
    g.time += 700;
    assert!(changed(&with, &shot(&g)) > 60);
}

#[test]
fn a_fed_river_grows_fins_then_an_eye_that_waits_for_the_courier() {
    let scene = |fed, y: f64| {
        let mut g = bloody(Settings {
            fed,
            ..Default::default()
        });
        g.y = y;
        g.score = 15;
        g.course.prepare(15);
        shot(&g)
    };
    let fins: Vec<_> = [0, 1, 5].map(|n| pixel_count(&scene(n, 15.), FIN)).into();
    assert!(fins[0] < fins[1] && fins[1] < fins[2], "{fins:?}");
    let eyes = |fed, y| pixel_count(&scene(fed, y), EYE);
    assert_eq!(eyes(7, 15.), eyes(0, 15.));
    assert!(eyes(8, 15.) > eyes(0, 15.) + 15);
    // From four rows away nothing surfaces.
    assert_eq!(eyes(8, 12.), eyes(0, 12.));
}

#[test]
fn bodies_replace_their_debris_and_stay_for_the_next_fox() {
    let road = (3..8)
        .find(|&r| Game::new(7, Settings::default()).course.lane(r).kind == Kind::Road)
        .unwrap();
    for (row, y) in [(road, 0.), (16, 15.)] {
        let mut g = bloody(Settings::default());
        g.y = y;
        g.score = y as i32;
        g.course.prepare(g.score);
        g.lives = Some(5);
        let died = g.time;
        // Compare without the queue the body causes.
        let mut empty = g.clone();
        g.course.leave_body(row, 4., died);
        g.time = died + BLOODY_MS;
        empty.time = g.time;
        let mut renderer = Renderer::default();
        let first = renderer.frame(&g, PHONE, 360, 640).to_vec();
        assert!(changed(&first, &shot(&empty)) > 200, "no body on row {row}");
        assert!(first == shot(&g));
        g.time += 5000;
        let later = renderer.frame(&g, PHONE, 360, 640).to_vec();
        assert!(later == shot(&g), "stale body pixels on row {row}");
    }
}

#[test]
fn each_wound_costs_a_part_and_throws_it_once() {
    let mut seen: Vec<Vec<u8>> = vec![];
    for role in [Role::Solo, Role::Rabbit] {
        for wounds in 0..=3 {
            for facing in [Direction::Up, Direction::Down] {
                let mut g = bloody(Settings::default());
                g.role = role;
                g.facing = facing;
                g.wounds = wounds;
                let healed = shot(&g);
                assert!(seen.iter().all(|old| *old != healed));
                g.wounded_at = g.time - 200;
                let thrown = shot(&g);
                if wounds == 0 {
                    assert!(thrown == healed);
                } else {
                    assert!(changed(&thrown, &healed) > 60);
                    g.wounded_at = g.time - 620;
                    assert!(shot(&g) == healed, "the part never landed");
                }
                seen.push(healed);
            }
        }
    }
}

#[test]
fn a_wounded_courier_leaves_prints_pointing_where_it_went() {
    let mut frames = vec![shot(&bloody(Settings::default()))];
    for facing in [
        Direction::Up,
        Direction::Down,
        Direction::Left,
        Direction::Right,
    ] {
        let mut g = bloody(Settings::default());
        g.prints.push(Print {
            x: 6.,
            row: 1,
            facing,
        });
        let frame = shot(&g);
        assert!(frames.iter().all(|old| changed(old, &frame) > 8));
        frames.push(frame);
    }
}

#[test]
fn the_report_has_distinct_findings_and_offers_a_wheel_when_there_was_one() {
    let mut seen: Vec<Vec<u8>> = vec![];
    for (cause, speed) in [
        (Cause::Traffic, 2.5),
        (Cause::Train, -12.),
        (Cause::Water, 0.),
        (Cause::Drift, 1.),
    ] {
        for wounds in [0, 3] {
            let mut g = bloody(Settings::default());
            g.impact_speed = speed;
            g.wounds = wounds;
            g.mode = Mode::Result(cause);
            let frame = shot(&g);
            assert!(seen.iter().all(|old| *old != frame));
            // The drive button is the only other solid red on the card.
            let button = PHONE.report_buttons(true)[1];
            let (x, y) = (
                (button.0 + 8.) * 360. / 412.,
                (button.1 + 20.) * 640. / 732.,
            );
            let at = (y as usize * 360 + x as usize) * 4;
            assert_eq!(
                frame[at..at + 3] == [0x34, 0x12, 0xab],
                cause.has_wheels(),
                "{cause:?} {:?}",
                &frame[at..at + 3]
            );
            seen.push(frame);
        }
    }
}

#[test]
fn nine_lives_has_a_switch_a_counter_and_a_delivery() {
    let mut g = bloody(Settings::default());
    g.started = false;
    let off = shot(&g);
    g.toggle_nine_lives();
    let on = shot(&g);
    assert!(changed(&off, &on) > 100);
    g.started = true;
    let nine = shot(&g);
    g.lives = Some(6);
    assert!(changed(&nine, &shot(&g)) > 10);
    g.mode = Mode::Delivered;
    let first = shot(&g);
    g.settings.fewest = 3;
    assert!(changed(&first, &shot(&g)) > 10);
}

#[test]
fn the_killcam_closes_in_and_the_shift_ends_on_a_card() {
    let mut s = session(bloody(Settings::default()));
    s.game = Game::new(5, Settings::default());
    s.game.bloody = true;
    for n in 0.. {
        assert!(n < 9000, "nobody died");
        if matches!(s.game.mode, Mode::Result(_)) {
            break;
        }
        if n % 30 == 0 {
            tap(&mut s, 200., 600.);
        }
        s.advance(16);
    }
    let Mode::Result(cause) = s.game.mode else {
        unreachable!()
    };
    assert!(cause.has_wheels());
    let report = board_of(&s, 360, 640);
    let [cam, drive] = s.layout.report_buttons(true)[..] else {
        panic!("two buttons expected")
    };
    tap(&mut s, cam.0 + 4., cam.1 + 4.);
    assert!(s.replay.is_some());
    s.advance(1500);
    let early = board_of(&s, 360, 640);
    s.advance(1500);
    let late = board_of(&s, 360, 640);
    assert!(changed(&report, &early) > 100_000);
    assert!(changed(&early, &late) > 50_000);
    tap(&mut s, 200., 300.);
    assert!(board_of(&s, 360, 640) == report);

    tap(&mut s, drive.0 + 4., drive.1 + 4.);
    assert!(s.hunt.is_some());
    s.advance(500);
    let idle = board_of(&s, 360, 640);
    s.hunt.as_mut().unwrap().throttle = true;
    s.advance(400);
    let pressed = board_of(&s, 360, 640);
    assert!(changed(&idle, &pressed) > 200);
    for _ in 0..2100 {
        s.advance(16);
    }
    let over = board_of(&s, 360, 640);
    assert!(changed(&pressed, &over) > 100_000);
}

#[test]
fn a_fallen_partner_lies_in_the_road_until_hauled() {
    let mut s = Session::new(bloody(Settings::default()));
    s.resize(800., 820.);
    s.game.mode = Mode::Choose;
    let r = s.layout.button(0);
    tap(&mut s, r.0 + 5., r.1 + 5.);
    tap(&mut s, 200., 400.);
    tap(&mut s, 600., 400.);
    s.advance(3000);
    let [fox, rabbit] = &mut s.duo.as_mut().unwrap().players;
    for g in [&mut *fox, &mut *rabbit] {
        g.started = true;
        g.x = 5.;
    }
    rabbit.y = 4.;
    fox.y = 2.;
    let up = board_of(&s, 400, 410);
    s.duo.as_mut().unwrap().players[1].mode = Mode::Down(Cause::Traffic);
    let down = board_of(&s, 400, 410);
    assert!(changed(&up, &down) > 300);
    s.duo.as_mut().unwrap().players[0].hauling = true;
    assert!(changed(&down, &board_of(&s, 400, 410)) > 50);
}

#[test]
fn the_nine_lives_switch_keeps_its_proportions_on_an_unfolded_screen() {
    for (w, h) in [(360., 640.), (412., 915.), (791., 820.)] {
        let mut s = Session::new(bloody(Settings::default()));
        s.resize(w, h);
        s.handle(Event::Insets(39., 48.));
        let r = s.layout.nine_lives();
        assert!(
            r.3 >= 48. && r.3 / r.2 >= 42. / 126.,
            "{w} wide: {} by {}",
            r.2,
            r.3
        );
        assert!(r.1 >= s.layout.two_players().1 + s.layout.two_players().3);
    }
}

#[test]
fn the_driving_hint_holds_still_and_then_stays_away() {
    let mut s = session(bloody(Settings::default()));
    s.game.mode = Mode::Result(Cause::Traffic);
    s.hunt = crate::hunt::Hunt::after(&s.game, 3).map(Box::new);
    let press = |s: &mut Session, down| {
        s.hunt.as_mut().unwrap().throttle = down;
        board_of(s, 360, 640)
    };
    let hint = press(&mut s, false);
    assert!(hint == press(&mut s, true), "the hint flickers");
    s.hunt.as_mut().unwrap().coached = true;
    let plain = press(&mut s, false);
    assert!(changed(&hint, &plain) > 2000);
    assert!(plain == press(&mut s, true));
}

#[test]
fn settled_remains_stay_on_the_ground_and_look_the_same_from_the_cache() {
    for cause in [Cause::Traffic, Cause::Train] {
        let mut s = session(bloody(Settings::default()));
        s.game.mode = Mode::Result(cause);
        s.hunt = crate::hunt::Hunt::after(&s.game, 3).map(Box::new);
        let mut warm = Renderer::default();
        let clean = pixel_count(warm.board(&s, 0, 360, 640), 0xff292e);
        for i in 0..1800 {
            s.hunt.as_mut().unwrap().throttle = i % 62 < 25;
            s.advance(16);
            if i % 150 == 0 {
                let cached = warm.board(&s, 0, 360, 640).to_vec();
                assert!(cached == warm.board(&s, 0, 360, 640), "frame {i}");
                assert!(cached == board_of(&s, 360, 640), "frame {i}");
            }
        }
        assert!(s.hunt.as_ref().unwrap().kills > 2);
        assert!(pixel_count(&board_of(&s, 360, 640), 0xff292e) > clean + 500);
    }
}

#[test]
fn replacement_foxes_arrive_out_of_sight() {
    let mut s = session(bloody(Settings::default()));
    s.game.mode = Mode::Result(Cause::Traffic);
    // The tallest cover screens are about 2.4 times as high as wide.
    for (w, h) in [(360, 640), (360, 864), (400, 414)] {
        s.resize(w.into(), h.into());
        let hunt = crate::hunt::Hunt::after(&s.game, 3).unwrap();
        s.hunt = Some(Box::new(hunt));
        let row = |s: &mut Session, y| {
            s.hunt.as_mut().unwrap().line_up(y);
            board_of(s, w, h)
        };
        let first = row(&mut s, 1.);
        assert!(first == row(&mut s, 0.), "visible at {w} by {h}");
        assert!(changed(&first, &row(&mut s, 14.)) > 1000);
    }
}

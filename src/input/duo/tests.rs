mod coop;

use super::*;
use crate::{
    course::{HOP, STEP},
    game::{Cause, Direction::*, IMPACT_MS},
    input::{Event, Rect, Session},
};

fn touch(s: &mut Session, id: i32, phase: Phase, x: f64, y: f64) {
    s.handle(Event::Touch(Touch {
        id,
        phase,
        x,
        y,
        time: if phase == Phase::Up { 120 } else { 0 },
    }));
}

fn tap(s: &mut Session, x: f64, y: f64) {
    touch(s, 1, Phase::Down, x, y);
    touch(s, 1, Phase::Up, x, y);
}

fn both(s: &mut Session) {
    touch(s, 7, Phase::Down, 170., 490.);
    touch(s, 19, Phase::Additional, 625., 530.);
    touch(s, 7, Phase::Up, 170., 490.);
    touch(s, 19, Phase::Up, 625., 530.);
}

fn choose(s: &mut Session, i: usize) {
    let Rect(x, y, w, h) = s.layout.button(i);
    tap(s, x + w / 2., y + h / 2.);
}

fn lobby() -> Session {
    start(1)
}

fn start(button: usize) -> Session {
    let mut s = Session::new(Game::new(1234, Default::default()));
    s.resize(800., 820.);
    let Rect(x, y, w, h) = s.layout.two_players();
    tap(&mut s, x + w / 2., y + h / 2.);
    assert!(!s.can_leave());
    choose(&mut s, button);
    assert_eq!(pair(&s).stage, Lobby);
    s
}

fn pair(s: &Session) -> &Duo {
    s.duo.as_deref().unwrap()
}

fn running() -> Session {
    let mut s = lobby();
    both(&mut s);
    s.advance(3000);
    assert_eq!(pair(&s).stage, Running);
    s
}

#[test]
fn a_four_by_three_android_surface_survives_the_conversion_to_dp() {
    let mut s = lobby();
    // The 390 dpi emulator reports each dimension separately as an f32.
    let dp = |px: u32| f64::from(px as f32 / (390. / 160.));
    for (w, h) in [(1920, 2560), (1800, 2400), (1536, 2048)] {
        for (height, eligible) in [(h, true), (h + 1, false)] {
            for (x, y) in [(w, height), (height, w)] {
                s.resize(dp(x), dp(y));
                assert_eq!(s.split_screen(), eligible, "{x} by {y}");
            }
        }
    }
}

#[test]
fn mode_is_opt_in_before_the_first_hop_on_a_large_square_window() {
    for (w, h, available) in [
        (412., 892., false),
        (599., 630., false),
        (600., 801., false),
        (600., 800., true),
        (790., 820., true),
        (820., 790., true),
    ] {
        let mut s = Session::new(Game::new(12, Default::default()));
        s.resize(w, h);
        let Rect(x, y, width, height) = s.layout.two_players();
        assert!(x + width < s.layout.pause().0 && height >= 48. || !available);
        tap(&mut s, x + 7., y + 6.);
        assert_eq!(s.game.mode == Mode::Choose, available);
        if available {
            s.handle(Event::Back);
            assert!(s.can_leave());
            both(&mut s);
        }
        s.advance(STEP);
        assert_eq!(s.game.score, 1);
        tap(&mut s, x + 7., y + 6.);
        s.advance(STEP);
        assert!(s.duo.is_none());
        assert_eq!(s.game.score, 2);
    }
}

#[test]
fn unfolding_during_a_solo_hop_pauses_without_switching_modes() {
    let mut s = Session::new(Game::new(1234, Default::default()));
    s.resize(412., 892.);
    tap(&mut s, 200., 500.);
    s.advance(101);
    s.resize(800., 600.);
    s.handle(Event::Insets(36., 56.));
    s.advance(3000);
    assert!(s.duo.is_none());
    assert_eq!((s.game.mode, s.game.time), (Mode::Pause, 101));
    let l = s.layout;
    let card_bottom = l.menu_header().1 + 279. * l.menu_scale() + 5. * l.w / 360.;
    assert!(card_bottom <= l.h - l.bottom - 11.99);
    tap(&mut s, 400., l.pause_row(0).1 + 10.);
    s.advance(3100);
    assert_eq!((s.game.score, s.game.mode), (1, Mode::Play));
}

#[test]
fn solo_never_hands_control_to_an_additional_finger() {
    let mut s = Session::new(Game::new(1234, Default::default()));
    s.resize(412., 892.);
    touch(&mut s, 7, Phase::Down, 140., 600.);
    touch(&mut s, 25, Phase::Additional, 225., 330.);
    touch(&mut s, 7, Phase::Up, 140., 600.);
    s.advance(STEP);
    touch(&mut s, 22, Phase::Additional, 140., 600.);
    touch(&mut s, 25, Phase::Move, 120., 330.);
    touch(&mut s, 25, Phase::Up, 120., 330.);
    touch(&mut s, 22, Phase::Up, 140., 600.);
    s.advance(STEP);
    assert_eq!((s.game.x, s.game.score), (4., 1));
}

#[test]
fn each_player_must_get_ready_and_countdown_drops_early_gestures() {
    let mut s = lobby();
    s.advance(1270);
    tap(&mut s, 180., 650.);
    tap(&mut s, 190., 670.);
    assert_eq!(pair(&s).ready, [true, false]);
    s.handle(Event::Focus(false));
    s.handle(Event::Focus(true));
    assert_eq!(pair(&s).ready, [false; 2]);
    both(&mut s);
    assert_eq!(pair(&s).stage, Countdown(3000));
    for _ in 0..2 {
        s.advance(1000);
        assert_eq!(pair(&s).players[0].cues, [Cue::Count]);
        both(&mut s);
    }
    s.advance(999);
    assert_eq!(pair(&s).stage, Countdown(1));
    touch(&mut s, 27, Phase::Down, 120., 500.);
    s.advance(1);
    touch(&mut s, 22, Phase::Additional, 570., 400.);
    touch(&mut s, 27, Phase::Up, 120., 500.);
    touch(&mut s, 22, Phase::Up, 570., 400.);
    for g in &pair(&s).players {
        assert!(!g.started);
        assert_eq!(g.time, 1270);
        assert_eq!(g.cues, [Cue::Start]);
    }
    assert_eq!(s.game.time, 0);
    assert_eq!(pair(&s).stage, Running);
}

#[test]
fn fingers_keep_their_starting_half_across_the_seam_and_pointer_reindexing() {
    let mut s = running();
    touch(&mut s, 19, Phase::Down, 399., 370.);
    touch(&mut s, 7, Phase::Additional, 400., 450.);
    touch(&mut s, 19, Phase::Move, 490., 370.);
    s.advance(STEP);
    touch(&mut s, 3, Phase::Additional, 120., 370.);
    touch(&mut s, 3, Phase::Up, 120., 370.);
    touch(&mut s, 19, Phase::Up, 490., 370.);
    touch(&mut s, 7, Phase::Move, 340., 450.);
    touch(&mut s, 7, Phase::Up, 340., 450.);
    s.advance(STEP);
    let [a, b] = &pair(&s).players;
    assert_eq!((a.x, b.x, a.y, b.y), (5., 3., 0., 0.));
    touch(&mut s, 9, Phase::Down, 120., 400.);
    touch(&mut s, 5, Phase::Additional, 570., 400.);
    touch(&mut s, -1, Phase::Cancel, 0., 0.);
    touch(&mut s, 5, Phase::Up, 570., 400.);
    touch(&mut s, 9, Phase::Up, 120., 400.);
    s.advance(STEP);
    assert!(pair(&s).players.iter().all(|g| g.score == 0));
}

#[test]
fn independent_buffers_share_hazards_and_time_but_never_share_the_solo_record() {
    let mut s = running();
    both(&mut s);
    s.advance(170);
    touch(&mut s, 7, Phase::Down, 140., 600.);
    touch(&mut s, 19, Phase::Additional, 565., 330.);
    touch(&mut s, 19, Phase::Up, 675., 330.);
    touch(&mut s, 7, Phase::Up, 140., 600.);
    s.advance(700);
    let [a, b] = &pair(&s).players;
    assert_eq!((a.score, b.score, b.x), (2, 1, 5.));
    assert_eq!((a.camera(), b.camera()), (2., 1.));
    assert_eq!((a.time, b.time), (870, 870));
    for row in 0..=48 {
        assert_eq!(a.course.lane(row), b.course.lane(row));
    }
    for g in [a, b, &s.game] {
        assert_eq!(g.settings.best, 0);
        assert!(!g.cues.contains(&Cue::Best));
    }
    assert!(!s.game.started);
}

#[test]
fn either_pause_and_focus_loss_freeze_both_games_and_clear_both_buffers() {
    let mut s = running();
    for side in [0., 400.] {
        both(&mut s);
        s.advance(180);
        both(&mut s);
        tap(&mut s, side + 365., 62.);
        assert_eq!(pair(&s).stage, Paused);
        let before = pair(&s).players.each_ref().map(|g| (g.time, g.y));
        s.advance(12000);
        tap(&mut s, 600., 410.);
        s.advance(1510);
        s.handle(Event::Focus(false));
        s.advance(24000);
        s.handle(Event::Focus(true));
        assert_eq!(pair(&s).stage, Paused);
        s.handle(Event::Back);
        s.advance(3000);
        assert_eq!(before, pair(&s).players.each_ref().map(|g| (g.time, g.y)));
        s.advance(300);
        assert!(pair(&s).players.iter().all(|g| g.takeoff().is_none()));
    }
    assert!(pair(&s).players.iter().all(|g| g.score == 2));
}

#[test]
fn folding_preserves_the_race_and_only_confirmed_exit_returns_to_solo() {
    let mut s = running();
    both(&mut s);
    s.advance(84);
    s.resize(412., 892.);
    assert!(!s.animate());
    s.advance(10000);
    tap(&mut s, 206., 450.);
    assert_eq!(pair(&s).stage, Paused);
    tap(&mut s, 206., 563.);
    assert_eq!(pair(&s).stage, Confirm);
    s.handle(Event::Back);
    s.resize(800., 820.);
    assert_eq!(pair(&s).players[0].time, 84);
    tap(&mut s, 600., 470.);
    assert!(s.game.settings.muted);
    assert!(pair(&s).players.iter().all(|g| g.settings.muted));
    tap(&mut s, 600., 520.);
    tap(&mut s, 200., 470.);
    assert_eq!(pair(&s).stage, Paused);
    s.resize(412., 892.);
    s.handle(Event::Back);
    tap(&mut s, 206., 563.);
    assert!(s.duo.is_none() && s.can_leave());
    assert_eq!(s.game.settings.save(), "0 off\n");
}

fn river_race() -> Session {
    let mut s = running();
    for g in &mut s.duo.as_mut().unwrap().players {
        g.course.place_tracks(&[]);
        g.course.place_stones(2);
    }
    s
}

#[test]
fn equal_fatal_landings_are_a_draw_and_a_rematch_resets_both_sides() {
    let mut s = river_race();
    let seed = pair(&s).players[0].seed;
    for g in &mut s.duo.as_mut().unwrap().players {
        g.command(Left);
    }
    s.advance(STEP);
    both(&mut s);
    s.advance(STEP);
    both(&mut s);
    s.advance(HOP);
    assert_eq!(pair(&s).stage, Finishing);
    s.advance(IMPACT_MS);
    assert_eq!(pair(&s).stage, Finished);
    assert!(!s.animate());
    for g in &pair(&s).players {
        assert_eq!((g.mode, g.score), (Mode::Result(Cause::Water), 1));
    }
    tap(&mut s, 600., 470.);
    let r = pair(&s);
    assert_eq!(r.stage, Lobby);
    assert_eq!(r.ready, [false; 2]);
    assert!(r.players.iter().all(|g| !g.started && g.score == 0));
    let next = r.players[0].seed;
    assert_ne!(seed, next);
    assert_eq!(next, r.players[1].seed);
    tap(&mut s, 365., 70.);
    assert!(s.can_leave());
    let Rect(x, y, ..) = s.layout.two_players();
    tap(&mut s, x + 10., y + 10.);
    choose(&mut s, 1);
    assert_ne!(pair(&s).players[1].seed, next);
}

#[test]
fn a_survivor_must_beat_the_eliminated_players_score() {
    let mut s = river_race();
    s.duo.as_mut().unwrap().players[0].command(Right);
    s.advance(STEP);
    for _ in 0..2 {
        tap(&mut s, 120., 450.);
        s.advance(STEP);
    }
    s.advance(IMPACT_MS);
    let [a, b] = &pair(&s).players;
    assert_eq!(
        (a.mode, a.score, b.score),
        (Mode::Result(Cause::Water), 1, 0)
    );
    tap(&mut s, 180., 600.);
    tap(&mut s, 615., 600.);
    s.advance(STEP);
    assert_eq!(pair(&s).stage, Running);
    tap(&mut s, 615., 600.);
    s.advance(5000);
    assert_eq!(pair(&s).stage, Finished);
    assert_eq!(pair(&s).players[1].score, 2);
    tap(&mut s, 200., 525.);
    assert!(s.duo.is_none() && s.can_leave());
}

#[test]
fn an_existing_lead_ends_the_match_on_impact_even_during_a_long_frame() {
    let run = |small_steps: bool| {
        let mut s = river_race();
        s.duo.as_mut().unwrap().players[1].command(Left);
        s.advance(STEP);
        both(&mut s);
        s.advance(STEP);
        both(&mut s);
        if small_steps {
            for _ in 0..5000 {
                s.advance(1);
            }
        } else {
            s.advance(5000);
        }
        assert_eq!(pair(&s).stage, Finished);
        pair(&s)
            .players
            .each_ref()
            .map(|g| (g.time, g.score, g.mode))
    };
    let result = run(true);
    assert_eq!(result, run(false));
    assert_eq!(result[0], (2 * STEP + HOP, 2, Mode::Play));
    assert_eq!(result[1].1, 1);
    assert_eq!(result[1].2, Mode::Result(Cause::Water));
}

#[test]
fn two_players_opens_a_choice_without_committing_to_a_race() {
    let mut s = Session::new(Game::new(1234, Default::default()));
    s.resize(800., 820.);
    tap(&mut s, 580., 80.);
    assert!(!s.can_leave());
    assert!(s.duo.is_none());
    assert!(!s.animate());
    s.handle(Event::Back);
    assert!(s.can_leave());
    assert!(!s.game.started);
}

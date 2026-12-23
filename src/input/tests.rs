use super::*;
use crate::game::{Cause, Direction::*};

fn session() -> Session {
    let mut s = Session::new(Game::new(1234, Default::default()));
    s.layout.w = 400.;
    s.layout.h = 720.;
    s.handle(Event::Insets(30., 45.));
    s
}

fn point(s: &mut Session, phase: i32, x: f64, y: f64, time: u64) {
    let phase = [Phase::Down, Phase::Up, Phase::Move, Phase::Cancel][phase as usize];
    s.handle(Event::Touch(Touch {
        id: 0,
        phase,
        x,
        y,
        time,
    }))
}

fn tap(s: &mut Session, x: f64, y: f64) {
    point(s, 0, x, y, 0);
    point(s, 1, x, y, 150);
}

#[test]
fn whole_surface_including_score_is_live_except_for_the_pause_rect() {
    let mut s = session();
    let Rect(x, y, w, h) = s.layout.pause();
    assert_eq!((x, y, w, h), (340., 42., 48., 48.));
    for (x, y) in [(4., 31.), (395., 31.), (5., 670.), (395., 670.), (48., 62.)] {
        tap(&mut s, x, y);
        s.advance(200);
        assert_eq!((s.game.score, s.game.y), (1, 1.));
        s.game.retry();
    }
    tap(&mut s, x + 1., y + 1.);
    assert_eq!(s.game.mode, Mode::Pause);
    assert!(!s.animate());
    tap(&mut s, 200., 300.);
    assert!(s.animate());
}

#[test]
fn swipe_commits_at_threshold_only_once_and_keeps_its_origin() {
    let mut s = session();
    point(&mut s, 0, 316., 60., 0);
    point(&mut s, 2, 339.99, 60., 500);
    assert!(!s.game.started);
    point(&mut s, 2, 340., 60., 510);
    assert_eq!(s.game.facing, Right);
    s.advance(180);
    point(&mut s, 2, 360., 60., 690);
    point(&mut s, 1, 360., 60., 700);
    s.advance(1000);
    assert_eq!((s.game.mode, s.game.y, s.game.x), (Mode::Play, 0., 5.));
    point(&mut s, 0, 350., 60., 0);
    point(&mut s, 1, 230., 60., 70);
    s.advance(500);
    assert_eq!((s.game.mode, s.game.x), (Mode::Play, 5.));
}

#[test]
fn tap_duration_cancel_and_equal_axis_swipes() {
    let mut s = session();
    point(&mut s, 0, 50., 150., 0);
    point(&mut s, 3, 50., 150., 100);
    point(&mut s, 1, 50., 150., 120);
    point(&mut s, 0, 50., 150., 0);
    point(&mut s, 1, 50., 150., 251);
    assert!(!s.game.started);
    point(&mut s, 0, 50., 150., 0);
    point(&mut s, 1, 73., 150., 250);
    s.advance(267);
    for (dx, dy, dir) in [(18., -18., Up), (-19., 19., Down), (-26., 13., Left)] {
        point(&mut s, 0, 100., 200., 0);
        point(&mut s, 2, 100. + dx, 200. + dy, 80);
        point(&mut s, 3, 0., 0., 100);
        s.advance(267);
        assert_eq!(s.game.facing, dir);
    }
    assert_eq!((s.game.x, s.game.y, s.game.score), (3., 1., 2));
}

#[test]
fn interruption_discards_input_and_elapsed_time_including_countdown() {
    let mut s = session();
    tap(&mut s, 220., 430.);
    s.advance(100);
    point(&mut s, 0, 350., 300., 100);
    s.handle(Event::Focus(false));
    s.advance(60000);
    tap(&mut s, 200., 300.);
    s.handle(Event::Focus(true));
    point(&mut s, 1, 350., 300., 150);
    assert_eq!(
        (s.game.time, s.game.y, s.game.mode),
        (100, 0.5, Mode::Pause)
    );
    s.step_back();
    s.advance(1500);
    s.handle(Event::Focus(false));
    s.handle(Event::Focus(true));
    assert_eq!(s.game.mode, Mode::Pause);
    tap(&mut s, 200., 300.);
    s.advance(2900);
    point(&mut s, 0, 100., 100., 0);
    s.advance(150);
    point(&mut s, 1, 100., 100., 150);
    s.advance(300);
    assert_eq!((s.game.score, s.game.time), (1, 450));
}

#[test]
fn pause_sound_confirmation_and_fresh_retry() {
    let mut s = session();
    tap(&mut s, 150., 300.);
    s.advance(300);
    s.step_back();
    tap(&mut s, 200., 360.);
    assert!(s.game.settings.muted);
    tap(&mut s, 140., 420.);
    assert_eq!(s.game.mode, Mode::Confirm);
    tap(&mut s, 200., 420.);
    assert_eq!((s.game.mode, s.game.score), (Mode::Pause, 1));
    tap(&mut s, 140., 420.);
    s.step_back();
    assert_eq!(s.game.mode, Mode::Pause);
    tap(&mut s, 140., 420.);
    tap(&mut s, 200., 480.);
    assert_eq!((s.game.mode, s.game.score), (Mode::Play, 0));
    assert!(s.game.settings.muted);
    s.game.mode = Mode::Impact(Cause::Water, 500);
    point(&mut s, 0, 200., 480., 300);
    s.advance(500);
    point(&mut s, 1, 200., 480., 550);
    s.handle(Event::Focus(false));
    s.handle(Event::Focus(true));
    assert_eq!(s.game.mode, Mode::Result(Cause::Water));
    tap(&mut s, 200., 480.);
    assert_eq!((s.game.mode, s.game.settings.best), (Mode::Play, 1));
}

#[test]
fn losing_focus_mid_impact_preserves_the_loss_without_replaying_it() {
    use crate::sound::Cue;
    let mut s = session();
    tap(&mut s, 150., 300.);
    s.advance(300);
    s.game.mode = Mode::Impact(Cause::Traffic, 315);
    s.game.cues = vec![Cue::Loss(Cause::Traffic)];
    s.handle(Event::Focus(false));
    s.advance(20000);
    assert!(!s.animate());
    s.handle(Event::Focus(true));
    assert_eq!(s.game.mode, Mode::Impact(Cause::Traffic, 315));
    assert!(s.game.cues.is_empty());
    tap(&mut s, 200., 480.);
    s.advance(315);
    assert_eq!(s.game.mode, Mode::Result(Cause::Traffic));
    assert_eq!(s.game.settings.best, 1);
    assert!(s.game.cues.is_empty());
}

#[test]
fn buffered_down_swipes_return_to_the_start_without_farming_points() {
    let mut s = session();
    s.game.course.place_tracks(&[]);
    for _ in 0..6 {
        tap(&mut s, 190., 450.);
        s.advance(267);
    }
    s.advance(350);
    assert_eq!(s.game.camera(), 6.);
    for row in (0..6).rev() {
        point(&mut s, 0, 170., 100., 0);
        point(&mut s, 2, 170., 153., 60);
        point(&mut s, 1, 170., 300., 90);
        s.advance(if row == 5 { 200 } else { 267 });
        assert_eq!((s.game.y, s.game.score), (row as f64, 6));
        if row == 4 {
            assert_eq!(s.game.camera(), 6.);
            s.step_back();
            s.advance(2000);
            assert_eq!(s.game.camera(), 6.);
            s.step_back();
            s.advance(3000);
        }
    }
    s.advance(350);
    assert_eq!((s.game.camera(), s.game.settings.best), (1., 6));
    for row in 1..=7 {
        tap(&mut s, 210., 620.);
        s.advance(267);
        assert_eq!((s.game.y, s.game.score), (row as f64, row.max(6)));
    }
}

fn header_taps(s: &mut Session, count: usize) {
    let header = if s.game.mode == Mode::Pause {
        s.layout.pause_header()
    } else {
        s.layout.menu_header()
    };
    for _ in 0..count {
        tap(s, s.layout.w / 2., header.1 + header.3 / 2.);
    }
}

#[test]
fn five_paused_header_taps_toggle_only_the_current_session() {
    for width in [320., 400., 720.] {
        let mut s = session();
        s.layout.w = width;
        s.game.settings.muted = true;
        s.game.settings.best = 27;
        s.game.command(Up);
        s.advance(120);
        s.step_back();
        header_taps(&mut s, 4);
        assert!(!s.game.bloody);
        header_taps(&mut s, 1);
        assert!(s.game.bloody);
        assert_eq!(
            (s.game.mode, s.game.time, s.game.y),
            (Mode::Pause, 120, 0.6)
        );
        assert!(s.game.cues.is_empty());
        assert_eq!(s.game.settings.save(), "27 off\n");
        s.step_back();
        s.advance(3080);
        assert_eq!((s.game.score, s.game.y), (1, 1.));
        let restart_y = s.layout.button(2).1 + 5.;
        s.step_back();
        let restart = s.layout.restart_or_exit()[0];
        tap(&mut s, restart.0 + 5., restart.1 + 5.);
        header_taps(&mut s, 5);
        assert!(s.game.bloody && s.game.mode == Mode::Confirm);
        tap(&mut s, width / 2., restart_y);
        assert!(s.game.bloody && s.game.mode == Mode::Play);
        s.game.mode = Mode::Result(Cause::Drift);
        header_taps(&mut s, 5);
        tap(&mut s, width / 2., restart_y);
        assert!(s.game.bloody && s.game.mode == Mode::Play);
        assert!(!Game::new(47, s.game.settings).bloody);
        s.step_back();
        header_taps(&mut s, 5);
        assert!(!s.game.bloody);
    }
}

#[test]
fn interrupted_header_taps_never_count_toward_an_unlock() {
    for interrupt in 0..8 {
        let mut s = session();
        s.step_back();
        header_taps(&mut s, 4);
        match interrupt {
            0 => tap(&mut s, 15., 280.),
            1 => tap(&mut s, 200., 360.),
            2 => {
                s.step_back();
                s.step_back();
            }
            3 => {
                s.handle(Event::Focus(false));
                s.handle(Event::Focus(true));
            }
            4..=6 => {
                point(&mut s, 0, 200., 220., 0);
                match interrupt {
                    4 => point(&mut s, 3, 200., 220., 45),
                    5 => point(&mut s, 2, 224., 220., 45),
                    _ => point(&mut s, 1, 200., 220., 251),
                }
                point(&mut s, 1, 200., 220., 80);
            }
            _ => {
                point(&mut s, 0, 200., 251., 0);
                point(&mut s, 1, 200., 255., 80);
            }
        }
        header_taps(&mut s, 4);
        assert!(!s.game.bloody, "interruption {interrupt}");
        header_taps(&mut s, 1);
        assert!(s.game.bloody, "interruption {interrupt}");
    }
}

#[test]
fn only_the_exit_control_leaves_and_it_keeps_the_run() {
    let mut s = session();
    s.game.command(Up);
    s.advance(300);
    s.step_back();
    let [Rect(x, y, w, h), exit] = s.layout.restart_or_exit();
    // The gap between the two halves does nothing.
    tap(&mut s, x + w + 4., y + h / 2.);
    assert!(!s.take_exit() && s.game.mode == Mode::Pause);
    tap(&mut s, exit.0 + exit.2 / 2., exit.1 + exit.3 / 2.);
    assert!(s.take_exit() && !s.take_exit());
    s.handle(Event::Focus(false));
    s.handle(Event::Focus(true));
    assert_eq!((s.game.mode, s.game.score), (Mode::Pause, 1));
    tap(&mut s, x + w / 2., y + h / 2.);
    assert_eq!(s.game.mode, Mode::Confirm);
}

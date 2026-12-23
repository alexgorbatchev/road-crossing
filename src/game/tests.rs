use super::*;
use Direction::*;

fn game() -> Game {
    Game::new(7, Settings::default())
}

#[test]
fn hop_has_a_ground_track_and_a_separate_arc() {
    let mut g = game();
    g.command(Up);
    g.advance(100);
    assert_eq!((g.x, g.y, g.height(), g.score), (4., 0.5, 0.5, 0));
    g.advance(100);
    assert_eq!((g.y, g.height(), g.score, g.squash()), (1., 0., 1, 1.));
    g.advance(175);
    assert_eq!((g.camera(), g.squash()), (0.5, 0.));
    g.command(Up);
    g.advance(350);
    assert!(g.camera() > 1. && g.camera() < 2.);
    g.advance(200);
    g.command(Down);
    g.advance(350);
    assert_eq!((g.y, g.score, g.camera()), (1., 2, 2.));
}

#[test]
fn first_eligible_direction_wins_and_sounds_at_launch() {
    let mut g = game();
    g.command(Up);
    g.advance(150);
    g.command(Left);
    g.advance(30);
    g.command(Right);
    g.advance(35);
    g.command(Down);
    g.advance(51);
    assert_eq!((g.facing, g.x, g.y), (Up, 4., 1.));
    assert_eq!(g.cues, [Cue::Hop, Cue::Step, Cue::Best]);
    g.advance(1);
    assert_eq!(g.facing, Right);
    assert_eq!(g.cues.last(), Some(&Cue::Hop));
    g.advance(500);
    assert_eq!((g.x, g.y, g.score), (5., 1., 1));
}

#[test]
fn pause_clears_queue_and_preserves_partial_hop_and_recovery() {
    let mut g = game();
    g.pause();
    g.resume();
    assert_eq!(g.mode, Mode::Play);
    g.command(Up);
    g.advance(167);
    g.command(Up);
    assert_eq!(g.queued, Some(Up));
    g.advance(53);
    g.pause();
    let camera = g.camera();
    g.advance(5500);
    g.resume();
    g.command(Right);
    g.advance(2999);
    assert_eq!(
        (g.mode, g.time, g.camera()),
        (Mode::Countdown(1), 220, camera)
    );
    g.advance(1000);
    assert_eq!((g.time, g.score, g.y), (1219, 1, 1.));
    g.command(Down);
    g.advance(40);
    g.pause();
    g.advance(12000);
    assert!((g.y - 0.8).abs() < 1e-10);
    g.resume();
    g.advance(3160);
    assert_eq!((g.y, g.mode), (0., Mode::Play));
}

#[test]
fn block_before_takeoff_and_validate_the_queue_from_the_landing() {
    let mut g = game();
    g.command(Down);
    assert!(!g.started);
    assert_eq!(g.cues, [Cue::Bump]);
    for _ in 0..4 {
        g.command(Left);
        g.advance(STEP);
    }
    g.command(Right);
    g.advance(166);
    g.command(Up);
    g.advance(1);
    g.command(Left);
    g.advance(STEP);
    g.command(Left);
    g.advance(200);
    assert_eq!((g.score, g.x, g.y), (0, 0., 0.));
    assert_eq!(g.cues.last(), Some(&Cue::Bump));
}

#[test]
fn best_is_once_per_run_and_ties_do_not_announce() {
    let mut g = game();
    for dir in [Up, Up, Down, Up] {
        g.command(dir);
        g.advance(STEP);
    }
    assert_eq!(g.score, 2);
    assert_eq!(g.cues.iter().filter(|c| **c == Cue::Best).count(), 1);
    let old = g.course.lane(3).decor;
    g.settings.muted = true;
    g.retry();
    assert_ne!(old, g.course.lane(3).decor);
    assert!(!g.started);
    assert_eq!((g.initial_best, g.score), (2, 0));
    for _ in 0..2 {
        g.command(Up);
        g.advance(STEP);
    }
    assert!(!g.cues.contains(&Cue::Best));
    assert_eq!(
        Settings::load(&g.settings.save()),
        Settings {
            best: 2,
            muted: true,
            ..Settings::default()
        }
    );
    assert_eq!(Settings::load(""), Settings::default());
    assert_eq!(Settings::load("-1 on"), Settings::default());
    assert_eq!(Settings::load("broken"), Settings::default());
}

#[test]
fn swept_contact_detects_pass_through_but_not_edges_or_point_tangency() {
    let truck = (1.55, 0.65);
    let t = sweep((-2., -1.), (2., 0.), truck).unwrap();
    assert!((t - 0.35).abs() < 1e-10);
    assert_eq!(sweep((-2., 0.65), (2., 0.65), truck), None);
    assert_eq!(sweep((2., 0.), (1.55, 0.), truck), None);
    assert_eq!(sweep((1.55, 0.), (1.54, 0.), truck), Some(0.));
    assert_eq!(sweep((0., 2.), (2., 0.), (1., 1.)), None);
}

mod bloody;

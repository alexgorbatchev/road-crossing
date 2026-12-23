use super::*;
use crate::game::BLOODY_MS;

fn coop() -> Session {
    let mut s = start(0);
    assert!(!s.split_screen());
    assert_eq!(pair(&s).mode, DuoMode::Coop);
    let [fox, rabbit] = &pair(&s).players;
    assert_eq!((fox.role, fox.x), (Role::Fox, 3.));
    assert_eq!((rabbit.role, rabbit.x), (Role::Rabbit, 5.));
    assert_eq!(fox.seed, rabbit.seed);
    both(&mut s);
    s.advance(3000);
    assert_eq!(pair(&s).stage, Running);
    s
}

fn move_one(s: &mut Session, side: usize, dir: Direction) {
    let x = [397., 403.][side];
    let (dx, dy) = match dir {
        Up => (0., 0.),
        Down => (0., 60.),
        Left => (-60., 0.),
        Right => (60., 0.),
    };
    touch(s, 7, Phase::Down, x, 320.);
    touch(s, 7, Phase::Up, x + dx, 320. + dy);
    s.advance(STEP);
}

#[test]
fn choosing_solo_or_folding_cancels_without_spending_the_solo_course() {
    let mut s = Session::new(Game::new(15, Default::default()));
    s.resize(800., 820.);
    s.advance(700);
    for fold in [false, true] {
        tap(&mut s, 580., 80.);
        assert_eq!(s.game.mode, Mode::Choose);
        s.advance(1200);
        if fold {
            s.resize(410., 890.);
            s.resize(800., 820.);
        } else {
            choose(&mut s, 2);
        }
        assert!(s.can_leave());
        assert_eq!((s.game.seed, s.game.time), (15, 700));
    }
    tap(&mut s, 580., 80.);
    choose(&mut s, 0);
    s.handle(Event::Back);
    tap(&mut s, 580., 80.);
    choose(&mut s, 1);
    assert!(s.split_screen());
    assert_eq!(pair(&s).mode, DuoMode::Race);
}

#[test]
fn crossed_fingers_can_share_a_tile_and_bank_points_only_once() {
    let mut s = coop();
    touch(&mut s, 19, Phase::Down, 399., 300.);
    touch(&mut s, 7, Phase::Additional, 400., 300.);
    touch(&mut s, 7, Phase::Up, 301., 300.);
    touch(&mut s, 19, Phase::Up, 501., 300.);
    s.advance(STEP);
    assert!(pair(&s).players.iter().all(|g| g.x == 4.));
    tap(&mut s, 36., 780.);
    s.advance(STEP);
    assert_eq!(pair(&s).team_score(), 0);
    both(&mut s);
    s.advance(HOP - 1);
    assert_eq!(pair(&s).team_score(), 0);
    tap(&mut s, 690., 750.); // Only the rabbit buffers another hop.
    s.advance(1);
    assert_eq!(pair(&s).team_score(), 1);
    s.advance(STEP);
    assert_eq!(pair(&s).team_score(), 2);
    s.advance(STEP - HOP);
    move_one(&mut s, 0, Down);
    assert_eq!(pair(&s).players[0].y, 1.);
    assert_eq!(pair(&s).team_score(), 2);
    move_one(&mut s, 0, Up);
    assert_eq!(pair(&s).team_score(), 2);
    assert!(pair(&s).players.iter().all(|g| g.settings.best == 0));
    assert!(!s.game.started);
    assert_eq!(s.game.settings.best, 0);
}

#[test]
fn a_buffered_seventh_row_waits_on_grass_then_allows_catching_up() {
    let mut s = coop();
    for g in &mut s.duo.as_mut().unwrap().players {
        g.course.place_tracks(&[]);
    }
    for _ in 0..5 {
        move_one(&mut s, 1, Up);
    }
    tap(&mut s, 650., 320.);
    s.advance(180);
    tap(&mut s, 650., 320.);
    s.advance(2 * STEP);
    let rabbit = &pair(&s).players[1];
    assert_eq!(rabbit.y, 6.);
    assert!(rabbit.wait_until > rabbit.time);
    assert_eq!(rabbit.cues.last(), Some(&Cue::Bump));
    move_one(&mut s, 0, Up);
    move_one(&mut s, 1, Up);
    assert_eq!(pair(&s).players[1].y, 7.);
    assert_eq!(pair(&s).players[1].wait_until, 0);
    assert_eq!(pair(&s).team_score(), 1);
}

#[test]
fn reserve_both_ends_of_a_four_lane_crossing_before_a_player_leaves_grass() {
    for direction in [Up, Down] {
        let mut s = coop();
        for (i, g) in s.duo.as_mut().unwrap().players.iter_mut().enumerate() {
            g.course.place_tracks(&[]);
            g.x = 4.;
            g.y = if direction == Up {
                [3., 1.][i]
            } else {
                [8., 10.][i]
            };
            for row in 4..=7 {
                g.course.place_stones(row);
            }
        }
        let reverse = if direction == Up { Down } else { Up };
        let start = pair(&s).players[0].y;
        move_one(&mut s, 0, direction);
        assert_eq!(pair(&s).players[0].y, start);
        move_one(&mut s, 1, direction);
        let other = pair(&s).players[1].y;
        move_one(&mut s, 0, direction);
        assert_ne!(pair(&s).players[0].y, start);
        move_one(&mut s, 1, reverse);
        assert_eq!(pair(&s).players[1].y, other);
        // The leader can retreat from danger or cross all the way through.
        move_one(&mut s, 0, reverse);
        assert_eq!(pair(&s).players[0].y, start);
        for _ in 0..5 {
            move_one(&mut s, 0, direction);
        }
        assert_eq!((pair(&s).players[0].y - other).abs(), 6.);
        assert_eq!(pair(&s).stage, Running);
    }
}

#[test]
fn first_loss_stops_the_team_on_contact_even_in_a_long_frame() {
    for (miss, bloody, increment) in [(0, false, 1), (1, false, 800)] {
        let mut s = coop();
        let seed = pair(&s).players[0].seed;
        s.game.bloody = bloody;
        for (i, g) in s.duo.as_mut().unwrap().players.iter_mut().enumerate() {
            g.bloody = bloody;
            g.course.place_tracks(&[]);
            g.course.place_stones(2);
            if i != miss {
                g.x = 4.;
            }
        }
        both(&mut s);
        s.advance(STEP);
        both(&mut s);
        s.advance(HOP - 1);
        assert_eq!(pair(&s).stage, Running);
        let impact = IMPACT_MS;
        for _ in 0..=impact / increment {
            s.advance(increment);
        }
        assert!(!s.animate());
        let d = pair(&s);
        assert_eq!(d.stage, Finished);
        let fallen = &d.players[miss];
        let survivor = &d.players[1 - miss];
        assert_eq!(fallen.mode, Mode::Result(Cause::Water));
        assert_eq!(fallen.time, STEP + HOP + impact);
        assert_eq!((survivor.time, survivor.score), (STEP + HOP, 2));
        assert_eq!(d.team_score(), 1);
        choose(&mut s, 1);
        let d = pair(&s);
        assert_eq!((d.mode, d.stage), (DuoMode::Coop, Lobby));
        assert_ne!(d.players[0].seed, seed);
        assert_eq!(d.players[0].seed, d.players[1].seed);
        assert_eq!(d.ready, [false; 2]);
        assert!(d.players.iter().all(|p| p.score == 0 && p.bloody == bloody));
    }
}

#[test]
fn shared_pause_controls_preserve_both_hops_on_fold_and_exit_to_untouched_solo() {
    let mut s = coop();
    both(&mut s);
    s.advance(171);
    both(&mut s);
    let before = pair(&s).players.each_ref().map(|g| (g.time, g.y));
    tap(&mut s, 746., 52.);
    assert_eq!(pair(&s).stage, Paused);
    choose(&mut s, 1);
    assert!(s.game.settings.muted);
    assert!(pair(&s).players.iter().all(|p| p.settings.muted));
    choose(&mut s, 0);
    s.advance(2450);
    s.resize(412., 886.);
    s.advance(31000);
    assert_eq!(pair(&s).stage, Paused);
    assert!(!s.animate());
    s.resize(800., 820.);
    choose(&mut s, 0);
    s.advance(3000);
    assert_eq!(pair(&s).players.each_ref().map(|g| (g.time, g.y)), before);
    s.advance(2 * STEP);
    assert!(pair(&s).players.iter().all(|g| g.y == 1.));
    s.handle(Event::Focus(false));
    s.handle(Event::Focus(true));
    choose(&mut s, 2);
    assert_eq!(pair(&s).stage, Confirm);
    choose(&mut s, 1);
    assert_eq!(pair(&s).stage, Paused);
    choose(&mut s, 2);
    choose(&mut s, 2);
    assert!(s.can_leave());
    assert_eq!(
        (s.game.seed, s.game.time, s.game.settings.best),
        (1234, 0, 0)
    );
    assert!(s.game.settings.muted);
}

#[test]
fn staggered_hops_cross_generated_hazards_at_the_speed_cap_and_return_home() {
    let mut s = coop();
    move_one(&mut s, 0, Right);
    move_one(&mut s, 1, Left);
    let mut peak = 0;
    let mut row = 0;
    for step in [1, -1] {
        while if step > 0 { row < 90 } else { row > 0 } {
            let fox = &pair(&s).players[0];
            let x = fox.x as i32;
            let (at, col, goal) = fox.course.next_crossing(fox.time, x, row, step);
            for _ in 0..x.abs_diff(col) {
                let dx = if col > x { 60. } else { -60. };
                for finger in [180., 620.] {
                    touch(&mut s, 7, Phase::Down, finger, 450.);
                    touch(&mut s, 7, Phase::Up, finger + dx, 450.);
                }
                s.advance(STEP);
            }
            s.advance(at - pair(&s).players[0].time);
            // The two players use the same safe window, 140 ms apart.
            let dy = if step > 0 { 0. } else { 60. };
            for _ in 0..row.abs_diff(goal) {
                for (finger, elapsed) in [(180., 140), (620., STEP - 140)] {
                    touch(&mut s, 7, Phase::Down, finger, 450.);
                    touch(&mut s, 7, Phase::Up, finger, 450. + dy);
                    s.advance(elapsed);
                }
            }
            s.advance(140);
            row = goal;
            peak = peak.max(row);
            let d = pair(&s);
            assert_eq!(d.stage, Running, "crossing to {row}");
            assert_eq!(d.team_score(), peak);
            for g in &d.players {
                assert_eq!((g.x, g.y), (col as f64, goal as f64));
                assert_eq!(g.wait_until, 0);
                assert_eq!(g.settings.best, 0);
                assert_eq!(g.level(), 1 + peak / 15);
                assert_eq!(g.course.lane(goal), d.players[0].course.lane(goal));
            }
        }
    }
    assert!(peak >= 90);
}

/// Both on the bank before a two-row river with stones in even columns.
fn feud() -> Session {
    let mut s = coop();
    for g in &mut s.duo.as_mut().unwrap().players {
        g.bloody = true;
        g.course.place_tracks(&[]);
        g.course.place_stones(2);
    }
    s
}

#[test]
fn landing_on_a_partner_shoves_them_one_tile_along() {
    let mut s = feud();
    move_one(&mut s, 0, Right);
    assert_eq!(pair(&s).players.each_ref().map(|g| g.x), [4., 5.]);
    move_one(&mut s, 0, Right);
    s.advance(STEP);
    assert_eq!(pair(&s).players.each_ref().map(|g| g.x), [5., 6.]);
    // The rabbit gives as good as it gets.
    move_one(&mut s, 1, Left);
    s.advance(STEP);
    assert_eq!(pair(&s).players.each_ref().map(|g| g.x), [4., 5.]);
    // Without bloody mode they share the tile politely.
    for g in &mut s.duo.as_mut().unwrap().players {
        g.bloody = false;
    }
    move_one(&mut s, 0, Right);
    assert_eq!(pair(&s).players.each_ref().map(|g| g.x), [5., 5.]);
}

/// Put the pair in one column and push the rabbit off the bank.
fn drowned() -> Session {
    let mut s = feud();
    {
        let [fox, rabbit] = &mut s.duo.as_mut().unwrap().players;
        (fox.x, rabbit.x) = (3., 3.);
        rabbit.y = 1.;
    }
    move_one(&mut s, 0, Up);
    s.advance(HOP + BLOODY_MS);
    s
}

#[test]
fn a_shoved_partner_drowns_floats_and_is_revived_on_the_far_bank() {
    let mut s = drowned();
    let d = pair(&s);
    assert_eq!(d.stage, Running);
    assert_eq!(d.players[1].mode, Mode::Down(Cause::Water));
    assert_eq!((d.players[1].x, d.players[1].y), (3., 2.));
    assert_eq!(d.players[0].time, d.players[1].time);
    // Column 3 has no stone. The body is the only thing to land on.
    move_one(&mut s, 0, Up);
    let d = pair(&s);
    assert_eq!(d.players[0].mode, Mode::Play);
    assert!(d.players[0].hauling);
    let before = d.players[0].time;
    let row = (3..9)
        .find(|&r| d.players[0].course.lane(r).kind == crate::course::Kind::Bank)
        .unwrap();
    for _ in 2..row {
        // Towing doubles the beat. An early tap does nothing.
        move_one(&mut s, 0, Up);
        s.advance(STEP);
    }
    let d = pair(&s);
    assert!(d.players[0].time >= before + 2 * STEP);
    let y = f64::from(row);
    for g in &d.players {
        assert_eq!((g.mode, g.y, g.score), (Mode::Play, y, row));
        assert!(!g.hauling && g.course.wrecks().is_empty());
    }
    assert_eq!(d.team_score(), row);
    move_one(&mut s, 1, Left);
    assert_eq!(pair(&s).players[1].x, 2.);
}

#[test]
fn pausing_keeps_the_dead_dead_and_losing_both_ends_the_run() {
    let mut s = drowned();
    s.handle(Event::Back);
    s.handle(Event::Back);
    s.advance(3000);
    let d = pair(&s);
    assert_eq!(d.stage, Running);
    assert_eq!(d.players[0].mode, Mode::Play);
    assert_eq!(d.players[1].mode, Mode::Down(Cause::Water));
    s.duo.as_mut().unwrap().players[0].x = 5.;
    move_one(&mut s, 0, Up);
    assert_eq!(pair(&s).stage, Finishing);
    s.advance(BLOODY_MS);
    assert_eq!(pair(&s).stage, Finished);
}

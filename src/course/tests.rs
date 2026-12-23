use super::*;
use crate::{
    game::{Cause, Direction::*, Game, Mode, Settings},
    sound::Cue,
};

fn lane(kind: Kind, speed: f64, centers: &[f64], len: f64) -> Lane {
    Lane {
        kind,
        speed,
        bodies: centers.iter().map(|&x| Body { x, len, paint: 1 }).collect(),
        ..Lane::bank(0, 0)
    }
}

impl Course {
    // Reproduce the positions and clocks of recorded approaches regardless
    // of how often the random course now chooses a track or a river.
    pub(crate) fn place_tracks(&mut self, tracks: &[(i32, f64, u64)]) {
        for row in &mut self.rows {
            *row = Lane::bank(0, row.decor);
        }
        for &(row, speed, phase) in tracks {
            let i = (row - self.base) as usize;
            self.rows[i] = Lane {
                kind: Track,
                speed,
                phase,
                ..Lane::bank(0, 0)
            };
        }
    }

    pub(crate) fn place_stones(&mut self, row: i32) {
        self.rows[(row - self.base) as usize] = lane(Stones, 0., &[0., 2., 4., 6., 8.], 1.);
    }

    pub(crate) fn place_logs(&mut self, row: i32) {
        self.rows[(row - self.base) as usize] = lane(Logs, 0.8, &[2.6], 3.5);
    }

    pub(crate) fn place_car(&mut self, row: i32) {
        self.rows[(row - self.base) as usize] = lane(Road, 2., &[4.], 1.4);
    }
}

fn one_lane(lane: Lane) -> Game {
    let mut g = Game::new(11, Settings::default());
    g.course.rows[1] = lane;
    g
}

#[test]
fn four_tile_gap_has_exactly_373_ms_of_launch_slack() {
    assert_eq!(9. / road_speed(1, 1), 4.5);
    assert_eq!(9. / road_speed(6, 1), 2.);
    assert_eq!(min_gap(5.), 4.);
    // Leading tail reaches x=4.25 at 170 ms. Following nose reaches
    // x=3.75 at 870 ms. The player overlaps the lane from +70 to +397.
    for (start, safe) in [(99, false), (100, true), (473, true), (474, false)] {
        let mut g = one_lane(lane(Road, 5., &[4.7, -1.9], 2.6));
        g.advance(start);
        g.command(Up);
        g.advance(180);
        if start == 99 {
            // One millisecond early meets the departing truck's side.
            g.advance(STEP - 180);
            assert_eq!((g.y, g.score, g.mode), (0., 0, Mode::Play));
            assert_eq!(g.cues, [Cue::Hop, Cue::Bump, Cue::Step]);
            continue;
        }
        g.command(Up);
        g.advance(1000);
        assert_eq!(g.score == 2, safe, "launch at {start}");
        if !safe {
            assert_eq!(g.mode, Mode::Result(Cause::Traffic));
        }
    }
}

#[test]
fn jumping_into_a_side_panel_returns_to_takeoff_without_scoring() {
    for (dir, from) in [(Up, 0), (Down, 2)] {
        for speed in [-5., -1.5, 1.5, 5.] {
            for len in [1.4, 2.6] {
                for frame in [1, 7, 16, 32, 70, STEP] {
                    let mut g = one_lane(lane(Road, speed, &[4. - 0.07 * speed], len));
                    g.y = from as f64;
                    g.score = from;
                    g.settings.best = from;
                    g.command(dir);
                    while g.time < STEP && g.mode == Mode::Play {
                        g.advance(frame.min(STEP - g.time));
                    }
                    assert_eq!(g.mode, Mode::Play, "{dir:?} {speed} {len} {frame}");
                    assert_eq!((g.time, g.x, g.y, g.height()), (STEP, 4., from as f64, 0.));
                    assert_eq!((g.score, g.settings.best), (from, from));
                    assert_eq!(g.cues, [Cue::Hop, Cue::Bump, Cue::Step]);
                }
            }
        }
    }
}

#[test]
fn stumble_keeps_the_arc_and_accepts_one_buffered_move_after_pause() {
    let mut g = one_lane(lane(Road, 2., &[4.], 1.4));
    g.command(Up);
    g.advance(70);
    assert_eq!(g.cues, [Cue::Hop]);
    assert!((g.y - 0.35).abs() < 1e-10);
    g.advance(30);
    assert!(g.y > 0. && g.y < 0.35);
    assert_eq!((g.height(), g.camera()), (0.5, 0.));
    let y = g.y;
    g.pause();
    g.advance(1700);
    g.resume();
    g.advance(3000);
    assert_eq!((g.time, g.y, g.mode), (100, y, Mode::Play));
    g.advance(66);
    g.command(Up);
    g.advance(1);
    g.command(Left);
    g.command(Right);
    g.advance(33);
    assert_eq!((g.y, g.squash(), g.score), (0., 1., 0));
    g.advance(STEP - HOP);
    assert_eq!(g.facing, Left);
    assert_eq!(g.cues, [Cue::Step, Cue::Hop]);
    g.advance(HOP);
    assert_eq!((g.x, g.y, g.score), (3., 0., 0));
}

#[test]
fn a_bumper_at_the_corner_or_later_is_fatal_even_during_a_stumble() {
    for speed in [-5., 5.] {
        for ms in [70, 71, 160, 210] {
            let x = 4. - speed * (0.95 / 5. + f64::from(ms) / 1000.);
            let mut g = one_lane(lane(Road, speed, &[x], 1.4));
            g.command(Up);
            g.advance(1000);
            assert_eq!(
                (g.time, g.mode),
                (ms as u64 + 500, Mode::Result(Cause::Traffic))
            );
            assert_eq!(g.cues, [Cue::Loss(Cause::Traffic)]);
            // The same tie must resolve identically in either lane order.
            for (dir, from) in [(Up, 0), (Down, 2)] {
                let mut g = one_lane(lane(Road, speed, &[4.], 1.4));
                g.y = from as f64;
                g.course.rows[from] = lane(Road, speed, &[x], 1.4);
                g.command(dir);
                g.advance(1000);
                assert_eq!(
                    (g.time, g.mode),
                    (ms as u64 + 500, Mode::Result(Cause::Traffic))
                );
                assert_eq!(g.cues, [Cue::Loss(Cause::Traffic)]);
            }
        }
    }
}

#[test]
fn hopping_along_a_road_into_either_bumper_is_fatal() {
    for (dir, sign) in [(Left, -1.), (Right, 1.)] {
        for speed in [-1.5, 1.5] {
            let mut g = one_lane(lane(Road, speed, &[4. + 1.3 * sign], 1.4));
            g.y = 1.;
            g.command(dir);
            g.advance(HOP);
            assert!(matches!(g.mode, Mode::Impact(Cause::Traffic, _)));
            assert_eq!(g.cues, [Cue::Loss(Cause::Traffic)]);
        }
    }
}

#[test]
fn a_train_side_is_always_fatal() {
    let mut g = one_lane(lane(Track, TRAIN_SPEED, &[], 0.));
    // A train centred on the strip at takeoff still spans it at contact.
    g.course.rows[1].phase = WARNING + 875;
    g.command(Up);
    g.advance(1000);
    assert_eq!((g.time, g.mode), (560, Mode::Result(Cause::Train)));
    assert_eq!(g.cues, [Cue::Loss(Cause::Train)]);
}

#[test]
fn a_stumble_back_to_a_log_checks_support_at_the_original_fractional_position() {
    for (center, safe) in [(4.25, true), (4.7, false)] {
        let mut g = one_lane(lane(Road, 2., &[4.], 1.4));
        g.course.rows[0] = lane(Logs, 1., &[center], 1.4);
        g.x = 4.25;
        g.command(Up);
        g.advance(HOP);
        assert_eq!((g.x, g.y, g.score), (4.25, 0., 0));
        assert_eq!(g.water_landing().is_some(), safe);
        if safe {
            assert_eq!(g.cues, [Cue::Hop, Cue::Bump, Cue::Wood]);
            g.advance(50);
            assert!((g.x - 4.3).abs() < 1e-10);
        } else {
            assert_eq!(g.mode, Mode::Impact(Cause::Water, 500));
        }
    }
}

#[test]
fn a_recovery_hit_keeps_the_point_cancels_the_move_and_plays_one_impact() {
    let mut g = one_lane(lane(Road, 5., &[1.325], 2.6));
    g.command(Up);
    g.advance(HOP);
    assert_eq!(g.score, 1);
    g.command(Up);
    g.advance(40);
    assert!(matches!(g.mode, Mode::Impact(Cause::Traffic, _)));
    let t = g.time;
    g.advance(200);
    assert_eq!(g.time, t + 200);
    g.command(Up);
    g.advance(500);
    let result = g.time;
    g.advance(5000);
    assert_eq!(
        (g.time, g.mode, g.score),
        (result, Mode::Result(Cause::Traffic), 1)
    );
    assert_eq!(g.cues, [Cue::Loss(Cause::Traffic)]);
}

#[test]
fn collision_time_is_independent_of_frame_boundaries() {
    // The approaching truck becomes tangent at exactly 225 ms. It passes
    // all the way through before the slowest observation at 1 second.
    for frame in [1, 5, 16, 17, 23, 32, 50, 1000] {
        let mut g = one_lane(lane(Road, 5., &[1.325], 2.6));
        g.command(Up);
        for _ in (0..1000).step_by(frame) {
            g.advance(frame as u64);
        }
        assert_eq!(g.mode, Mode::Result(Cause::Traffic));
        assert_eq!((g.time, g.score), (725, 1), "frame = {frame} ms");
    }
}

#[test]
fn only_scenery_and_the_start_block_the_return_trip() {
    let mut g = Game::new(21, Settings::default());
    g.course.rows[3] = Lane::bank(1 << 5, 8);
    for _ in 0..3 {
        g.command(Up);
        g.advance(STEP);
    }
    g.command(Right);
    g.advance(STEP);
    assert_eq!((g.x, g.y, g.cues.last()), (4., 3., Some(&Cue::Bump)));
    for _ in 0..3 {
        g.command(Down);
        g.advance(STEP);
    }
    assert_eq!((g.y, g.score, g.settings.best), (0., 3, 3));
    assert_eq!(g.cues.last(), Some(&Cue::Step));
    g.command(Down);
    assert_eq!(g.y, 0.);
    assert_eq!(g.cues.last(), Some(&Cue::Bump));
}

#[test]
fn log_margin_is_inclusive_and_support_is_checked_only_at_landing() {
    for (center, safe) in [(2.9, true), (2.89999, false), (4.7, true), (4.70001, false)] {
        let mut g = one_lane(lane(Logs, 1., &[center], 2.));
        g.command(Up);
        g.advance(199);
        assert_eq!(g.mode, Mode::Play);
        assert!(g.water_landing().is_none());
        g.advance(1);
        assert_eq!(g.water_landing().is_some(), safe);
        if safe {
            assert_eq!(g.score, 1);
            assert!(g.cues.contains(&Cue::Wood));
        } else {
            assert_eq!((g.score, g.mode), (0, Mode::Impact(Cause::Water, 500)));
        }
    }
}

#[test]
fn current_stops_at_takeoff_and_half_column_ties_round_down() {
    for frame in [1, 7, 33, 500] {
        let mut g = one_lane(lane(Logs, 1., &[3.8], 4.));
        g.command(Up);
        while g.time < 600 {
            g.advance(frame.min(600 - g.time));
        }
        assert!((g.x - 4.4).abs() < 1e-10);
        g.command(Left);
        g.advance(200);
        assert!((g.x - 3.4).abs() < 1e-10);
        g.advance(100);
        g.command(Up);
        g.advance(200);
        assert_eq!((g.x, g.y), (3., 2.));
    }
}

#[test]
fn drift_warning_rearms_and_outside_edge_is_fatal_in_either_direction() {
    for s in [-1., 1.] {
        let mut g = one_lane(lane(Logs, s, &[4.], 4.));
        g.command(Up);
        g.advance(3800);
        assert_eq!(g.edge, s as i32);
        g.command(if s > 0. { Right } else { Left });
        assert_eq!(g.cues.last(), Some(&Cue::Bump));
        g.command(if s > 0. { Left } else { Right });
        g.advance(HOP);
        assert_eq!(g.edge, 0);
        g.advance(1900);
        assert_eq!(g.cues.iter().filter(|c| **c == Cue::Tick).count(), 2);
        assert_eq!(g.mode, Mode::Play);
        assert!((g.x - (4. + s * 4.5)).abs() < 1e-10);
        g.advance(1);
        assert!(matches!(g.mode, Mode::Impact(Cause::Drift, _)));
    }
}

#[test]
fn pause_freezes_warning_and_train_contact_precedes_landing() {
    for s in [-1., 1.] {
        let mut track = lane(Track, s * TRAIN_SPEED, &[], 0.);
        track.phase = PERIOD - 10;
        assert_eq!(track.train_x(WARNING + 10), 4. - s * 10.5);
        assert_eq!(track.train_x(CLEAR + 10), 4. + s * 10.5);
        const { assert!(PERIOD - CLEAR >= 3000) }
        let mut g = one_lane(track);
        g.started = true;
        g.advance(10);
        assert_eq!(g.cues, [Cue::Bell]);
        g.advance(499);
        assert_eq!(g.cues.len(), 1);
        g.advance(1);
        assert_eq!(g.cues, [Cue::Bell, Cue::Bell]);
        g.advance(250);
        g.pause();
        g.advance(7000);
        g.resume();
        g.advance(3000);
        assert_eq!(g.course.lane(1).clock(g.time), 750);
        assert!(g.cues.is_empty());
        g.advance(950);
        g.command(Up);
        g.advance(200);
        assert_eq!(g.score, 0);
        assert!(matches!(g.mode, Mode::Impact(Cause::Train, _)));
    }
}

#[test]
fn boundaries_do_not_reannounce_or_change_visible_speeds() {
    let mut g = Game::new(13, Settings::default());
    g.y = 14.;
    g.score = 14;
    g.course.rows[14] = Lane::bank(0, 0);
    let speed = g.course.lane(16).speed;
    for dir in [Up, Down, Up] {
        g.command(dir);
        g.advance(STEP);
        assert_eq!((g.level(), g.settings.best, g.level_until), (2, 15, 1150));
        assert_eq!(g.course.lane(16).speed, speed);
    }
    g.course.rows[13] = Lane::bank(0, 0);
    g.course.rows[12] = Lane::bank(0, 0);
    for _ in 0..3 {
        g.command(Down);
        g.advance(STEP);
    }
    assert_eq!((g.y, g.score, g.level()), (12., 15, 2));
    assert_eq!(g.cues.last(), Some(&Cue::Step));
    g.course.rows[12].blocks = 1 << 3;
    g.command(Left);
    assert_eq!((g.x, g.y), (4., 12.));
    assert_eq!(g.cues.last(), Some(&Cue::Bump));
}

#[test]
fn generated_lanes_keep_gap_bounds_across_recycling() {
    let mut rng = Random(100);
    let mut counts = [0; 3];
    for level in 1..=9 {
        for _ in 0..120 {
            for kind in [Road, Logs] {
                if level == 1 && kind == Logs {
                    continue;
                }
                let l = Lane::generate(kind, level, &mut rng);
                let speed = l.speed.abs();
                let (min, max) = if kind == Road {
                    let class = (0..3).find(|&i| speed == road_speed(level, i)).unwrap();
                    counts[class as usize] += 1;
                    (min_gap(speed), min_gap(speed) + 1.5)
                } else {
                    let slow = 0.2 * (1 + level.min(6)) as f64;
                    assert!((slow - 1e-9..=slow + 0.4 + 1e-9).contains(&speed));
                    (1., 2.)
                };
                let mut bodies = vec![];
                l.visit(6111, -5., 15., |b| bodies.push(b));
                bodies.sort_by(|a, b| a.x.total_cmp(&b.x));
                assert!(bodies.len() >= 2);
                for b in &bodies {
                    if kind == Logs {
                        assert!((2. - 1e-9..=4. + 1e-9).contains(&b.len))
                    } else {
                        assert!(b.len == 1.4 || b.len == 2.6)
                    }
                }
                for pair in bodies.windows(2) {
                    let gap = pair[1].x - pair[0].x - (pair[1].len + pair[0].len) * 0.5;
                    assert!((min - 1e-9..=max + 1e-9).contains(&gap));
                }
            }
        }
    }
    for count in counts {
        assert!((300..430).contains(&count));
    }
    for level in 6..=9 {
        assert_eq!(road_speed(level, 2), 5.);
    }
}

#[test]
fn unreachable_exit_or_isolated_start_invalidates_a_group() {
    let stones = lane(Stones, 0., &[8.], 1.);
    let open = Lane::bank(0, 0);
    let wall = Lane::bank(1 << 4, 0);
    let closed = Lane::bank(1 << 8, 0);
    let group = [stones];
    assert!(!valid_group(&group, &wall, &open));
    assert!(!valid_group(&group, &open, &closed));
    assert!(valid_group(&group, &open, &open));
}

// Exercise both endpoints and the midpoint of certified windows with the
// actual game, including recovery, support drift and moving collisions.
fn crossing(approach: &Lane, exit: &Lane, group: &[Lane], x: i32, start: u64) -> (u64, i32) {
    (0..9)
        .filter_map(|col| {
            if (x.min(col)..=x.max(col)).any(|i| approach.blocked(i)) || exit.blocked(col) {
                return None;
            }
            let ready = start + x.abs_diff(col) as u64 * STEP;
            let t =
                (ready..=ready + PERIOD).find(|t| t % 25 == 0 && window(group, col as f64, *t))?;
            Some((t, col))
        })
        .min()
        .expect("route from this bank")
}

impl Course {
    pub(crate) fn next_crossing(&self, start: u64, x: i32, row: i32, step: i32) -> (u64, i32, i32) {
        let group: Vec<_> = (1..)
            .map(|i| self.lane(row + step * i))
            .take_while(|l| l.kind != Bank)
            .cloned()
            .collect();
        let goal = row + step * (1 + group.len() as i32);
        let (time, col) = crossing(self.lane(row), self.lane(goal), &group, x, start);
        (time, col, goal)
    }
}

#[test]
fn generated_routes_play_through_the_cap_and_back_to_the_start() {
    for (seed, offset) in [(10, 0), (15, 150), (91, 300), (70, 0), (67, 300)] {
        let mut g = Game::new(seed, Settings::default());
        g.advance(seed * 93);
        for direction in [Up, Down] {
            let peak = g.score;
            let step = if direction == Up { 1 } else { -1 };
            while if step > 0 { g.y < 100. } else { g.y > 0. } {
                let row = g.y as i32;
                let x = g.x as i32;
                let start = g.time;
                let approach = g.course.lane(row);
                let group: Vec<_> = (1..)
                    .map(|i| g.course.lane(row + step * i))
                    .take_while(|l| l.kind != Bank)
                    .cloned()
                    .collect();
                let goal = row + step * (1 + group.len() as i32);
                let exit = g.course.lane(goal);
                assert!(goal <= (row / 15 + 1) * 15);
                if row % 15 == 0 {
                    assert_eq!(approach.blocks, 0);
                }
                if step > 0 {
                    match row {
                        0 | 1 => assert!(group.is_empty()),
                        15 => assert_eq!((group[0].kind, group[1].kind), (Logs, Stones)),
                        30 => assert_eq!((group[0].kind, group.len(), exit.blocks), (Track, 1, 0)),
                        _ => {}
                    }
                    assert!(group.len() <= [0, 2, 2, 3, 3, 4, 4][g.level().min(6) as usize]);
                }
                assert!(valid_group(&group, approach, exit));
                let (t, dest) = crossing(approach, exit, &group, x, start);
                for _ in 0..x.abs_diff(dest) {
                    g.command(if dest < x { Left } else { Right });
                    g.advance(STEP);
                }
                g.advance(t - g.time + offset);
                for _ in 0..row.abs_diff(goal) {
                    g.command(direction);
                    g.advance(STEP);
                }
                assert!(g.time - start <= 8000, "seed {seed} row {row}");
                assert_eq!((g.mode, g.y, g.x), (Mode::Play, goal as f64, dest as f64));
                assert_eq!((g.score, g.settings.best), (peak.max(goal), peak.max(goal)));
                assert_eq!(g.level(), 1 + peak.max(goal) / 15);
                assert!(g.course.rows.len() < 90);
                assert!((g.camera() - g.y).abs() < 2.1);
            }
        }
        assert_eq!(g.y, 0.);
        assert!(g.score >= 100);
    }
}

#[test]
fn rivers_are_spaced_and_bounded_across_level_boundaries() {
    let mut later_logs = false;
    let mut later_stones = false;
    let mut later_pair = false;
    for seed in 0..16 {
        let mut course = Course::new(seed);
        let mut last_water = None;
        for row in 0..150 {
            course.prepare(row);
            let wet = |i| matches!(course.lane(i).kind, Logs | Stones);
            if !wet(row) {
                continue;
            }
            if row > 30 {
                later_logs |= course.lane(row).kind == Logs;
                later_stones |= course.lane(row).kind == Stones;
                later_pair |= wet(row - 1);
            }
            let count = ((row - 14).max(0)..=row).filter(|&i| wet(i)).count();
            assert!(count <= 3, "seed {seed}, {count} water rows through {row}");
            if let Some(last) = last_water {
                if row == last + 1 {
                    assert!(!wet(row - 2), "seed {seed}, three wet rows through {row}");
                } else {
                    assert!(row - last >= 5, "seed {seed}, rivers at {last} and {row}");
                }
            }
            last_water = Some(row);
        }
    }
    assert!(later_logs && later_stones && later_pair);
}

#[test]
fn closely_spaced_crossings_put_signals_on_opposite_sides() {
    let mut pairs = 0;
    for seed in 0..32 {
        let mut course = Course::new(seed);
        for row in 31..=120 {
            course.prepare(row);
            let a = course.lane(row);
            let b = course.lane(row + 2);
            if a.kind == Track && b.kind == Track {
                assert_eq!(a.speed, -b.speed);
                pairs += 1;
            }
        }
    }
    assert!(pairs > 0);
}

#[test]
fn front_bumpers_cross_the_strip_at_normal_speed_in_both_directions() {
    for (level, expected) in [(1, 4500), (6, 2000), (7, 2000)] {
        for sign in [-1., 1.] {
            // The leading bumper starts at the edge. Follow that bumper
            // across a full cycle seam, including the final millisecond.
            let start = PERIOD - 100;
            let speed = sign * road_speed(level, 1);
            let mut road = lane(
                Road,
                speed,
                &[4. - sign * 5.8 - speed * start as f64 / 1000.],
                2.6,
            );
            road.phase = start;
            let nose = |t| {
                let mut seen = vec![];
                road.visit(t, LEFT, RIGHT, |b| seen.push(b.x + sign * b.len / 2.));
                assert_eq!(seen.len(), 1);
                seen[0]
            };
            assert!((nose(1) - (4. - sign * 4.5 + speed * 0.001)).abs() < 1e-9);
            let end = 4. + sign * 4.5;
            assert!(sign * (nose(expected - 1) - end) < 0.);
            assert!((nose(expected) - end).abs() < 1e-9);
            assert!(sign * (nose(expected + 1) - end) > 0.);
        }
    }
}

#[test]
fn a_round_trip_restores_every_lane_and_does_not_reroll_future_groups() {
    let mut course = Course::new(13);
    let mut original = Vec::new();
    for row in 0..=300 {
        course.prepare(row);
        original.push(course.lane(row).clone());
    }
    let mut direct = Course::new(13);
    direct.prepare(380);
    for row in (0..=300).rev().chain(0..=300) {
        course.prepare(row);
        assert_eq!(course.lane(row), &original[row as usize]);
        assert!(course.rows.len() <= 81);
    }
    course.prepare(380);
    assert_eq!(course.rows, direct.rows);
    assert_eq!(course.rng.0, direct.rng.0);
}

#[test]
fn retreating_past_an_old_track_brings_its_warning_back_into_range() {
    let mut g = Game::new(15, Settings::default());
    g.score = 90;
    g.y = 34.;
    g.course.prepare(34);
    g.course.place_tracks(&[(31, TRAIN_SPEED, PERIOD - 500)]);
    g.command(Down);
    g.advance(STEP);
    g.command(Down);
    g.advance(HOP);
    assert_eq!((g.y, g.score, g.course.focus()), (32., 90, 33));
    assert!(!g.cues.contains(&Cue::Bell));
    g.advance(33);
    assert_eq!(g.cues.last(), Some(&Cue::Bell));
}

#[test]
fn bloody_mode_preserves_car_side_bumps_and_uses_the_actual_collision_lane() {
    use crate::game::BLOODY_MS;
    for speed in [-5., 5.] {
        let mut safe = one_lane(lane(Road, speed, &[4.], 1.4));
        safe.bloody = true;
        safe.command(Up);
        safe.advance(HOP);
        assert_eq!((safe.mode, safe.y), (Mode::Play, 0.));
        assert!(safe.cues.contains(&Cue::Bump));

        let x = 4. - speed * (0.95 / 5. + 0.07);
        let mut g = one_lane(lane(Road, speed, &[x], 1.4));
        g.bloody = true;
        g.command(Up);
        g.advance(71);
        assert_eq!(g.mode, Mode::Impact(Cause::Traffic, BLOODY_MS - 1));
        assert!(g.y < 0.5);
        assert_eq!(g.impact_speed, speed);
        assert_eq!(g.cues, [Cue::Gore(Cause::Traffic)]);
        g.command(Up);
        g.advance(BLOODY_MS - 2);
        assert_eq!(g.mode, Mode::Impact(Cause::Traffic, 1));
        g.advance(5000);
        assert_eq!(
            (g.mode, g.time, g.score),
            (Mode::Result(Cause::Traffic), 70 + BLOODY_MS, 0)
        );
        g.retry();
        assert!(g.bloody && g.impact_speed == 0. && g.cues.is_empty());
    }
}

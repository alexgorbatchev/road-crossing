use super::*;

fn nine_lives(seed: u64) -> Game {
    let mut g = Game::new(seed, Settings::default());
    g.bloody = true;
    g.toggle_nine_lives();
    g
}

/// Stand still in the first road until something arrives.
fn die_on_the_road(g: &mut Game) -> i32 {
    let row = (1..15)
        .find(|&r| g.course.lane(r).kind == Kind::Road)
        .unwrap();
    g.x = 4.;
    g.y = f64::from(row);
    g.started = true;
    for _ in 0..PERIOD {
        g.advance(1);
        if matches!(g.mode, Mode::Impact(..)) {
            return row;
        }
    }
    panic!("no traffic on row {row}");
}

#[test]
fn nine_lives_arms_only_before_a_bloody_run_and_survives_a_retry() {
    let mut g = game();
    g.toggle_nine_lives();
    assert_eq!(g.lives, None);
    g.bloody = true;
    g.toggle_nine_lives();
    assert_eq!(g.lives, Some(LIVES));
    g.toggle_nine_lives();
    assert_eq!(g.lives, None);
    g.toggle_nine_lives();
    g.command(Up);
    g.toggle_nine_lives();
    assert_eq!(g.lives, Some(LIVES));
    g.lives = Some(2);
    g.retry();
    assert_eq!(g.lives, Some(LIVES));
}

#[test]
fn the_next_fox_starts_on_the_same_course_and_the_ninth_is_the_last() {
    let mut g = nine_lives(7);
    let seed = g.seed;
    for left in (1..LIVES).rev() {
        g.mode = Mode::Play;
        g.x = 4.;
        g.y = 6.;
        g.wounds = 2;
        g.lose(Cause::Train, 12.);
        g.advance(BLOODY_MS);
        assert_eq!((g.mode, g.lives), (Mode::Play, Some(left)));
        assert_eq!((g.x, g.y, g.wounds, g.seed), (4., 0., 0, seed));
    }
    let time = g.time;
    assert_eq!(time, 8 * BLOODY_MS);
    g.lose(Cause::Train, 12.);
    g.advance(BLOODY_MS);
    assert_eq!(g.mode, Mode::Result(Cause::Train));
    assert_eq!(g.course.wrecks().len(), 9);
    // These deaths belong to the mode, not to the solo record or the map.
    assert_eq!(g.settings, Settings::default());
}

#[test]
fn a_body_stops_the_traffic_behind_it_and_its_own_column_stays_open() {
    for seed in 0..24 {
        let mut g = nine_lives(seed);
        let row = die_on_the_road(&mut g);
        let body = g.course.wrecks()[0];
        assert_eq!(body.row, row);
        g.advance(BLOODY_MS);
        let speed = g.course.lane(row).speed;
        g.advance(12_000);
        let mut parked = vec![];
        g.course
            .lane(row)
            .visit_moving(g.time, -2., 10., |b, v| parked.push((b, v)));
        for &(b, v) in &parked {
            assert_eq!(v, 0., "seed {seed}");
            assert!((body.x - b.x) * speed.signum() > b.len / 2. + 0.4);
        }
        // Walk straight through where the first fox fell.
        for (x, y) in [(4., f64::from(row - 1)), (4., f64::from(row))] {
            g.x = x;
            g.y = y;
            g.ready = g.time;
            g.hop = None;
            assert!(g.vehicle_contact(x, f64::from(row), 32).is_none());
        }
    }
}

#[test]
fn a_queue_never_overlaps_reverses_or_forms_a_wall() {
    for seed in 0..40 {
        let mut course = Course::new(seed);
        for row in 1..45 {
            if course.lane(row).kind != Kind::Road {
                continue;
            }
            let x = f64::from((seed as i32 + row) % 9);
            course.leave_body(row, x, 3000);
            let lane = course.lane(row);
            let dir = lane.speed.signum();
            for t in (3000..16_000).step_by(100) {
                let mut now = vec![];
                lane.visit_moving(t, -3., 12., |b, _| now.push(b));
                now.sort_by(|a, b| a.x.total_cmp(&b.x));
                for pair in now.windows(2) {
                    let gap = pair[1].x - pair[0].x - (pair[0].len + pair[1].len) / 2.;
                    // One tile already lets the courier's footprint through.
                    assert!(gap > 1.5, "seed {seed} row {row} t {t} gap {gap}");
                }
                let mut later = vec![];
                lane.visit_moving(t + 10, -3.2, 12.2, |b, _| later.push(b));
                for b in now.iter().filter(|b| (-2.0..11.).contains(&b.x)) {
                    let moved = later
                        .iter()
                        .map(|l| (l.x - b.x) * dir)
                        .filter(|d| (-1e-9..=0.06).contains(d))
                        .count();
                    assert_eq!(moved, 1, "seed {seed} row {row} t {t}");
                }
            }
        }
    }
}

#[test]
fn bodies_return_to_their_lanes_after_the_course_scrolls_away_and_back() {
    let mut course = Course::new(3);
    let row = (1..15)
        .find(|&r| course.lane(r).kind == Kind::Road)
        .unwrap();
    course.leave_body(row, 4., 100);
    let before = course.lane(row).clone();
    course.prepare(80);
    course.prepare(0);
    assert_eq!(course.lane(row), &before);
}

#[test]
fn a_floating_body_holds_still_and_carries_the_next_fox() {
    let mut g = nine_lives(7);
    g.y = 15.;
    g.course.prepare(15);
    let lane = g.course.lane(16).clone();
    assert_eq!(lane.kind, Kind::Logs);
    // Fall in where there is no log, then come back when there still isn't.
    let missed = |t: u64| !lane.supports(t, 4.);
    let t = (0..PERIOD)
        .find(|&t| missed(t + HOP) && missed(t + HOP + BLOODY_MS + PERIOD))
        .unwrap();
    g.time = t;
    g.ready = t;
    g.started = true;
    g.command(Up);
    g.advance(HOP);
    assert!(matches!(g.mode, Mode::Impact(Cause::Water, _)));
    g.advance(BLOODY_MS);
    let again = (g.time..).find(|&t| missed(t + HOP)).unwrap();
    g.time = again;
    g.ready = again;
    g.y = 15.;
    g.course.prepare(15);
    g.command(Up);
    g.advance(HOP);
    assert_eq!((g.mode, g.y), (Mode::Play, 16.));
    assert!(g.cues.contains(&Cue::Squelch));
    // Logs pass underneath without taking the rider with them.
    g.advance(4000);
    assert_eq!((g.mode, g.x, g.edge), (Mode::Play, 4., 0));
    assert!(g.perched);
}

#[test]
fn reaching_the_goal_records_the_fewest_foxes() {
    let mut g = nine_lives(7);
    for (left, fewest) in [(5, 5), (2, 5), (8, 2)] {
        g.lives = Some(left);
        g.mode = Mode::Play;
        g.course.prepare(GOAL);
        g.x = 4.;
        g.y = f64::from(GOAL);
        g.touchdown();
        assert_eq!(g.mode, Mode::Delivered);
        assert_eq!(g.settings.fewest, fewest);
    }
    let time = g.time;
    g.advance(5000);
    assert_eq!(g.time, time);
    assert_eq!(g.settings.best, 0);
}

#[test]
fn side_bumps_cost_an_ear_a_tail_and_a_pack_but_only_in_bloody_mode() {
    for bloody in [false, true] {
        let mut g = game();
        g.bloody = bloody;
        g.started = true;
        let mut bumps = 0;
        let row = (1..15)
            .find(|&r| g.course.lane(r).kind == Kind::Road)
            .unwrap();
        for wait in (0..PERIOD).step_by(20).cycle().take(3000) {
            let mut probe = g.clone();
            probe.time += STEP + wait;
            probe.ready = probe.time;
            probe.stumble_at = None;
            probe.y = f64::from(row - 1);
            probe.cues.clear();
            probe.command(Up);
            probe.advance(HOP);
            if probe.mode == Mode::Play && probe.y == f64::from(row - 1) {
                bumps += 1;
                assert_eq!(probe.cues.contains(&Cue::Rip), bloody && bumps <= 3);
                g = probe;
                if bumps == 5 {
                    break;
                }
            }
        }
        assert_eq!((bumps, g.wounds), (5, if bloody { 3 } else { 0 }));
        g.y = 0.;
        g.advance(STEP);
        g.command(Up);
        g.advance(STEP);
        assert_eq!(g.prints.is_empty(), !bloody);
        g.retry();
        assert_eq!((g.wounds, g.prints.len()), (0, 0));
    }
}

#[test]
fn solo_deaths_are_buried_in_the_lane_and_appear_on_the_next_run() {
    let mut g = game();
    let row = die_on_the_road(&mut g);
    assert_eq!(g.haunts.iter().count(), 0);
    g.advance(IMPACT_MS);
    g.retry();
    let graves: Vec<_> = g.haunts.iter().collect();
    assert_eq!(graves.len(), 1);
    assert_eq!(
        (i32::from(graves[0].row), graves[0].col, graves[0].cause),
        (row, 4, Cause::Traffic)
    );
    g.lose(Cause::Drift, 1.);
    assert_eq!(g.settings.fed, 1);
}

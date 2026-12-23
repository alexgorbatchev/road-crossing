mod bloody;
mod duo;
mod update;
use super::*;
use crate::{
    course::{Kind, PERIOD, TRAIN_SPEED, WARNING},
    game::{Cause, Direction, Mode},
};

const PHONE: Layout = Layout {
    w: 412.,
    h: 732.,
    top: 39.,
    bottom: 48.,
};
fn board(renderer: &mut Renderer) -> Canvas<'_> {
    Canvas {
        renderer,
        surface: Pixmap::new(360, 640).unwrap(),
        ratio: 1.,
        scale: 1.,
        height: 640.,
        camera: 0.,
        look_ahead: LOOK_AHEAD,
        middle: 4.,
        time: 0,
        crowded: false,
        record: None,
    }
}

fn pixel_count(data: &[u8], color: Color) -> usize {
    let bgra = (0xff000000 | color).to_le_bytes();
    data.as_chunks::<4>()
        .0
        .iter()
        .filter(|p| **p == bgra)
        .count()
}

#[test]
fn projection_retains_the_step_lane_incline_and_visible_edges() {
    let mut renderer = Renderer::default();
    let mut c = board(&mut renderer);
    let (u, v) = c.project(4., 0., 0.);
    let (f, g) = c.project(4., 1., 0.);
    assert_eq!(2. * (f - u), 24.);
    assert!((2. * (v - g) - 44.616).abs() < 1e-8);
    let (x, y) = c.project(7., 1., 0.);
    let slope = (y - g) / (x - f);
    assert!((slope - 0.266).abs() < 1e-8);
    assert!((2. * (v - g + slope * (f - u)) - 51.).abs() < 1e-8);
    for aspect in [1.5, 1280. / 720., 2342. / 1080.] {
        c.height = 360. * aspect;
        // Include the outside corners of both end rows.
        for d in -25..=75 {
            let (l, top) = c.project(-0.5, d as f64 / 10., 0.);
            let (r, bottom) = c.project(8.5, d as f64 / 10., 0.);
            assert!(l > 0. && r < 360. && top > 100. && bottom < c.height - 38.);
        }
    }
}

#[test]
fn camera_motion_translates_all_landmarks_by_the_same_amount() {
    let mut renderer = Renderer::default();
    let mut c = board(&mut renderer);
    for row in [-9., -2., 0., 0.5, 1., 7., 12., 21.] {
        for x in [-0.5, 4., 8.5] {
            c.camera = 0.;
            let (u, v) = c.project(x, row, 0.);
            for camera in [0.01, 0.25, 0.5, 0.99, 1., 2.] {
                c.camera = camera;
                let (a, b) = c.project(x, row, 0.);
                assert!(
                    (a - u + 12. * camera).abs() < 1e-8,
                    "x={x}, row={row}, camera={camera}"
                );
                assert!(
                    (b - v - 22.308 * camera).abs() < 1e-8,
                    "x={x}, row={row}, camera={camera}"
                );
            }
        }
    }
}

#[test]
fn scrolling_preserves_the_painted_course_including_the_verges() {
    let g = Game::new(1_797_870_711_069_136_844, Default::default());
    let mut renderer = Renderer::default();
    let mut paint = |camera| {
        let mut c = board(&mut renderer);
        c.camera = camera;
        c.surface = Pixmap::new(720, 1560).unwrap();
        c.height = 780.;
        c.ratio = 2.;
        c.terrain(&g);
        c.world(&g, PHONE, None, &[]);
        c.surface
    };
    // Hold the clock fixed. This fraction of the ease moves the whole
    // scene 7 pixels left and 13.013 down. Allow for subpixel filtering.
    let start = paint(0.);
    let next = paint(7. / 24.);
    let mut changed = 0;
    for y in 0..1547 {
        for x in 7..720 {
            let a = start.pixels()[y * 720 + x];
            let b = next.pixels()[(y + 13) * 720 + x - 7];
            assert_eq!((a.alpha(), b.alpha()), (255, 255), "gap at {x},{y}");
            if a.red()
                .abs_diff(b.red())
                .max(a.green().abs_diff(b.green()))
                .max(a.blue().abs_diff(b.blue()))
                > 12
            {
                changed += 1;
            }
        }
    }
    assert!(
        changed < 500,
        "{changed} pixels moved independently of the camera"
    );
}

fn launch_meadow() -> Pixmap {
    let mut renderer = Renderer::default();
    let mut c = board(&mut renderer);
    c.surface = Pixmap::new(1080, 2342).unwrap();
    c.ratio = 3.;
    c.height = 2342. / c.ratio;
    c.terrain(&Game::new(1_797_879_057_829_614_513, Default::default()));
    c.surface
}

#[test]
fn meadow_keeps_petals_above_the_next_row() {
    let scene = launch_meadow();
    // This bloom straddles two grass colours in the opening view.
    for (y, rgb) in [(1634, GOLD), (1629, 0xffbd44), (1625, GOLD)] {
        let pixel = scene.pixel(374, y).unwrap();
        assert_eq!(
            [pixel.blue(), pixel.green(), pixel.red()],
            rgb.to_be_bytes()[1..]
        );
    }
}

#[test]
fn meadow_blends_adjacent_verges_without_a_bright_seam() {
    let scene = launch_meadow();
    let green = |y| scene.pixel(75, y).unwrap().green();
    let (top, bottom) = (green(1315), green(1324));
    assert!(top < bottom);
    for y in 1316..1324 {
        assert!((top..=bottom).contains(&green(y)), "row {y}: {}", green(y));
    }
}

fn check_sleepers(c: &Canvas<'_>, side: f64, steel: Color) {
    let color = |x: f64, y: f64| {
        let i = (y * c.ratio) as usize * c.surface.width() as usize + (x * c.ratio) as usize;
        u32::from_le_bytes(c.surface.data()[4 * i..4 * i + 4].try_into().unwrap()) & 0xffffff
    };
    // Measure the slope of the visible steel independently of the projection.
    let head = |column| {
        let (x, y) = c.project(column, 31., 0.);
        let hits: Vec<_> = (1..24)
            .map(|i| y + side * i as f64 / c.ratio)
            .filter(|&v| color(x, v) == steel)
            .collect();
        assert!(!hits.is_empty(), "missing rail at {x},{y}");
        (x, hits.iter().sum::<f64>() / hits.len() as f64)
    };
    let center = c.center_column(31.);
    let (x1, y1) = head(center - 6.);
    let (x2, y2) = head(center + 6.);
    let slope = (y2 - y1) / (x2 - x1);
    // A train axle is a right angle to the direction of travel in world
    // space. Measure the actual plank across both rails in the same plane.
    // The 720px camera calibration is 24px right and 44.616px up per row.
    let forward_x = 12.;
    for i in -24..=40 {
        let (u, v) = c.project(i as f64 * 0.5, 31., 0.04);
        if !(12.0..348.).contains(&u) {
            continue;
        }
        for across in [0., side * 0.386] {
            let sample = |along: f64| {
                let dx = along - forward_x * across;
                let x = u + dx;
                let y = v + slope * dx + 25.5 * across;
                let pixel = color(x, y);
                (pixel >> 16, pixel & 255)
            };
            for along in [-5.5, 5.5] {
                let (r, b) = sample(along);
                assert!(r < 110 && b >= r, "missing ballast by tie {i}");
            }
            let wood = |&j: &i32| {
                let (r, b) = sample(j as f64 / c.ratio);
                r > b + 60
            };
            let mut face = (-10..=10).filter(wood);
            let left = face.next().expect("missing timber");
            let right = face.next_back().expect("narrow timber");
            assert!(
                right - left >= 9 && (left + right).abs() <= 2,
                "camera {}, tie {i}, offset {across}: edges at {left} and {right}",
                c.camera
            );
        }
    }
}

#[test]
fn sleepers_follow_the_train_axles_across_the_screen_during_scroll() {
    let mut renderer = Renderer::default();
    let mut c = board(&mut renderer);
    c.surface = Pixmap::new(720, 1280).unwrap();
    c.ratio = 2.;
    let mut g = Game::new(7, Default::default());
    g.score = 30;
    g.course.prepare(g.score);
    assert_eq!(g.course.lane(31).kind, Kind::Track);
    for camera in [21., 25.25, 30., 31.5, 35.] {
        c.camera = camera;
        for (phase, steel) in [(WARNING, 0xb9c9ce), (0, CREAM)] {
            c.terrain(&g);
            c.rails(31., phase);
            for side in [-1., 1.] {
                check_sleepers(&c, side, steel);
            }
        }
    }
}

#[test]
fn depth_testing_is_independent_of_the_order_of_overlapping_solids() {
    let mut renderer = Renderer::default();
    let mut draw = |colors: [Color; 2]| {
        let mut c = board(&mut renderer);
        let mut model = Model::new(&c, (180., 320.), Rect(-40., -60., 80., 100.), 3);
        for color in colors {
            let z = if color == GOLD { 0.36 } else { 0. };
            model.solid(Pose::new().at(0., 0., z), (1., 1., 0.34), 0.02, color);
        }
        model.draw(&mut c);
        c.surface.take()
    };
    let a = draw([GOLD, INK]);
    let b = draw([INK, GOLD]);
    assert_eq!(a.iter().zip(b).filter(|(x, y)| **x != *y).count(), 0);
    let p = (320 * 360 + 180) * 4;
    assert!(
        a[p + 2] > a[p],
        "the nearer gold face should hide the lower blue face"
    );
    assert!(
        a.as_chunks::<4>()
            .0
            .iter()
            .any(|p| (1..255).contains(&p[3]))
    );
}

#[test]
fn courier_depth_storage_stays_below_a_fifth_of_a_dense_buffer() {
    let mut renderer = Renderer::default();
    let mut c = board(&mut renderer);
    c.ratio = 3.; // 1080 physical pixels across the 360-unit board
    let mut peak = (0, 0);
    for dir in [
        Direction::Up,
        Direction::Down,
        Direction::Left,
        Direction::Right,
    ] {
        let mut g = Game::new(44, Default::default());
        g.started = true;
        g.facing = dir;
        g.command(Direction::Up);
        for dt in [0, 50, 50, 50, 50, 67] {
            g.advance(dt);
            let at = c.project(g.x, g.y, g.height());
            let model = c.courier_model(&g, at, 1. - 0.13 * g.squash());
            let (bytes, dense) = model.depth_storage();
            assert!(
                bytes * 5 <= dense,
                "{bytes} bytes for {dir:?} at {} ms, dense {dense}",
                g.time
            );
            peak = peak.max((bytes, dense));
        }
    }
    let (bytes, dense) = peak;
    println!("1080px courier depth storage across 24 samples: peak {bytes} bytes, dense {dense}");
}

#[test]
fn a_side_bump_changes_the_fox_pose_until_recovery() {
    let mut renderer = Renderer::default();
    let pose = |renderer: &mut Renderer, g: &Game| {
        let mut c = board(renderer);
        // Align the feet so that only the pose can change the silhouette.
        let model = c.courier_model(g, (180., 320.), 1.);
        model.draw(&mut c);
        c.surface
    };
    for dir in [Direction::Up, Direction::Down] {
        let mut normal = Game::new(44, Default::default());
        normal.y = if dir == Direction::Up { 0. } else { 2. };
        normal.started = true;
        normal.facing = dir;
        let mut bumped = Game::new(44, Default::default());
        bumped.y = normal.y;
        bumped.started = true;
        bumped.facing = dir;
        bumped.course.place_car(1);
        normal.command(dir);
        bumped.command(dir);
        for ms in [70, 130, 200, 267] {
            normal.advance(ms - normal.time);
            bumped.advance(ms - bumped.time);
            let a = pose(&mut renderer, &normal);
            let b = pose(&mut renderer, &bumped);
            let moved = a
                .pixels()
                .iter()
                .zip(b.pixels())
                .filter(|(a, b)| a.alpha().abs_diff(b.alpha()) > 128)
                .count();
            if ms == 70 || ms == 267 {
                assert!(a.data() == b.data(), "{dir:?} at {ms} ms");
            } else {
                assert!(moved > 50, "{dir:?} at {ms} ms: {moved} pixels");
            }
            let mut c = board(&mut renderer);
            c.courier(&bumped, None);
            let above_head = (c.project(bumped.x, bumped.y, bumped.height()).1 - 37.) as usize;
            let rays = pixel_count(&c.surface.data()[..above_head * 360 * 4], GOLD);
            assert_eq!(rays > 0, ms == 130, "{dir:?} at {ms} ms");
        }
    }
}

#[test]
fn courier_changes_silhouette_with_facing_hop_and_landing() {
    let mut renderer = Renderer::default();
    let mut g = Game::new(44, Default::default());
    g.started = true;
    let mut poses = Vec::new();
    for dir in [
        Direction::Up,
        Direction::Down,
        Direction::Left,
        Direction::Right,
    ] {
        g.facing = dir;
        let mut c = board(&mut renderer);
        c.courier(&g, None);
        let shape: Vec<_> = c
            .surface
            .data()
            .as_chunks::<4>()
            .0
            .iter()
            .map(|p| p[3] > 180)
            .collect();
        assert!(shape.iter().filter(|p| **p).count() > 430);
        assert!(!poses.contains(&shape));
        poses.push(shape);
    }
    g.command(Direction::Up);
    let mut tops = Vec::new();
    for dt in [0, 100, 100, 67] {
        g.advance(dt);
        let mut c = board(&mut renderer);
        c.courier(&g, None);
        let top = c
            .surface
            .data()
            .as_chunks::<4>()
            .0
            .iter()
            .position(|p| p[3] > 180)
            .unwrap()
            / 360;
        tops.push(top);
    }
    assert!(tops[1] + 20 < tops[0]);
    assert!(tops[1] < tops[2]);
    assert!(tops[2] > tops[3]);
}

#[test]
fn caches_are_deterministic_and_invalidate_at_new_pixel_density() {
    let mut renderer = Renderer::default();
    let mut g = Game::new(128, Default::default());
    g.advance(765);
    let start = renderer.render(&g, PHONE, 360, 640);
    assert!(start.as_chunks::<4>().0.iter().all(|p| p[3] == 255));
    assert!(pixel_count(&start, INK) > 6000);
    assert!(pixel_count(&start, CREAM) > 350);
    let first = renderer.figures.len();
    assert!(first > 8);
    assert!(start == renderer.render(&g, PHONE, 360, 640));
    assert_eq!(first, renderer.figures.len());
    let tall = renderer.render(&g, Layout { h: 893., ..PHONE }, 540, 1171);
    assert_eq!(tall.len(), 540 * 1171 * 4);
    assert!(tall.as_chunks::<4>().0.iter().all(|p| p[3] == 255));
    assert!(start == renderer.render(&g, PHONE, 360, 640));
    g.score = 106;
    g.course.prepare(g.score);
    g.y = g.score as f64;
    let transient = renderer.render(&g, Layout { w: 1., ..PHONE }, 2, 640);
    assert_eq!(transient.len(), 2 * 640 * 4);
}

#[test]
fn reused_frames_match_fresh_draws_while_moving_pausing_and_resizing() {
    let mut renderer = Renderer::default();
    let mut g = Game::new(128, Default::default());
    let mut compare = |g: &Game, w, h| {
        let layout = Layout {
            h: PHONE.w * h as f64 / w as f64,
            ..PHONE
        };
        let fresh = Renderer::default().render(g, layout, w, h);
        let frame = renderer.frame(g, layout, w, h);
        assert!(frame == fresh, "stale pixels at {w}×{h}, t={}", g.time);
        frame.as_ptr()
    };
    let start = compare(&g, 180, 320);
    g.advance(405);
    assert_eq!(start, compare(&g, 180, 320));
    g.command(Direction::Up);
    g.advance(117);
    assert_eq!(start, compare(&g, 180, 320));
    g.pause();
    compare(&g, 180, 390);
    compare(&g, 270, 585);
    g.retry();
    compare(&g, 270, 585);
    renderer.release_frame();
    assert!(renderer.frame.is_none() && renderer.ground.is_none());
    assert!(!renderer.figures.is_empty());
    let fresh = Renderer::default().render(&g, PHONE, 270, 480);
    assert!(renderer.frame(&g, PHONE, 270, 480) == fresh);
}

#[test]
fn pause_freezes_entire_frame_and_menu_choices_change_pixels() {
    let mut renderer = Renderer::default();
    let mut g = Game::new(8, Default::default());
    g.command(Direction::Left);
    g.advance(110);
    g.pause();
    let mut render = |game: &Game| renderer.render(game, PHONE, 180, 320);
    let saved = render(&g);
    g.advance(30000);
    assert!(saved == render(&g));
    g.settings.muted = true;
    let muted = render(&g);
    let differences = muted
        .as_chunks::<4>()
        .0
        .iter()
        .zip(saved.as_chunks::<4>().0.iter())
        .enumerate()
        .filter(|(_, (a, b))| a != b)
        .map(|(i, _)| i / 180)
        .collect::<Vec<_>>();
    let Rect(_, y, _, h) = PHONE.pause_row(1);
    let scale = 180. / PHONE.w;
    let rows = (y * scale) as usize..((y + h) * scale) as usize;
    assert!(!differences.is_empty() && differences.iter().all(|v| rows.contains(v)));
    g.mode = Mode::Confirm;
    assert!(muted != render(&g));
    g.resume();
    let countdown = render(&g);
    g.advance(1000);
    assert!(countdown != render(&g));
    g.advance(2000);
    assert!(countdown != render(&g));
}

#[test]
fn warnings_follow_the_rail_clock_and_drift_direction() {
    let mut renderer = Renderer::default();
    let mut g = Game::new(2, Default::default());
    g.score = 30;
    g.course.prepare(g.score);
    g.y = 30.;
    g.started = true;
    g.time = PERIOD * 2 - g.course.lane(31).clock(0);
    let warning = renderer.render(&g, PHONE, 360, 640);
    g.time += WARNING - 250;
    let clear = renderer.render(&g, PHONE, 360, 640);
    assert!(pixel_count(&warning, 0xff493e) > pixel_count(&clear, 0xff493e) + 300);
    assert!(pixel_count(&warning, 0xff261f) > 30);
    assert!(pixel_count(&warning, 0xc92244) > 250);
    g.time += 600;
    let train = renderer.render(&g, PHONE, 360, 640);
    assert!(train != clear);
    assert!(
        renderer
            .figures
            .keys()
            .any(|key| matches!(key, Asset::Train { nose: true, .. }))
    );
    g.score = 16;
    g.course.prepare(g.score);
    g.y = 16.;
    g.x = 0.;
    g.level_until = g.time + 950;
    g.record_until = g.time + 1000;
    let regular = renderer.render(&g, PHONE, 180, 320);
    g.edge = -1;
    assert!(pixel_count(&renderer.render(&g, PHONE, 180, 320), INK) > pixel_count(&regular, INK));
}

#[test]
fn effects_and_cause_specific_results_have_distinct_frames() {
    let mut renderer = Renderer::default();
    let mut g = Game::new(7, Default::default());
    g.score = 15;
    g.course.prepare(g.score);
    g.y = 16.;
    g.settings.best = 15;
    g.time = 2900;
    g.started = true;
    let mut results = Vec::new();
    for cause in [Cause::Traffic, Cause::Water, Cause::Train, Cause::Drift] {
        g.mode = Mode::Impact(cause, 330);
        let effect = renderer.render(&g, PHONE, 180, 320);
        g.mode = Mode::Result(cause);
        let result = renderer.render(&g, PHONE, 180, 320);
        assert!(!results.contains(&result));
        assert!(pixel_count(&result, CREAM) > pixel_count(&effect, CREAM) + 2000);
        results.push(result);
    }
    g.initial_best = 15;
    assert!(renderer.render(&g, PHONE, 180, 320) != results[3]);
}

#[test]
fn a_passing_van_hides_the_feet_but_leaves_the_head_visible() {
    // Repro from a run where a safe fox appeared to stand on the roof.
    let mut g = Game::new(1_797_827_409_159_492_234, Default::default());
    g.started = true;
    g.y = 4.;
    g.score = 4;
    g.course.prepare(g.score);
    g.time = 5637;
    g.facing = Direction::Up;
    let mut has_van = false;
    g.course
        .lane(3)
        .visit(g.time, 4., 4., |b| has_van |= b.len > 2.);
    assert!(has_van);
    let mut renderer = Renderer::default();
    let center = renderer.render(&g, PHONE, 360, 640);
    g.x = 0.;
    let away = renderer.render(&g, PHONE, 360, 640);
    let changed = |y| {
        let i = (y * 360usize + 145) * 4;
        center[i..i + 40] != away[i..i + 40]
    };
    assert!((383..395).any(changed));
    assert!(!(414..421).any(changed), "feet or shadow painted on roof");
}

#[test]
fn cars_survive_a_traffic_cycle_but_expire_after_the_lane_scrolls_away() {
    let mut renderer = Renderer::default();
    let mut g = Game::new(128, Default::default());
    g.advance(500);
    renderer.frame(&g, PHONE, 180, 320);
    let start = g.time;
    g.score = 60;
    g.course.prepare(g.score);
    g.y = g.score as f64;
    g.time += PERIOD;
    renderer.frame(&g, PHONE, 180, 320);
    let waiting = renderer
        .figures
        .iter()
        .filter(|(id, f)| matches!(id, Asset::Car { .. }) && f.last_seen == Some(start))
        .count();
    assert!(waiting > 0);
    g.time += 1;
    let expected = Renderer::default().render(&g, PHONE, 180, 320);
    assert!(renderer.frame(&g, PHONE, 180, 320) == expected);
    assert!(
        renderer
            .figures
            .values()
            .all(|f| f.last_seen != Some(start))
    );
}

#[test]
fn new_courses_drop_offscreen_logs_and_stale_ground() {
    let mut renderer = Renderer::default();
    let mut g = Game::new(2, Default::default());
    g.score = 16;
    g.course.prepare(g.score);
    g.y = 16.;
    g.time = 800;
    renderer.render(&g, PHONE, 180, 320);
    let logs = renderer
        .figures
        .keys()
        .copied()
        .filter(|k| matches!(k, Asset::Log { .. }))
        .collect::<Vec<_>>();
    assert!(!logs.is_empty());
    let mut other = Game::new(72, Default::default());
    other.score = 16;
    other.course.prepare(other.score);
    other.y = 16.;
    other.time = 800;
    let next = renderer.render(&other, PHONE, 180, 320);
    assert!(logs.iter().all(|k| !renderer.figures.contains_key(k)));
    assert!(next == Renderer::default().render(&other, PHONE, 180, 320));
}

#[test]
fn short_view_keeps_the_prompt_clear_of_the_navigation_bar() {
    let mut renderer = Renderer::default();
    let g = Game::new(7, Default::default());
    let layout = Layout {
        w: 320.,
        h: 1100. / 2.25,
        top: 26.,
        bottom: 48.,
    };
    let mut c = board(&mut renderer);
    c.surface = Pixmap::new(720, 1100).unwrap();
    c.height = 550.;
    c.ratio = 2.;
    c.scale = 360. / layout.w;
    c.hud(&g, layout, &Updates::default());
    let rows = c.surface.data().as_chunks::<{ 720 * 4 }>().0.iter();
    // 48dp system bar and 12dp gutter at 2.25 physical pixels per dp.
    assert!(
        rows.skip(965)
            .take(27)
            .all(|row| row.iter().all(|b| *b == 0))
    );
}

fn fixed_scene(score: i32, tracks: &[(i32, f64, u64)]) -> Game {
    let mut g = Game::new(1, Default::default());
    g.started = true;
    g.score = score;
    g.y = score as f64;
    g.course.prepare(g.score);
    g.course.place_tracks(tracks);
    g.time = PERIOD;
    g
}

#[test]
fn signal_feet_clear_the_sleeper_ends_and_far_warnings_clear_the_score() {
    // Three simultaneous approaches in a recorded course. The far one
    // arrives at the bottom of the score panel as the camera settles.
    let g = fixed_scene(30, &[(31, 12., 360), (35, -12., 650), (41, 12., 773)]);
    let mut renderer = Renderer::default();
    let frame = renderer.render(&g, PHONE, 720, 1280);
    let pixels = |left: usize, top: usize, width: usize, height: usize, color| {
        (top..top + height)
            .map(|y| {
                let start = (720 * y + left) * 4;
                pixel_count(&frame[start..start + width * 4], color)
            })
            .sum::<usize>()
    };
    // The distant left mast now projects nearer the middle of the display.
    assert!(pixels(240, 184, 130, 100, 0xc92244) > 1800);
    assert!(pixels(240, 184, 130, 100, 0xff261f) > 215);
    // The two nearest posts are on opposite sides of the strip.
    for (x, y) in [(10, 727), (640, 692)] {
        assert!(
            pixels(x, y, 60, 36, 0x7e94a2) > 20,
            "missing base at {x},{y}"
        );
    }
}

#[test]
fn parcel_marks_stay_legible_on_light_colored_vans() {
    let mut renderer = Renderer::default();
    let mut c = board(&mut renderer);
    c.vehicle(
        crate::course::Body {
            x: 4.,
            len: 2.6,
            paint: 3,
        },
        0.,
        1.,
    );
    // Sample the two sides of the ribbon across the cream cargo roof.
    let roof = |x: u32, y: u32| c.surface.pixel(x, y).unwrap().green();
    let contrast = (137..145).map(|x| roof(x, 384)).min().unwrap();
    assert!(contrast < 150, "emblem green channel {contrast}");
}

#[test]
fn turning_into_a_hop_preserves_the_takeoff_pose() {
    let mut g = Game::new(23, Default::default());
    g.advance(415);
    let mut renderer = Renderer::default();
    let mut pose = |g: &Game| {
        let mut c = board(&mut renderer);
        c.courier(g, None);
        c.surface.take()
    };
    for direction in [
        Direction::Up,
        Direction::Left,
        Direction::Up,
        Direction::Down,
        Direction::Right,
    ] {
        let initial = pose(&g);
        g.command(direction);
        assert!(pose(&g) == initial, "instant flip toward {direction:?}");
        g.advance(55);
        assert!(pose(&g) != initial);
        g.advance(212);
    }
}

#[test]
fn racing_stripes_are_distinct_from_the_cream_paint() {
    let mut renderer = Renderer::default();
    let mut c = board(&mut renderer);
    c.vehicle(
        crate::course::Body {
            x: 4.,
            len: 1.4,
            paint: (1 << 11) | 3,
        },
        0.,
        1.,
    );
    let dark_pixels = |x: u32, y: u32, w: u32| {
        (x..x + w)
            .filter(|u| {
                let p = c.surface.pixel(*u, y).unwrap();
                p.alpha() == 255 && p.green() < 120
            })
            .count()
    };
    // Project the forward racing stripe across the roof and hood.
    assert!(dark_pixels(141, 392, 14) > 5);
    assert!(dark_pixels(163, 406, 5) > 1);
}

#[test]
fn hud_compositing_matches_the_vector_renderer_for_every_alpha() {
    let mut src = Pixmap::new(256, 256).unwrap();
    let mut dst = src.clone();
    for (i, (p, q)) in src
        .pixels_mut()
        .iter_mut()
        .zip(dst.pixels_mut())
        .enumerate()
    {
        *p = tiny_skia::ColorU8::from_rgba(59, 32, 13, i as u8).premultiply();
        let k = (i / 256) as u8;
        *q = tiny_skia::ColorU8::from_rgba(k, 255 - k, k / 2, 255).premultiply();
    }
    let mut expected = dst.clone();
    expected.draw_pixmap(
        0,
        0,
        src.as_ref(),
        &Default::default(),
        Transform::identity(),
        None,
    );
    overlay(&mut dst, &src);
    assert_eq!(
        dst.data()
            .iter()
            .zip(expected.data())
            .filter(|(a, b)| a != b)
            .count(),
        0
    );
}
#[test]
fn screen_dimming_matches_vector_fills_at_each_intensity() {
    let mut renderer = Renderer::default();
    let mut c = board(&mut renderer);
    for (i, p) in c.surface.pixels_mut().iter_mut().enumerate() {
        let k = i as u8;
        *p = tiny_skia::ColorU8::from_rgba(k, 255 - k, k / 2, 255).premultiply();
    }
    for (top, bottom, opacity) in [(0., 37., 185), (593., 640., 185), (0., 640., 135)] {
        let mut before = c.surface.clone();
        c.rounded(Rect(0., top, 360., bottom - top), 0., 0x0d203b, opacity);
        std::mem::swap(&mut c.surface, &mut before);
        c.dim(top, bottom, opacity);
        assert_eq!(
            c.surface
                .data()
                .iter()
                .zip(before.data())
                .filter(|(a, b)| a != b)
                .count(),
            0
        );
    }
}

// Count only the overlay color on the specified track, between the
// score and pause controls. The projected sleepers span one row.
fn on_track(frame: &[u8], distance: i32, color: Color) -> usize {
    let mut n = 0;
    for x in 420..600 {
        let center = 1280. * 0.665 + (x as f64 - 360.) * SLOPE - 2. * PITCH * distance as f64;
        for y in center.round() as usize - 25..=center.round() as usize + 25 {
            let i = (y * 720 + x) * 4;
            if frame[i..i + 4] == (0xff000000 | color).to_le_bytes() {
                n += 1;
            }
        }
    }
    n
}

#[test]
fn a_warning_shows_on_either_side_as_soon_as_the_rail_is_visible() {
    let right = -TRAIN_SPEED;
    let left = TRAIN_SPEED;
    let mut renderer = Renderer::default();
    for (speed, row, score) in [
        (right, 31, 15),
        (right, 31, 16),
        (right, 91, 75),
        (left, 31, 15),
        (left, 31, 16),
    ] {
        let g = fixed_scene(score, &[(row, speed, 105)]);
        let frame = renderer.render(&g, PHONE, 720, 1280);
        let on_rail = |color| on_track(&frame, row - score, color);
        assert!(on_rail(0xc92244) > 700, "arrows at score {score}");
        assert!(on_rail(0xff261f) > 100, "lamp at score {score}");
    }
}

#[test]
fn distant_signal_does_not_cover_a_second_approach_from_the_same_side() {
    // Both trains approach from the right beyond the visible edge.
    // Each track needs its own light and arrow in the gap in the header.
    let mut g = fixed_scene(43, &[(46, 12., 699), (56, -12., 5), (59, -12., 2169)]);
    g.course.place_stones(55);
    let mut renderer = Renderer::default();
    let frame = renderer.render(&g, PHONE, 720, 1280);
    for (distance, arrows) in [(13, 1550), (16, 1000)] {
        assert!(on_track(&frame, distance, 0xc92244) > arrows);
        assert!(on_track(&frame, distance, 0xff261f) > 210);
    }
    assert_eq!(on_track(&frame, 14, 0xc92244), 0);
}

#[test]
fn warnings_wait_until_they_clear_the_status_bar() {
    for speed in [TRAIN_SPEED, -TRAIN_SPEED] {
        let g = fixed_scene(14, &[(31, speed, 105)]);
        let frame = Renderer::default().render(&g, PHONE, 720, 1280);
        let status = (720. * PHONE.top / PHONE.w).floor() as usize;
        for color in [0xc92244, 0xff261f] {
            assert_eq!(pixel_count(&frame[..status * 720 * 4], color), 0);
        }
    }
}

#[test]
fn three_left_approaches_remain_distinct_at_the_horizon() {
    let mut g = fixed_scene(
        37,
        &[
            (46, 12., 2737),
            (49, 12., 1008),
            (51, -12., 4181),
            (53, 12., 72),
        ],
    );
    g.course.place_stones(48);
    for row in [46, 49, 53] {
        let lane = g.course.lane(row);
        assert!(lane.speed > 0. && lane.clock(g.time) < crate::course::CLEAR);
    }
    let frame = Renderer::default().render(&g, PHONE, 720, 1280);
    // The nearest board stays on the mast. The other two repeat on
    // their own track, clear of the intervening green-lit approach.
    let near = (244..316)
        .map(|row| {
            let start = (row * 720 + 160) * 4;
            pixel_count(&frame[start..start + 160 * 4], 0xc92244)
        })
        .sum::<usize>();
    assert!(near > 1300, "only {near} board pixels at the nearest post");
    for (row, lamp) in [(49, 0xa42e34), (53, 0xff261f)] {
        assert!(on_track(&frame, row - g.score, 0xc92244) > 700, "row {row}");
        assert!(on_track(&frame, row - g.score, lamp) > 100, "row {row}");
    }
    assert_eq!(on_track(&frame, 51 - g.score, 0xc92244), 0);
}

#[test]
fn water_landing_freezes_on_pause_and_releases_on_a_buffered_jump() {
    use crate::course::{HOP, STEP};
    let mut g = fixed_scene(0, &[]);
    g.course.place_logs(1);
    g.course.place_stones(2);
    g.command(Direction::Up);
    g.advance(HOP + 50);
    let dip = river::rider_lift(&g, None);
    assert!(dip < 0.);
    g.pause();
    g.advance(900);
    g.resume();
    g.advance(3000);
    assert_eq!(river::rider_lift(&g, None), dip);

    g.command(Direction::Up);
    g.advance(STEP - HOP - 50);
    let leaving = river::rider_lift(&g, None);
    assert!(leaving < 0.);
    assert_eq!(g.takeoff().unwrap().1, 0);
    assert!((g.x - 4.0536).abs() < 1e-10);
    g.advance(HOP / 2);
    // The log has now sprung back up. The fox follows its own arc.
    assert_eq!(g.height(), 0.5);
    assert!(river::rider_lift(&g, None) > leaving && river::rider_lift(&g, None) < 0.);
    g.advance(HOP / 2);
    assert_eq!((g.x, g.y, g.score), (4., 2., 2));
    assert_eq!(river::rider_lift(&g, None), 0.);
    g.advance(40);
    assert!(river::rider_lift(&g, None) < 0.);
    g.retry();
    assert!(g.water_landing().is_none());
}

#[test]
fn water_landing_moves_rider_and_one_deck_together() {
    use crate::course::HOP;
    let mut renderer = Renderer::default();
    for (kind, dip, rebound, settled) in [(Kind::Logs, 55, 170, 252), (Kind::Stones, 42, 130, 190)]
    {
        let place = |g: &mut Game| match kind {
            Kind::Logs => g.course.place_logs(1),
            _ => g.course.place_stones(1),
        };
        let mut rider = fixed_scene(0, &[]);
        let mut control = fixed_scene(0, &[]);
        // Add the control deck just after touchdown. Both runs have the
        // same camera, drift and landing pose. Only one landed on a deck.
        place(&mut rider);
        for g in [&mut rider, &mut control] {
            // Land near the trailing end just before the pattern wraps.
            // By rebound the log no longer covers the original column.
            if kind == Kind::Logs {
                g.x = 1.;
            }
            g.time = PERIOD - HOP - 25;
            g.command(Direction::Up);
            g.advance(HOP);
        }
        place(&mut control);
        for age in [0, dip, rebound, settled - 1, settled] {
            for g in [&mut rider, &mut control] {
                g.advance(PERIOD - 25 + age - g.time);
            }
            let mut draw = |g: &Game| {
                let mut c = board(&mut renderer);
                c.ratio = 3.;
                c.surface = Pixmap::new(1080, 1920).unwrap();
                c.time = g.time;
                c.world(g, PHONE, None, &[]);
                c.surface
            };
            let a = draw(&rider);
            let b = draw(&control);
            if age == 0 || age == settled {
                assert!(a == b, "{kind:?} at {age} ms");
                continue;
            }
            if age == settled - 1 {
                // Less than 0.002 pixels of motion remain. Switching
                // rasterizers here used to flash the entire outline.
                let changed = a
                    .data()
                    .iter()
                    .zip(b.data())
                    .filter(|(u, v)| u.abs_diff(**v) > 16)
                    .count();
                assert!(changed < 20, "{kind:?} changed {changed} channels");
                continue;
            }
            // With the camera fixed, read the top of the ears and the
            // front edge of the pale stone or golden timber at native size.
            let edges = |surface: &Pixmap| {
                let (column, head) = if kind == Kind::Logs {
                    (330, 205..316)
                } else {
                    (483, 440..550)
                };
                let ears = (950..1160)
                    .find(|&y| {
                        head.clone()
                            .any(|x| surface.pixel(x, y).unwrap().alpha() > 200)
                    })
                    .unwrap();
                let deck = (1050..1210)
                    .rev()
                    .find(|&y| {
                        let p = surface.pixel(column, y).unwrap();
                        p.blue() > 215 && p.green() > 140
                    })
                    .unwrap();
                (ears as i32, deck as i32)
            };
            let (ears, deck) = edges(&a);
            let (rest_ears, rest_deck) = edges(&b);
            let movement = ears - rest_ears;
            assert!(
                if age == dip {
                    movement >= 6
                } else {
                    movement <= -2
                },
                "{kind:?} at {age} ms: {movement}"
            );
            assert!(
                movement.abs_diff(deck - rest_deck) <= 1,
                "{kind:?} at {age} ms: {movement}, deck {}",
                deck - rest_deck
            );
            assert!(
                a.pixels()
                    .chunks(1080)
                    .zip(b.pixels().chunks(1080))
                    .all(|(a, b)| a[630..] == b[630..]),
                "neighbor moved"
            );
        }
    }
}

#[test]
fn moving_current_leaves_the_shoreline_intact() {
    let mut g = Game::new(1_797_870_711_069_136_844, Default::default());
    g.course.prepare(15);
    g.y = 15.;
    let mut renderer = Renderer::default();
    for time in [12540, 13440, 16300] {
        g.time = time;
        let frame = renderer.frame(&g, PHONE, 1080, 2342);
        // Follow the unobstructed far shore to the left of the first
        // stone. A drifting streak used to cut a moving hole in this line.
        for x in 80..150 {
            let y = 2342. * 0.665 + (x as f64 + 0.5 - 540.) * SLOPE - 3. * PITCH * 2.379;
            let i = (y as usize * 1080 + x) * 4;
            assert_eq!(&frame[i..i + 3], &[0xd8, 0xd9, 0x64], "x={x}, t={time}");
        }
    }
}

#[test]
fn single_row_wakes_stay_between_both_banks_through_a_full_cycle() {
    let mut g = fixed_scene(0, &[]);
    g.course.place_logs(1);
    let mut renderer = Renderer::default();
    let mut c = board(&mut renderer);
    let (u, v) = c.project(4., 1., 0.);
    for time in (0..900).step_by(50) {
        g.time = time;
        c.time = time;
        c.surface.data_mut().fill(0);
        c.current(&g, 1, g.course.lane(1));
        assert!(pixel_count(c.surface.data(), 0xaafaf0) > 0);
        // Invert the screen-space slope. Allow a half-pixel of coverage
        // on both axes at a filtered edge of the projected row.
        let fringe = (1. + SLOPE) * 0.5;
        for (i, p) in c.surface.pixels().iter().enumerate() {
            if p.alpha() != 0 {
                let dx = (i % 360) as f64 + 0.5 - u;
                let dy = (i / 360) as f64 + 0.5 - v - dx * SLOPE;
                assert!(
                    dy >= -0.357 * PITCH - fringe && dy <= 0.412 * PITCH + fringe,
                    "wake outside channel at {time} ms: {dy}"
                );
            }
        }
    }
}

#[test]
fn splashes_stay_behind_the_log_stone_and_near_bank() {
    use crate::game::IMPACT_MS;
    // Compare the impact against the very same moving river with its
    // splash expired. Check the opaque surfaces as well as open water.
    let mut renderer = Renderer::default();
    for kind in [Kind::Logs, Kind::Stones, Kind::Bank] {
        let (mut g, cause, material) = match kind {
            Kind::Logs | Kind::Stones => {
                let mut g = fixed_scene(0, &[]);
                let cap = if kind == Kind::Logs {
                    g.course.place_logs(1);
                    0xf4a75e
                } else {
                    g.course.place_stones(1);
                    0xe6edd6
                };
                g.x = 5.;
                g.command(Direction::Up);
                g.advance(crate::course::HOP);
                assert_eq!(g.mode, Mode::Impact(Cause::Water, IMPACT_MS));
                (g, Cause::Water, cap)
            }
            _ => {
                // The tree on the near bank covers the point where the
                // current carries the rider out of the playable strip.
                let mut g = Game::new(1_797_870_711_069_136_844, Default::default());
                g.course.prepare(16);
                g.x = crate::course::RIGHT;
                g.y = 16.;
                g.time = 18773;
                (g, Cause::Drift, 0x57da8d)
            }
        };
        let start = g.time;
        for age in [100, 180, 330, 430] {
            g.time = start + age;
            g.mode = Mode::Impact(cause, 0);
            let clear = renderer.render(&g, PHONE, 720, 1280);
            g.mode = Mode::Impact(cause, IMPACT_MS - age);
            let splash = renderer.frame(&g, PHONE, 720, 1280);
            let mut surface = 0;
            let mut covered = 0;
            let mut visible = 0;
            let opaque = (0xff000000_u32 | material).to_le_bytes();
            for (a, b) in clear
                .as_chunks::<4>()
                .0
                .iter()
                .zip(splash.as_chunks::<4>().0)
            {
                if *a == opaque {
                    surface += 1;
                    covered += usize::from(a != b);
                }
                visible += usize::from(a != b);
            }
            assert!(surface > 100, "missing {kind:?}");
            assert_eq!(covered, 0, "{kind:?} at {age} ms");
            assert!(visible > 15, "missing splash at {age} ms for {kind:?}");
        }
    }
}

#[test]
fn water_is_visible_around_the_bevels_of_the_first_stone() {
    // At the first river a rectangular shadow used to fill both
    // exposed corners on the near side of the stone in column zero.
    let mut g = fixed_scene(13, &[]);
    g.course.place_logs(16);
    g.course.place_stones(17);
    let frame = Renderer::default().render(&g, PHONE, 720, 1280);
    let pixel = |x: usize, y: usize| {
        let p = (y * 720 + x) * 4;
        u32::from_le_bytes(frame[p..p + 4].try_into().unwrap()) & 0xffffff
    };
    assert_eq!(pixel(163, 590), 0xe6edd6, "stone cap");
    for (x, y, reference) in [
        (148, 606, pixel(140, 605)), // shaded verge
        (148, 604, pixel(140, 605)),
        (204, 623, pixel(214, 617)), // inside the strip
        (207, 621, pixel(214, 617)),
    ] {
        assert_eq!(pixel(x, y), reference, "water at ({x},{y})")
    }
    assert_ne!(
        pixel(206, 616),
        pixel(214, 617),
        "cast shadow beside the rim"
    );
}

#[test]
fn packing_keeps_four_tap_filtering_at_sparse_edges_and_clipped_rows() {
    let mut layer = Pixmap::new(64, 128).unwrap();
    for (x, y, color) in [
        (0, 0, 0xff887766u32),
        (30, 57, 0x80254117),
        (31, 57, 0xfffc8139),
        (31, 58, 0x5a122452),
        (32, 105, 0xff125887),
        (63, 127, 0xffb76355),
    ] {
        let i = (y * 64 + x) * 4;
        layer.data_mut()[i..i + 4].copy_from_slice(&color.to_le_bytes());
    }
    let image = Figure::new(layer.clone());
    assert!(image.storage_bytes() < layer.data().len() / 5);
    let mut mask = stamp::TrafficMask::default();
    // Use the unpacked, row-major bytes as an independent scalar oracle.
    for offset in [
        (0., 0.),
        (0.25, 0.5),
        (-14.31, -52.17),
        (-31.82, -57.65),
        (38.1, 73.31),
    ] {
        let mut screen = Pixmap::new(69, 131).unwrap();
        let prep = stamp::prepare(&image, offset);
        stamp::draw(&mut screen, &image, &prep);
        // Moving from one band to the next must clear the previous van.
        for top in [0, 55, 71] {
            mask.clear(13, 48, 60);
            mask.add(&image, prep, top, 60);
            for y in 0..60 {
                for x in 13..48 {
                    let alpha = screen.data()[((top + y) * 69 + x) * 4 + 3];
                    assert_eq!(mask.alpha(x, y), u32::from(alpha));
                }
            }
        }
        for (i, actual) in screen.data().iter().enumerate() {
            let x = (i / 4 % 69) as f64 - offset.0;
            let y = (i / 4 / 69) as f64 - offset.1;
            if !(0.0..63.).contains(&x) || !(0.0..127.).contains(&y) {
                assert_eq!(*actual, 0);
                continue;
            }
            let at = (y as usize * 64 + x as usize) * 4 + i % 4;
            let channel = |j: usize| u32::from(layer.data()[j]);
            let lerp = |a: u32, b: u32, t: f64| {
                let w = (t.fract() * 256.).round() as u32;
                (a * (256 - w) + b * w + 128) / 256
            };
            let horizontal = |j| lerp(channel(j), channel(j + 4), x);
            assert_eq!(
                u32::from(*actual),
                lerp(horizontal(at), horizontal(at + 256), y)
            );
        }
    }
}

#[test]
fn subpixel_motion_does_not_leave_a_dark_fringe_on_a_matching_background() {
    let mut layer = Pixmap::new(12, 12).unwrap();
    for (i, pixel) in layer
        .data_mut()
        .as_chunks_mut::<4>()
        .0
        .iter_mut()
        .enumerate()
    {
        // Premultiplied white over white stays white at every coverage.
        pixel.fill((i * 37 % 256) as u8)
    }
    let image = Figure::new(layer);
    for y in [-3.6, 1.21, 8.9] {
        let mut screen = Pixmap::new(16, 16).unwrap();
        screen.data_mut().fill(255);
        for i in 0..16 {
            let offset = (1. + i as f64 / 16., y);
            stamp::draw(&mut screen, &image, &stamp::prepare(&image, offset));
            assert!(screen.data().iter().all(|v| *v == 255), "offset {offset:?}");
        }
    }
}

#[test]
fn vehicle_shadows_finish_crossing_the_verge_before_culling() {
    use crate::course::Body;
    let mut renderer = Renderer::default();
    for len in [1.4, 2.6, 12.] {
        for direction in [-1., 1.] {
            let mut c = board(&mut renderer);
            let mut pixels = vec![];
            let width = if len == 12. { 3. } else { len };
            let half = width * 0.5 * SPAN + 8.;
            for delta in [0.01, -0.01, -23.99] {
                let x = (-half + delta - c.project(0., 0., 0.).0) / SPAN - (len - width) * 0.5;
                c.surface.data_mut().fill(255);
                c.vehicle(Body { x, len, paint: 1 }, 0., direction);
                pixels.push(
                    c.surface
                        .data()
                        .as_chunks::<4>()
                        .0
                        .iter()
                        .filter(|p| p[0] != 255)
                        .count(),
                );
            }
            let still_visible = pixels[0] > 0 && pixels[1] * 10 >= pixels[0] * 9;
            assert!(
                still_visible && pixels[2] == 0,
                "at the verge: {len} {direction} {pixels:?}"
            );
        }
    }
}
#[test]
fn recorded_band_render_matches_direct_canvas_bit_for_bit() {
    let mut g = Game::new(7, Default::default());
    g.started = true;
    g.score = 15;
    g.course.prepare(g.score);
    g.y = 15.;
    g.x = 4.;
    let phase = g.course.lane(31).clock(0);
    g.time = (PERIOD * 2 - phase) % PERIOD + 250;
    let layout = Layout {
        w: 360.,
        h: 640.,
        top: 24.,
        bottom: 48.,
    };
    let mut r_rec = Renderer::default();
    let mut r_dir = Renderer::default();
    // Advance through a moving hop sequence so moving terrain, fox, signals,
    // and straddling strokes/circles are all exercised across band edges.
    for step in 0..55 {
        if g.height() == 0. && g.squash() == 0. && g.mode == Mode::Play {
            g.command(Direction::Up);
        }
        g.advance(16);
        let rec = r_rec.render(&g, layout, 720, 1280);
        let mut c = Canvas {
            renderer: &mut r_dir,
            surface: Pixmap::new(720, 1280).unwrap(),
            record: None,
            ratio: 2.,
            scale: 360. / layout.w,
            height: 640.,
            camera: g.camera(),
            look_ahead: LOOK_AHEAD,
            middle: 4.,
            crowded: false,
            time: g.time,
        };
        c.terrain(&g);
        c.world(&g, layout, None, &[]);
        c.hud(&g, layout, &Updates::default());
        let dir = c.surface.take();

        assert!(rec == dir, "band seam at step {step}");
    }

    // Verify `frame` (reused internal framebuffer) matches `render`
    // bit-for-bit across play, pause, confirm, and small single-threaded surfaces.
    let mut r_reused = Renderer::default();
    let mut r_owned = Renderer::default();
    for mode in [Mode::Play, Mode::Pause, Mode::Confirm] {
        g.mode = mode;
        let a = r_reused.frame(&g, layout, 720, 1280);
        let b = r_owned.render(&g, layout, 720, 1280);
        assert!(a == b, "reused vs owned mismatch in {mode:?}");
    }
    let small_a = r_reused.frame(&g, layout, 180, 320);
    let small_b = r_owned.render(&g, layout, 180, 320);
    assert!(
        small_a == small_b,
        "small viewport reused vs owned mismatch"
    );
}

#[test]
fn reused_surface_clears_translucent_pixels_above_the_course() {
    let layout = Layout {
        w: 411.4,
        h: 411.4 * 853. / 480.,
        ..PHONE
    };
    let mut renderer = Renderer::default();
    for n in 0..=1 {
        let mut game = Game::new(5_393_124_892_808 + n * 35977, Default::default());
        game.score = 5 * n as i32;
        game.y = game.score as f64;
        game.started = true;
        game.course.prepare(game.score);
        game.time = 20400 + n * 131;
        if n == 1 {
            game.command(Direction::Up);
            game.advance(128);
        }
        let fresh = Renderer::default().render(&game, layout, 480, 853);
        let reused = renderer.frame(&game, layout, 480, 853);
        assert!(reused == fresh, "top edge retained the previous frame");
    }
}

#[test]
fn signal_edge_keeps_its_subpixel_coverage_at_full_resolution() {
    // Sample the roof of the right-hand signal where its bevel meets
    // grass. A nearest-neighbour stamp loses the intermediate coverage.
    let mut game = Game::new(1_797_870_711_069_136_844, Default::default());
    game.score = 30;
    game.y = 30.;
    game.started = true;
    game.course.prepare(30);
    game.time = 21186;
    let layout = Layout {
        w: 411.4,
        h: 411.4 * 2342. / 1080.,
        ..PHONE
    };
    let image = Renderer::default().render(&game, layout, 1080, 2342);
    let ix = (1486 * 1080 + 837) * 4;
    assert_eq!(&image[ix..ix + 8], &[112, 137, 99, 255, 118, 102, 76, 255]);
}

#[test]
fn bloody_impacts_render_at_contact_through_retry_without_leaking_between_runs() {
    use crate::game::BLOODY_MS;
    let mut renderer = Renderer::default();
    let mut shots = vec![];
    for (cause, speed, x) in [
        (Cause::Traffic, 5., 4.),
        (Cause::Train, -12., 3.),
        (Cause::Water, 0., 4.),
        (Cause::Drift, -0.9, -0.5),
        (Cause::Drift, 0.9, 8.5),
    ] {
        let mut g = Game::new(7, Default::default());
        g.x = x;
        g.started = true;
        g.bloody = true;
        g.impact_speed = speed;
        let burst = cause.burst_ms();
        for age in [
            0,
            burst / 2,
            burst,
            burst + 1,
            burst + 140,
            burst + 325,
            812,
            960,
            1199,
            1200,
        ] {
            g.mode = Mode::Impact(cause, BLOODY_MS);
            g.time = 4000;
            g.advance(age);
            let shot = renderer.frame(&g, PHONE, 360, 640);
            if age == burst + 140 {
                assert!(pixel_count(shot, 0xff292e) > 30, "no spray for {cause:?}");
                assert!(shots.iter().all(|old: &Vec<u8>| old.as_slice() != shot));
                shots.push(shot.to_vec());
            }
            if age == 1200 {
                assert_eq!(g.mode, Mode::Result(cause));
                assert!(pixel_count(shot, 0xab1234) > 4000);
            }
        }
        g.retry();
        let fresh = renderer.frame(&g, PHONE, 360, 640);
        assert!(pixel_count(fresh, 0xab1234) > 500);
        assert!(fresh == Renderer::default().render(&g, PHONE, 360, 640));
        g.bloody = false;
        let normal = renderer.frame(&g, PHONE, 360, 640);
        assert!(normal == Renderer::default().render(&g, PHONE, 360, 640));
        assert_eq!(pixel_count(normal, 0xab1234), 0);
    }
}

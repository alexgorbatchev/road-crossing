use super::*;
use crate::input::{DuoStage, Event, Phase, Touch};

fn tap(s: &mut Session, x: f64, y: f64) {
    for phase in [Phase::Down, Phase::Up] {
        s.handle(Event::Touch(Touch {
            id: 1,
            phase,
            x,
            y,
            time: 0,
        }));
    }
}

fn unfolded() -> Session {
    let mut session = Session::new(Game::new(1234, Default::default()));
    session.resize(800., 820.);
    session.handle(Event::Insets(36., 48.));
    session
}

fn board_pixels(renderer: &mut Renderer, s: &Session, side: usize) -> Vec<u8> {
    let image = renderer.board(s, side, 360, 738);
    assert!(image.as_chunks::<4>().0.iter().all(|p| p[3] == 255));
    image.to_vec()
}

#[test]
fn race_boards_share_terrain_but_keep_their_own_uniform_header_and_ready_state() {
    let mut s = unfolded();
    let mut renderer = Renderer::default();
    let solo = renderer.board(&s, 0, 720, 738).to_vec();
    tap(&mut s, 580., 80.);
    tap(&mut s, 400., 505.);
    let left = board_pixels(&mut renderer, &s, 0);
    let right = board_pixels(&mut renderer, &s, 1);
    let row = 360 * 4;
    for y in 0..738 {
        let edge = 0xff0d203bu32.to_le_bytes();
        assert_eq!(&left[(y + 1) * row - 4..(y + 1) * row], &edge);
        assert_eq!(&right[y * row..y * row + 4], &edge);
        if (100..390).contains(&y) {
            let span = y * row + 8..(y + 1) * row - 8;
            assert!(
                left[span.clone()] == right[span],
                "mismatched terrain at y={y}"
            );
        }
    }
    assert!(left[..100 * row] != right[..100 * row]);
    assert!(
        left[410 * row..520 * row]
            .chunks_exact(row)
            .zip(right[410 * row..520 * row].chunks_exact(row))
            .any(|(a, b)| a[100 * 4..260 * 4] != b[100 * 4..260 * 4])
    );
    tap(&mut s, 140., 610.);
    let ready = board_pixels(&mut renderer, &s, 0);
    assert!(left[..550 * row] == ready[..550 * row]);
    assert!(left != ready);
    assert!(right == board_pixels(&mut renderer, &s, 1));
    s.handle(Event::Back);
    assert!(solo == renderer.board(&s, 0, 720, 738));
}

#[test]
fn race_overlays_follow_both_scores_and_survive_display_and_cache_changes() {
    let mut s = unfolded();
    let mut renderer = Renderer::default();
    tap(&mut s, 580., 80.);
    tap(&mut s, 400., 505.);
    tap(&mut s, 180., 520.);
    tap(&mut s, 580., 520.);
    let countdown = board_pixels(&mut renderer, &s, 1);
    s.advance(3000);
    let running = board_pixels(&mut renderer, &s, 1);
    assert!(countdown != running);
    s.handle(Event::Back);
    let paused = board_pixels(&mut renderer, &s, 1);
    assert!(paused != running);
    s.resize(412., 892.);
    let cover = renderer.board(&s, 0, 360, 780).to_vec();
    tap(&mut s, 206., 565.);
    assert!(cover != renderer.board(&s, 0, 360, 780));
    s.handle(Event::Back);
    s.resize(800., 820.);
    renderer.release_frame();
    assert!(paused == board_pixels(&mut renderer, &s, 1));
    let mut frames = Vec::new();
    for (stage, score) in [
        (DuoStage::Running, 4),
        (DuoStage::Finished, 4),
        (DuoStage::Finished, 3),
        (DuoStage::Finished, 2),
    ] {
        let race = s.duo.as_mut().unwrap();
        race.stage = stage;
        race.players[0].mode = Mode::Result(Cause::Traffic);
        race.players[0].score = score;
        race.players[1].mode = Mode::Play;
        race.players[1].score = 3;
        for side in 0..2 {
            let image = board_pixels(&mut renderer, &s, side);
            assert!(image == board_pixels(&mut Renderer::default(), &s, side));
            assert!(!frames.contains(&image));
            frames.push(image);
        }
    }
}

fn shared() -> Session {
    let mut s = unfolded();
    tap(&mut s, 580., 80.);
    tap(&mut s, 400., 410.);
    assert_eq!(s.duo.as_ref().unwrap().mode, DuoMode::Coop);
    s
}

fn team_frame(r: &mut Renderer, s: &Session) -> Vec<u8> {
    let (w, h) = (s.layout.w as u32, s.layout.h as u32);
    let frame = r.board(s, 0, w, h);
    assert!(frame.as_chunks::<4>().0.iter().all(|p| p[3] == 255));
    frame.to_vec()
}

#[test]
fn a_partner_behind_a_passing_van_stays_visible_through_the_roof() {
    let mut s = shared();
    let d = s.duo.as_mut().unwrap();
    d.stage = DuoStage::Running;
    // The same van and instant as the solo depth-order regression.
    for (i, g) in d.players.iter_mut().enumerate() {
        let role = g.role;
        *g = Game::new(1_797_827_409_159_492_234, Default::default());
        g.role = role;
        g.started = true;
        g.x = [0., 4.][i];
        g.y = 4.;
        g.score = 4;
        g.course.prepare(4);
        g.time = 5637;
    }
    let mut renderer = Renderer::default();
    let here = team_frame(&mut renderer, &s);
    s.duo.as_mut().unwrap().players[1].x = 8.;
    let away = team_frame(&mut renderer, &s);
    // On the white section of the roof, the cutaway should still read
    // as one silhouette, including the white tail.
    let distinct = (480..503)
        .flat_map(|y| (374..426).map(move |x| (y * 800 + x) * 4))
        .filter(|&i| {
            away[i..i + 3].iter().all(|&c| c >= 228)
                && away[i + 1].saturating_sub(here[i + 1]) >= 80
        })
        .count();
    assert!(
        distinct > 180,
        "only {distinct} high contrast pixels on white"
    );
    let changed = (487..499)
        .flat_map(|y| (388..412).map(move |x| (y * 800 + x) * 4))
        .filter(|&i| here[i..i + 4] != away[i..i + 4])
        .count();
    assert!(
        changed > 30,
        "only {changed} visible pixels at the rabbit's feet"
    );
}

#[test]
fn floating_navigation_has_contrast_above_the_taskbar_on_both_boards() {
    let mut s = shared();
    let mut renderer = Renderer::default();
    for width in [800, 400] {
        if width == 400 {
            s = unfolded();
            tap(&mut s, 580., 80.);
            tap(&mut s, 400., 505.);
        }
        s.duo.as_mut().unwrap().stage = DuoStage::Running;
        let image = renderer.board(&s, 0, width, 820);
        // White navigation glyphs float 10–30 dp above the inset.
        let row = width as usize * 4;
        let strip = &image[742 * row..762 * row];
        assert!(
            strip
                .as_chunks::<4>()
                .0
                .iter()
                .all(|p| p[0].max(p[1]).max(p[2]) < 150)
        );
    }
}

#[test]
fn countdown_leaves_the_shared_course_clear_at_both_aspect_limits() {
    for (w, h) in [(800, 600), (600, 800), (804, 828)] {
        let mut s = shared();
        s.resize(w as f64, h as f64);
        let mut r = Renderer::default();
        let lobby = team_frame(&mut r, &s);
        tap(&mut s, 120., 420.);
        tap(&mut s, 540., 420.);
        let counting = team_frame(&mut r, &s);
        s.advance(3000);
        let running = team_frame(&mut r, &s);
        assert!(lobby != running);
        // Android's floating navigation buttons can occupy another
        // 48 dp above the advertised taskbar inset.
        let navigation = ((h - 48 - 48) * w * 4) as usize;
        assert!(lobby[navigation..] == running[navigation..]);
        let mid = (w * h * 4 / 3) as usize..(w * h * 4 * 3 / 4) as usize;
        // Only the uniform dim layer may cover the players during countdown.
        let mut c = board(&mut r);
        c.surface =
            Pixmap::from_vec(running.clone(), tiny_skia::IntSize::from_wh(w, h).unwrap()).unwrap();
        c.dim(0., h as f64, 92);
        assert!(c.surface.data()[mid.clone()] == counting[mid]);
        assert!(running == team_frame(&mut Renderer::default(), &s));
        s.handle(Event::Back);
        let paused = team_frame(&mut r, &s);
        assert!(paused != running);
        s.resize(412., 892.);
        let closed = team_frame(&mut r, &s);
        assert!(closed == team_frame(&mut Renderer::default(), &s));
        s.resize(w as f64, h as f64);
        assert!(paused == team_frame(&mut r, &s));
    }
}

#[test]
fn water_supports_bounce_independently_and_a_shared_log_carries_both_riders() {
    let mut r = Renderer::default();
    for shared_log in [false, true] {
        let mut s = shared();
        for (i, g) in s.duo.as_mut().unwrap().players.iter_mut().enumerate() {
            g.x = [2., 4.][i];
            g.course.place_tracks(&[]);
            if shared_log {
                g.course.place_logs(1);
            } else {
                g.course.place_stones(1);
            }
        }
        tap(&mut s, 180., 510.);
        tap(&mut s, 660., 510.);
        s.advance(3000);
        tap(&mut s, 180., 510.);
        s.advance(100);
        tap(&mut s, 660., 510.);
        s.advance(237);
        let [a, b] = &s.duo.as_ref().unwrap().players;
        let (fox, rabbit) = (river::rider_lift(a, Some(b)), river::rider_lift(b, Some(a)));
        assert!(rabbit < 0.);
        if shared_log {
            assert_eq!(fox, rabbit);
            assert!(river::rider_lift(a, None) > 0.);
        } else {
            assert!(fox > 0.);
        }
        let image = team_frame(&mut r, &s);
        assert_eq!(r.figures.contains_key(&Asset::WaterLanding(0)), !shared_log);
        assert!(r.figures.contains_key(&Asset::WaterLanding(1)));
        assert!(image == team_frame(&mut Renderer::default(), &s));
        s.advance(285);
        assert!(image != team_frame(&mut r, &s));
        assert!(
            !r.figures
                .keys()
                .any(|k| matches!(k, Asset::WaterLanding(_)))
        );
    }
}

#[test]
fn shared_header_tracks_the_last_safe_landing_and_releases_the_solo_cache() {
    let mut r = Renderer::default();
    let solo = team_frame(&mut r, &unfolded());
    let mut s = shared();
    let initial = team_frame(&mut r, &s);
    let d = s.duo.as_mut().unwrap();
    d.players[0].score = 15;
    d.players[0].level_until = 950;
    assert!(initial == team_frame(&mut r, &s));
    let d = s.duo.as_mut().unwrap();
    d.players[1].score = 15;
    d.players[1].level_until = 1320;
    d.stage = DuoStage::Running;
    d.players[1].started = true;
    assert_eq!(d.team_progress().level_until, 1320);
    let level = team_frame(&mut r, &s);
    assert!(level != initial);
    assert!(level == team_frame(&mut Renderer::default(), &s));
    s.duo.as_mut().unwrap().stage = DuoStage::Finished;
    assert!(team_frame(&mut r, &s) != level);
    s.handle(Event::Back);
    assert!(solo == team_frame(&mut r, &s));
}

#[test]
fn the_surviving_rider_and_log_stop_together_while_the_other_player_splashes() {
    let mut s = shared();
    for g in &mut s.duo.as_mut().unwrap().players {
        g.course.place_tracks(&[]);
        g.course.place_logs(1);
    }
    tap(&mut s, 180., 510.);
    tap(&mut s, 660., 510.);
    s.advance(3000);
    // Fox rides the log. The rabbit lands short of the next one.
    tap(&mut s, 180., 510.);
    s.advance(500);
    tap(&mut s, 660., 510.);
    s.advance(200);
    assert_eq!(s.duo.as_ref().unwrap().stage, DuoStage::Finishing);
    let mut r = Renderer::default();
    let before = team_frame(&mut r, &s);
    s.advance(345);
    let after = team_frame(&mut r, &s);
    assert!(after != before);
    for (a, b) in before.as_chunks::<3200>().0[425..551]
        .iter()
        .zip(&after.as_chunks::<3200>().0[425..551])
    {
        assert!(a[192 * 4..370 * 4] == b[192 * 4..370 * 4]);
    }
}

#[test]
fn a_partner_prompt_keeps_the_leading_rabbit_visible_in_landscape() {
    let mut s = shared();
    s.resize(800., 600.);
    tap(&mut s, 170., 320.);
    tap(&mut s, 620., 320.);
    s.advance(3000);
    for g in &mut s.duo.as_mut().unwrap().players {
        g.course.place_tracks(&[]);
    }
    let rabbit = &mut s.duo.as_mut().unwrap().players[1];
    rabbit.y = 6.;
    rabbit.x = 0.;
    let mut r = Renderer::default();
    tap(&mut s, 620., 320.);
    s.advance(125);
    let after = team_frame(&mut r, &s);
    let rabbit = &mut s.duo.as_mut().unwrap().players[1];
    assert!(rabbit.wait_until > rabbit.time);
    rabbit.wait_until = 0;
    let before = team_frame(&mut r, &s);
    // At maximum separation the rabbit's ears are just below the HUD.
    for row in 173..231 {
        let head = (row * 800 + 274) * 4..(row * 800 + 333) * 4;
        assert!(
            before[head.clone()] == after[head],
            "prompt overlaps row {row}"
        );
    }
    assert!(before != after);
}

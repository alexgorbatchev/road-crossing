use super::*;
use crate::input::{Event, Phase, RaceStage, Touch};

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
        (RaceStage::Running, 4),
        (RaceStage::Finished, 4),
        (RaceStage::Finished, 3),
        (RaceStage::Finished, 2),
    ] {
        let race = s.race.as_mut().unwrap();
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

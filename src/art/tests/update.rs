//! The update card has to hold any release notes on any screen.
use super::*;
use crate::{
    input::{Event, Phase, Session, Touch},
    update::{State, Update},
};

fn session(w: f64, h: f64, state: State) -> Session {
    let mut s = Session::new(Game::new(7, Default::default()));
    s.resize(w, h);
    s.handle(Event::Insets(39., 48.));
    s.handle(Event::Update(state));
    s
}
fn open(s: &mut Session) {
    let Rect(x, y, w, h) = s.layout.update();
    for phase in [Phase::Down, Phase::Up] {
        s.handle(Event::Touch(Touch {
            id: 0,
            phase,
            x: x + w * 0.5,
            y: y + h * 0.5,
            time: 0,
        }));
    }
}
fn draw(s: &Session) -> Vec<u8> {
    let (w, h) = (s.layout.w as u32, s.layout.h as u32);
    Renderer::default().board(s, 0, w, h).to_vec()
}
/// The rows that contain a color.
fn rows(frame: &[u8], w: usize, color: Color) -> Option<(usize, usize)> {
    let found = |row: &[u8]| pixel_count(row, color) > w / 3;
    let rows: Vec<_> = frame.chunks(w * 4).map(found).collect();
    Some((
        rows.iter().position(|x| *x)?,
        rows.iter().rposition(|x| *x)?,
    ))
}
fn offer(notes: String) -> State {
    State::Available(Update {
        version: "1.5.0".into(),
        notes,
        size: 8_000_000,
    })
}

#[test]
fn the_offer_only_adds_a_button_until_it_is_opened() {
    let plain = draw(&session(412., 892., State::Idle));
    let mut s = session(412., 892., offer("• One".into()));
    let button = draw(&s);
    let Rect(x, y, w, h) = s.layout.update();
    let mut changed = 0;
    for (i, (a, b)) in plain
        .as_chunks::<4>()
        .0
        .iter()
        .zip(button.as_chunks::<4>().0)
        .enumerate()
    {
        if a != b {
            changed += 1;
            let (u, v) = ((i % 412) as f64, (i / 412) as f64);
            assert!(u >= x - 3. && u <= x + w + 3. && v >= y - 1. && v <= y + h + 6.);
        }
    }
    assert!(changed > 2000);
    open(&mut s);
    assert!(draw(&s) != button);
}

#[test]
fn long_notes_grow_the_card_without_leaving_the_screen() {
    let note = "• A considerably longer line about foxes and the many roads they cross\n";
    for (w, h) in [(320., 489.), (412., 892.), (791., 820.)] {
        let mut tops = vec![];
        for count in [1, 6, 60] {
            let mut s = session(w, h, offer(note.repeat(count)));
            open(&mut s);
            let (top, bottom) = rows(&draw(&s), w as usize, CREAM).unwrap();
            assert!(top as f64 > s.layout.top && (bottom as f64) < h - s.layout.bottom);
            tops.push(top);
        }
        assert!(tops[0] >= tops[1] && tops[1] >= tops[2]);
        assert!(tops[0] > tops[2]);
    }
}

#[test]
fn the_progress_bar_follows_the_download() {
    let gold = |done| {
        let update = Update {
            size: 8_000_000,
            ..Update::default()
        };
        let mut s = session(412., 892., State::Downloading { update, done });
        open(&mut s);
        pixel_count(&draw(&s), GOLD)
    };
    let filled = [0, 4_000_000, 8_000_000, 9_000_000].map(gold);
    assert!(filled[0] < filled[1] && filled[1] < filled[2]);
    assert_eq!(filled[2], filled[3]);
}

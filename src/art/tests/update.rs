//! The update card has to hold any release notes on any screen.
use super::*;
use crate::{
    input::{Event, Phase, Session, Touch},
    update::{Notes, State, Update},
};

fn session(w: f64, h: f64, state: State) -> Session {
    let mut s = Session::new(Game::new(7, Default::default()));
    s.resize(w, h);
    s.handle(Event::Insets(39., 48.));
    s.handle(Event::Update(state));
    s
}
fn open(s: &mut Session) {
    tap(s, s.layout.update());
}
fn tap(s: &mut Session, Rect(x, y, w, h): Rect) {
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
fn offer(notes: &str) -> State {
    State::Available(Update {
        version: "1.5.0".into(),
        notes: Notes::parse(notes),
        size: 8_000_000,
    })
}

#[test]
fn the_offer_only_adds_a_button_until_it_is_opened() {
    let plain = draw(&session(412., 892., State::Idle));
    let mut s = session(412., 892., offer("• One"));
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
            let mut s = session(w, h, offer(&note.repeat(count)));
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

#[test]
fn the_pause_menu_shows_every_answer_and_the_card_replaces_it() {
    let mut s = session(412., 892., State::Idle);
    s.game.pause();
    let frames = [
        State::Idle,
        State::Checking,
        State::Current,
        State::Unreachable,
        offer("• One"),
    ]
    .map(|state| {
        s.handle(Event::Update(state));
        draw(&s)
    });
    // Only the last row of the menu ever changes.
    let Rect(_, y, _, h) = s.layout.pause_row(3);
    for pair in frames.windows(2) {
        let [a, b] = [0, 1].map(|i| pair[i].chunks(412 * 4));
        let changed: Vec<_> = a
            .zip(b)
            .enumerate()
            .filter(|(_, (a, b))| a != b)
            .map(|(row, _)| row as f64)
            .collect();
        assert!(!changed.is_empty());
        assert!(changed.iter().all(|v| *v >= y - 1. && *v <= y + h + 6.));
    }
    // The shorter card leaves nothing of the menu above it.
    let top = |frame: &[u8]| rows(frame, 412, INK).unwrap().0;
    let menu = top(&frames[0]);
    let button = s.layout.pause_row(3);
    tap(&mut s, button);
    assert!(s.updates.is_open());
    assert!(top(&draw(&s)) > menu);
}

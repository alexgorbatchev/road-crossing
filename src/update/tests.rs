use super::*;
use crate::{
    game::{Direction, Game, Mode},
    input::{Event, Layout, Phase, Rect, Session, Touch},
};

fn release() -> Update {
    Update {
        version: "1.5.0".into(),
        notes: "• Foxes look both ways".into(),
        size: 8_000_000,
    }
}

fn session(state: State) -> Session {
    let mut s = Session::new(Game::new(1234, Default::default()));
    s.resize(412., 892.);
    s.handle(Event::Insets(39., 24.));
    s.handle(Event::Update(state));
    s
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

fn opened(state: State) -> Session {
    let mut s = session(state);
    let button = s.layout.update();
    tap(&mut s, button);
    assert!(s.updates.is_open());
    s
}

#[test]
fn the_offer_waits_for_the_starting_field() {
    let mut s = session(State::Idle);
    let button = s.layout.update();
    assert!(!s.offers_update());
    tap(&mut s, button);
    assert!(s.game.started, "the whole field moves the fox");

    s.handle(Event::Update(State::Available(release())));
    s.advance(300);
    assert!(!s.offers_update());
    let row = s.game.y;
    tap(&mut s, button);
    s.advance(300);
    assert!(!s.updates.is_open() && s.game.y > row);
    s.handle(Event::Back);
    assert_eq!(s.game.mode, Mode::Pause);
    assert!(!s.offers_update());
    s.game.retry();
    assert!(s.offers_update());
}

#[test]
fn the_card_freezes_the_field_until_it_closes() {
    let mut s = opened(State::Available(release()));
    assert!(!s.game.started && !s.animate() && !s.can_leave());
    let time = s.game.time;
    s.advance(500);
    // A tap beside the controls does nothing.
    tap(&mut s, Rect(0., 800., 40., 40.));
    assert_eq!((s.game.time, s.game.started), (time, false));
    assert_eq!(s.updates.take_request(), None);

    let accept = s.layout.button(1);
    tap(&mut s, accept);
    assert_eq!(s.updates.take_request(), Some(Request::Install));
    assert_eq!(s.updates.take_request(), None);
    let leave = s.layout.button(2);
    tap(&mut s, leave);
    assert_eq!(s.updates.take_request(), Some(Request::Cancel));
    assert!(!s.updates.is_open() && s.animate() && s.can_leave());
    s.game.command(Direction::Up);
    s.advance(300);
    assert_eq!(s.game.score, 1);
}

#[test]
fn back_leaves_every_step_except_the_last() {
    for state in [
        State::Available(release()),
        State::Permission(release()),
        State::Downloading {
            update: release(),
            done: 1,
        },
        State::Confirming(release()),
        State::Failed(release(), Reason::Network),
    ] {
        let mut s = opened(state);
        s.handle(Event::Back);
        assert!(!s.updates.is_open());
        assert_eq!(s.updates.take_request(), Some(Request::Cancel));
    }
    let mut s = opened(State::Installing(release()));
    s.handle(Event::Back);
    let leave = s.layout.button(2);
    tap(&mut s, leave);
    assert!(s.updates.is_open());
    assert_eq!(s.updates.take_request(), None);
}

#[test]
fn leaving_the_app_keeps_the_card_and_a_withdrawn_offer_closes_it() {
    let mut s = opened(State::Permission(release()));
    s.handle(Event::Focus(false));
    s.handle(Event::Focus(true));
    s.handle(Event::Update(State::Installing(release())));
    // The renderer draws the card only while the field offers the update.
    assert!(s.updates.is_open() && s.offers_update());
    s.handle(Event::Update(State::Idle));
    assert!(!s.updates.is_open() && !s.offers_update());
}

#[test]
fn each_step_has_its_own_words_and_printable_text() {
    let mut texts = vec![];
    for reason in [
        Reason::Network,
        Reason::Storage,
        Reason::Damaged,
        Reason::Rejected,
        Reason::Blocked,
        Reason::Incompatible,
        Reason::System,
    ] {
        texts.push(State::Failed(release(), reason));
    }
    texts.extend([
        State::Installing(release()),
        State::Confirming(release()),
        State::Permission(release()),
        State::Available(Update {
            notes: "“Don’t”\u{a0}look – 2×… 🦊\n• Second".into(),
            ..release()
        }),
        State::Available(Update {
            notes: " ".into(),
            ..release()
        }),
    ]);
    let mut texts: Vec<_> = texts
        .into_iter()
        .map(|state| opened(state).updates.card().text)
        .collect();
    assert!(texts.iter().all(|t| !t.is_empty()));
    assert!(texts.contains(&"\"Don't\" look - 2x... \n- Second".into()));
    texts.sort();
    texts.dedup();
    assert_eq!(texts.len(), 12);
}

#[test]
fn the_button_stays_clear_of_its_neighbours() {
    for (w, h) in [(320., 489.), (412., 892.), (791., 820.)] {
        let l = Layout {
            w,
            h,
            top: 39.,
            bottom: 24.,
        };
        let (Rect(x, y, width, height), pause, lives) = (l.update(), l.pause(), l.nine_lives());
        assert!(height >= 48. && width >= 48.);
        assert!(x > lives.0 + lives.2 && x + width <= w);
        assert!(y >= pause.1 + pause.3);
    }
}

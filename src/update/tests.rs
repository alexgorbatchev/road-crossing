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
        assert!(s.updates.entry().offered);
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
    let ours = format!("You have version {VERSION}.\n");
    assert!(texts.contains(&format!("{ours}\"Don't\" look - 2x... \n- Second")));
    texts.sort();
    texts.dedup();
    assert_eq!(texts.len(), 12);
}

fn paused(state: State) -> Session {
    let mut s = session(state);
    s.game.command(Direction::Up);
    s.advance(300);
    s.handle(Event::Back);
    assert_eq!(s.game.mode, Mode::Pause);
    s
}

fn labels(s: &Session) -> (String, String) {
    let entry = s.updates.entry();
    (entry.title, entry.detail)
}

#[test]
fn nothing_is_checked_until_the_player_asks() {
    let mut s = paused(State::Idle);
    s.handle(Event::Focus(false));
    s.handle(Event::Focus(true));
    s.advance(1000);
    assert_eq!(s.updates.take_request(), None);
    let ours = format!("Version {VERSION}");
    assert_eq!(labels(&s), ("CHECK FOR UPDATES".into(), ours.clone()));

    let button = s.layout.pause_row(3);
    tap(&mut s, button);
    assert_eq!(s.updates.take_request(), Some(Request::Check));
    s.handle(Event::Update(State::Checking));
    assert_eq!(labels(&s), ("CHECKING...".into(), ours.clone()));
    tap(&mut s, button);
    assert_eq!(s.updates.take_request(), None, "one check at a time");

    for (state, title) in [
        (State::Unreachable, "CHECK FAILED"),
        (State::Current, "UP TO DATE"),
    ] {
        s.handle(Event::Update(state));
        let (found, detail) = labels(&s);
        assert!(found == title && detail.starts_with(&ours));
        assert!(!s.updates.is_open() && !s.offers_update());
        tap(&mut s, button);
        assert_eq!(s.updates.take_request(), Some(Request::Check));
    }
}

#[test]
fn a_new_version_opens_over_the_menu_and_leads_back_to_it() {
    let mut s = paused(State::Checking);
    s.handle(Event::Update(State::Available(release())));
    assert_eq!(
        labels(&s),
        ("UPDATE TO 1.5.0".into(), format!("You have {VERSION}"))
    );
    assert!(s.updates.entry().offered && !s.updates.is_open());
    let button = s.layout.pause_row(3);
    tap(&mut s, button);
    assert!(s.updates.is_open());
    assert_eq!(s.updates.take_request(), None);
    assert!(s.updates.card().text.contains("ends this run"));
    let leave = s.layout.button(2);
    tap(&mut s, leave);
    assert!(!s.updates.is_open());
    assert_eq!(s.game.mode, Mode::Pause);

    // Nothing is lost by updating from the starting field.
    let s = opened(State::Available(release()));
    assert!(!s.updates.card().text.contains("ends this run"));
}

#[test]
fn an_old_answer_does_not_outlast_the_menu() {
    for state in [State::Current, State::Unreachable] {
        let mut s = paused(State::Checking);
        s.handle(Event::Update(state.clone()));
        s.advance(60_000);
        assert_ne!(labels(&s).0, "CHECK FOR UPDATES");
        s.handle(Event::Back);
        s.advance(16);
        assert_eq!(labels(&s).0, "CHECK FOR UPDATES");

        s.handle(Event::Back);
        s.handle(Event::Update(state));
        s.handle(Event::Focus(false));
        assert_eq!(labels(&s).0, "CHECK FOR UPDATES");
    }
    let mut s = paused(State::Available(release()));
    s.handle(Event::Focus(false));
    s.handle(Event::Back);
    s.advance(16);
    assert!(s.updates.is_offered());
}

#[test]
fn the_pause_menu_fits_four_controls() {
    for (w, h) in [(320., 489.), (412., 892.), (791., 820.), (1050., 788.)] {
        let l = Layout {
            w,
            h,
            top: 39.,
            bottom: 24.,
        };
        let header = l.pause_header();
        assert!(header.1 >= l.top + 12. - 1e-9);
        let mut above = header;
        for i in 0..4 {
            let row = l.pause_row(i);
            assert!(row.1 >= above.1 + above.3 && row.3 >= 48.);
            above = row;
        }
        assert!(above.1 + above.3 <= h - l.bottom);
    }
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

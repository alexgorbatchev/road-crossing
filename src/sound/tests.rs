use super::*;
use crate::game::Direction;
use crate::input::{Event, Phase, Touch};

fn rms(samples: &[f32]) -> f32 {
    (samples.iter().map(|v| v * v).sum::<f32>() / samples.len() as f32).sqrt()
}

#[test]
fn each_cue_starts_promptly_is_distinct_and_fades_before_the_next_event() {
    let m = Mixer::default();
    for (i, cue) in CUES.iter().enumerate() {
        let sound = &m.sounds[i];
        assert_eq!(cue.index(), i);
        assert!(rms(&sound[..RATE / 100]) > 0.01, "{cue:?} starts late");
        assert!(
            rms(&sound[sound.len() - 48..]) < 0.005,
            "{cue:?} has a hard tail"
        );
        let limit = if matches!(cue, Gore(_)) {
            crate::game::BLOODY_MS
        } else {
            crate::game::IMPACT_MS
        };
        assert!(sound.len() < RATE * limit as usize / 1000);
        assert!(sound.iter().all(|v| v.abs() < 1.), "{cue:?} clips");
        for other in &m.sounds[..i] {
            assert_ne!(sound[..480], other[..480]);
        }
    }
    assert_eq!(Loss(Cause::Drift).mask(), Loss(Cause::Water).mask());
}

#[test]
fn a_warning_cuts_through_simultaneous_sounds_and_loss_owns_the_mix() {
    let mut m = Mixer::default();
    let bed = Bed {
        left: 1.,
        right: 0.6,
        water: 1.,
        rail: 1.,
    };
    let mut samples = vec![0.; RATE / 5];
    let mask = Hop.mask() | Step.mask() | Best.mask() | Bell.mask() | Tick.mask();
    m.render(mask, bed, &mut samples);
    assert!(samples.iter().all(|s| s.abs() < 1.));
    assert!(m.duck < 0.3);
    assert!(rms(&samples[..RATE / 10]) > 0.1);
    let mut isolated = Mixer::default();
    let mut expected = samples.clone();
    let impact = Loss(Cause::Train).mask();
    m.render(mask | impact, Bed::default(), &mut samples);
    isolated.render(impact, Bed::default(), &mut expected);
    assert_eq!(expected, samples);
}

#[test]
fn callback_consumes_each_event_once_and_resets_on_pause_or_mute() {
    let mut g = Game::new(11, Default::default());
    let bus = Bus::default();
    let mut m = Mixer::default();
    let mut out = [0.; 960];
    g.command(Direction::Up);
    bus.publish(&g);
    bus.read(&mut m, &mut out);
    assert!(rms(&out) > 0.1);
    bus.read(&mut m, &mut out);
    assert_eq!(m.cursors[Hop.index()], 960);
    g.pause();
    bus.publish(&g);
    bus.read(&mut m, &mut out);
    assert_eq!(rms(&out), 0.);
    g.resume();
    g.advance(3000);
    bus.publish(&g);
    bus.read(&mut m, &mut out);
    assert_eq!(rms(&out), 0.);
    g.settings.muted = true;
    g.advance(200);
    bus.publish(&g);
    bus.read(&mut m, &mut out);
    assert_eq!(rms(&out), 0.);
}

#[test]
fn ambience_follows_nearby_lanes_with_stereo_pan_and_train_tail_cutoff() {
    let mut g = Game::new(2, Default::default());
    assert_eq!(Bed::at(&g).packed(), 0);
    g.y = 2.;
    let mut went_left = false;
    let mut went_right = false;
    for t in (0..6500).step_by(50) {
        g.time = t;
        let pan = Bed::at(&g);
        went_left |= pan.left > pan.right;
        went_right |= pan.right > pan.left;
    }
    assert!(went_left && went_right);
    g.y = 16.;
    assert_eq!(Bed::at(&g).water, 1.);
    g.y = 31.;
    g.score = 31;
    g.course.prepare(g.score);
    g.time = 6500 + WARNING - g.course.lane(31).clock(0);
    assert_eq!(Bed::at(&g).rail, 1.);
    g.score = 24;
    g.course.prepare(g.score);
    g.y = 22.;
    assert!(Bed::at(&g).rail > 0.);
    g.score = 31;
    g.course.prepare(g.score);
    g.y = 31.;
    g.time += CLEAR - WARNING;
    assert!(Bed::at(&g).rail < 1.);
    g.mode = Mode::Impact(Cause::Train, 200);
    assert_eq!(Bed::at(&g).packed(), 0);
}

#[test]
fn bloody_impacts_preempt_gameplay_and_stop_on_focus_loss_or_mute() {
    let bus = Bus::default();
    let mut game = Game::new(2, Default::default());
    let mut mixer = Mixer::default();
    for cause in [Cause::Traffic, Cause::Train, Cause::Water, Cause::Drift] {
        let sound = &mixer.sounds[Gore(cause).index()];
        let burst = cause.burst_ms() as usize * RATE / 1000;
        assert!(rms(&sound[burst..burst + RATE / 100]) > 0.1, "{cause:?}");
        let mut out = [0.; 960];
        game.mode = Mode::Impact(cause, crate::game::BLOODY_MS);
        for muted in [true, false] {
            game.cues = vec![Bell, Hop, Gore(cause)];
            game.settings.muted = false;
            bus.publish(&game);
            bus.read(&mut mixer, &mut out);
            assert!(rms(&out) > 0.01);
            assert_eq!(mixer.cursors[Bell.index()], usize::MAX);
            assert_eq!(mixer.cursors[Hop.index()], usize::MAX);
            if muted {
                game.settings.muted = true;
                bus.publish(&game);
            } else {
                bus.silence();
            }
            bus.read(&mut mixer, &mut out);
            assert_eq!(rms(&out), 0.);
            game.cues.clear();
            game.settings.muted = false;
            bus.publish(&game);
            bus.read(&mut mixer, &mut out);
            assert_eq!(rms(&out), 0.);
        }
    }
}

fn two_players(button_y: f64) -> Session {
    let mut s = Session::new(Game::new(77, Default::default()));
    s.resize(800., 820.);
    for (x, y) in [(585., 90.), (400., button_y), (200., 90.), (600., 90.)] {
        for phase in [Phase::Down, Phase::Up] {
            s.handle(Event::Touch(Touch {
                id: 7,
                phase,
                x,
                y,
                time: 50,
            }));
        }
    }
    assert_eq!(s.duo.as_ref().unwrap().stage, DuoStage::Countdown(3000));
    s
}

#[test]
fn simultaneous_coop_hops_are_distinct_in_stereo_and_in_mono() {
    let mut s = two_players(410.);
    s.advance(3000);
    let bus = Soundtrack::default();
    let mut mixers = Default::default();
    let mut out = [0.; 4800];
    for g in &mut s.duo.as_mut().unwrap().players {
        g.cues.clear();
        g.command(Direction::Up);
    }
    assert!(bus.publish(&mut s));
    bus.read(&mut mixers, &mut out);
    let mut mono = Vec::new();
    let mut difference = Vec::new();
    for [left, right] in out.as_chunks::<2>().0 {
        mono.push((left + right) * 0.5);
        difference.push(left - right);
    }
    assert!(rms(&difference) > 0.05);
    assert!(rms(&mono) > 0.05);
    assert!(out.iter().all(|v| v.abs() < 1.));
    s.handle(crate::input::Event::Focus(false));
    assert!(!bus.publish(&mut s));
    bus.read(&mut mixers, &mut out);
    assert_eq!(rms(&out), 0.);
}

#[test]
fn race_pans_each_hop_and_never_silences_the_other_players_warning() {
    for side in [0, 1] {
        let mut s = two_players(505.);
        s.advance(3000);
        let bus = Soundtrack::default();
        let mut mixers = Default::default();
        let mut out = [0.; 1742];
        for g in &mut s.duo.as_mut().unwrap().players {
            g.cues.clear();
        }
        s.duo.as_mut().unwrap().players[side].command(Direction::Up);
        assert!(bus.publish(&mut s));
        bus.read(&mut mixers, &mut out);
        let mut energy = [0.; 2];
        for (i, v) in out.iter().enumerate() {
            energy[i % 2] += v * v;
        }
        assert!(energy[side] > 12. * energy[1 - side] && energy[1 - side] > 0.);
        let pair = &mut s.duo.as_mut().unwrap().players;
        assert!(pair[side].cues.is_empty());
        pair[side].mode = Mode::Impact(Cause::Train, 500);
        pair[side].cues.push(Loss(Cause::Train));
        pair[1 - side].cues.extend([Bell, Hop, Tick]);
        bus.publish(&mut s);
        bus.read(&mut mixers, &mut out);
        assert_eq!(mixers[side].cursors[Hop.index()], usize::MAX);
        assert_eq!(mixers[side].cursors[Loss(Cause::Train).index()], 871);
        assert_eq!(mixers[1 - side].cursors[Bell.index()], 871);
        assert!(out.iter().all(|v| v.abs() < 1.));
    }
}

#[test]
fn stereo_countdown_and_launch_stop_on_pause_mute_or_fold_without_stale_tails() {
    use crate::input::Event;
    let mut s = two_players(505.);
    let bus = Soundtrack::default();
    let mut mixers = Default::default();
    let mut out = [0.; 1920];
    for cue in [Count, Count, Count, Start] {
        assert!(bus.publish(&mut s));
        bus.read(&mut mixers, &mut out);
        assert!(rms(&out) > 0.05);
        assert!(out.as_chunks::<2>().0.iter().all(|f| f[0] == f[1]));
        for m in &mixers {
            assert_eq!(m.cursors[cue.index()], 960);
        }
        s.advance(1000);
    }
    for reason in 0..3 {
        match reason {
            0 => s.handle(Event::Back),
            1 => s.game.settings.muted = true,
            _ => s.resize(412., 892.),
        }
        assert!(!bus.publish(&mut s));
        bus.read(&mut mixers, &mut out);
        assert_eq!(rms(&out), 0.);
        s.resize(800., 820.);
        s.game.settings.muted = false;
        if s.duo.as_ref().unwrap().stage == DuoStage::Paused {
            s.handle(Event::Back);
        }
        s.advance(3000);
        for g in &mut s.duo.as_mut().unwrap().players {
            g.cues.clear();
        }
        bus.publish(&mut s);
        bus.read(&mut mixers, &mut out);
        assert_eq!(rms(&out), 0.);
    }
    s.duo.as_mut().unwrap().players[0].cues.push(Hop);
    bus.publish(&mut s);
    bus.read(&mut mixers, &mut out);
    assert!(rms(&out) > 0.05);
    s.duo = None;
    assert!(bus.publish(&mut s));
    bus.read(&mut mixers, &mut out);
    assert_eq!(rms(&out), 0.);
}

#[test]
fn a_replay_plays_an_octave_down_and_its_tail_stops_on_exit() {
    let crossings = |slow| {
        let mut m = Mixer {
            slow_motion: slow,
            ..Mixer::default()
        };
        let mut out = vec![0.; RATE / 25];
        m.render(Hop.mask(), Bed::default(), &mut out);
        let left: Vec<_> = out.chunks(2).map(|s| s[0]).collect();
        left.windows(2)
            .filter(|w| (w[0] < 0.) != (w[1] < 0.))
            .count() as f64
    };
    let ratio = crossings(false) / crossings(true);
    assert!((1.7..2.4).contains(&ratio), "{ratio}");

    let bus = Bus::default();
    let mut m = Mixer::default();
    let mut out = vec![0.; 480];
    bus.send(Bed::default(), &[Hop], true);
    bus.read(&mut m, &mut out);
    assert!(m.slow_motion);
    // The device asks for more than one buffer per frame.
    bus.read(&mut m, &mut out);
    assert!(m.slow_motion);
    bus.send(Bed::default(), &[], false);
    bus.read(&mut m, &mut out);
    assert!(!m.slow_motion);
}

fn after_a_crash() -> Session {
    let mut g = Game::new(5, Default::default());
    g.bloody = true;
    g.started = true;
    g.impact_speed = 3.;
    let mut s = Session::new(g);
    s.resize(412., 915.);
    s.handle(Event::Insets(39., 24.));
    s.game.mode = Mode::Result(Cause::Traffic);
    let drive = s.layout.report_buttons(true)[1];
    for phase in [Phase::Down, Phase::Up] {
        s.handle(Event::Touch(Touch {
            id: 0,
            phase,
            x: drive.0 + 4.,
            y: drive.1 + 4.,
            time: 0,
        }));
    }
    assert!(s.hunt.is_some());
    s
}

#[test]
fn the_engine_rises_with_the_pedal_and_mute_silences_the_shift() {
    let level = |muted| {
        let mut s = after_a_crash();
        s.game.settings.muted = muted;
        s.advance(200);
        let sound = Soundtrack::default();
        let mut m = Mixer::default();
        let mut listen = |s: &mut Session| {
            sound.publish(s);
            let mut out = vec![0.; RATE / 10];
            // Let the starting signal fade before measuring the engine.
            for _ in 0..12 {
                sound.buses[0].read(&mut m, &mut out);
            }
            s.hunt.as_mut().unwrap().stage.cues.clear();
            sound.publish(s);
            sound.buses[0].read(&mut m, &mut out);
            rms(&out)
        };
        let idle = listen(&mut s);
        s.hunt.as_mut().unwrap().throttle = true;
        for _ in 0..60 {
            s.advance(16);
        }
        s.hunt.as_mut().unwrap().stage.cues.clear();
        (idle, listen(&mut s))
    };
    let (idle, fast) = level(false);
    assert!(idle > 0. && fast > idle, "{idle} {fast}");
    assert_eq!(level(true), (0., 0.));
}

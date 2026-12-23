use crate::game::Cause;
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Cue {
    Hop,
    Bump,
    Step,
    Wood,
    Click,
    Best,
    Tick,
    Bell,
    Loss(Cause),
    Gore(Cause),
    Count,
    Start,
    RabbitHop,
    /// A body part comes loose in a side bump.
    Rip,
    /// Landing on a floating body.
    Squelch,
    Shove,
    Revive,
}

use crate::{
    course::{CLEAR, Kind, WARNING},
    game::{Game, Mode},
    input::{DuoStage, Session},
};
use std::f32::consts::TAU;
use std::sync::{
    LazyLock,
    atomic::{AtomicBool, AtomicU32, Ordering},
};
pub const RATE: usize = 48000;
use Cue::*;
const CUES: [Cue; 22] = [
    Hop,
    Bump,
    Step,
    Wood,
    Click,
    Best,
    Tick,
    Bell,
    Loss(Cause::Traffic),
    Loss(Cause::Water),
    Loss(Cause::Train),
    Gore(Cause::Traffic),
    Gore(Cause::Train),
    Gore(Cause::Water),
    Gore(Cause::Drift),
    Count,
    Start,
    RabbitHop,
    Rip,
    Squelch,
    Shove,
    Revive,
];

impl Cue {
    const fn index(self) -> usize {
        match self {
            Hop => 0,
            Bump => 1,
            Step => 2,
            Wood => 3,
            Click => 4,
            Best => 5,
            Tick => 6,
            Bell => 7,
            Loss(Cause::Traffic) => 8,
            Loss(Cause::Water | Cause::Drift) => 9,
            Loss(Cause::Train) => 10,
            Gore(Cause::Traffic) => 11,
            Gore(Cause::Train) => 12,
            Gore(Cause::Water) => 13,
            Gore(Cause::Drift) => 14,
            Count => 15,
            Start => 16,
            RabbitHop => 17,
            Rip => 18,
            Squelch => 19,
            Shove => 20,
            Revive => 21,
        }
    }
    pub(crate) fn is_gore(self) -> bool {
        matches!(self, Gore(_))
    }
    pub fn mask(self) -> u32 {
        1 << self.index()
    }
}
fn sine(cycles: f32) -> f32 {
    (cycles * TAU).sin()
}
fn noise(state: &mut u32) -> f32 {
    *state ^= *state << 13;
    *state ^= *state >> 17;
    *state ^= *state << 5;
    *state as f32 / (u32::MAX as f32 / 2.) - 1.
}
fn pluck(t: f32, hz: f32, decay: f32) -> f32 {
    if t < 0. {
        return 0.;
    }
    (t * 600.).min(1.) * (-t * decay).exp() * (sine(t * hz) + 0.25 * sine(t * hz * 2.01))
}

/// A short wet pop with a bent pitch.
fn squish(d: f32, hz: f32, sweep: f32, low: f32) -> f32 {
    if d < 0. {
        return 0.;
    }
    (sine(hz * d + sweep * d * d) + low) * (d * 500.).min(1.) * (-31. * d).exp()
}

fn spatter(cause: Cause, t: f32, white: f32, low: f32, bass: f32) -> f32 {
    let wet = |d: f32, hz: f32, sweep: f32| {
        if !(0.0..0.15).contains(&d) {
            return 0.;
        }
        let phase = hz * d + sweep * d * d;
        (sine(phase) + 0.23 * sine(phase * 1.96) + low) * (d * 500.).min(1.) * (-36. * d).exp()
    };
    let crack = |d: f32| {
        if d < 0. {
            return 0.;
        }
        (0.36 * white + 0.35 * low + 0.21 * sine(970. * d)) * (-116. * d).exp()
            + 0.31 * pluck(d, 172., 46.)
    };
    let d = t - cause.burst_ms() as f32 / 1000.;
    let lead = match cause {
        Cause::Traffic => {
            let slam = sine(61. * t + 2.8 * (1. - (-55. * t).exp()));
            (0.49 * slam + 0.31 * low) * (-17. * t).exp()
                + 0.51 * crack(d - 0.037)
                + 0.21 * wet(d - 0.55, 305., -1280.)
        }
        Cause::Train => {
            0.22 * pluck(t, 103., 6.)
                + 0.18 * pluck(t, 691., 9.)
                + 0.14 * pluck(t, 1177., 15.)
                + 0.28 * (white - low) * (-12. * t).exp()
                + 0.55 * crack(d - 0.107)
                + 0.32 * crack(d - 0.223)
                + 0.14 * pluck(d - 0.5, 326., 18.)
        }
        Cause::Water => {
            (0.56 * low + 1.3 * bass) * (-8. * t).exp()
                + 0.19 * wet(t - 0.05, 186., 1910.)
                + 0.18 * wet(t - 0.126, 334., 1350.)
                + 0.73 * crack(d - 0.024)
                + 0.16 * wet(d - 0.52, 500., 1830.)
        }
        Cause::Drift => {
            // A descending gurgle winds up to the instant the vortex closes.
            let swirl = (1. + 0.44 * sine(13. * t)) * (0.32 * low + 0.85 * bass);
            (swirl + 0.15 * sine(64. * t + 76. * (1. - (-4.75 * t).exp()))) * (-2.1 * t).exp()
                + 0.21 * wet(t - 0.095, 363., -1860.)
                + 0.15 * wet(t - 0.18, 242., -950.)
                + 0.14 * wet(d - 0.44, 273., 2230.)
        }
    };
    if d < 0. {
        return lead;
    }
    let mut burst = 0.82 * crack(d) + (0.38 * low + 0.85 * bass) * (-9. * d).exp();
    for (at, pitch, sweep, volume) in [
        (0.007, 148., -545., 0.24),
        (0.048, 230., 2350., 0.18),
        (0.089, 185., -800., 0.20),
        (0.135, 421., -1130., 0.14),
        (0.20, 335., 1500., 0.13),
        (0.295, 213., -860., 0.12),
        (0.38, 442., 2420., 0.11),
        (0.61, 366., 1140., 0.095),
    ] {
        burst += volume * wet(d - at, pitch, sweep);
    }
    lead + if cause == Cause::Train {
        0.65 * burst
    } else {
        burst
    }
}
// Build samples outside the realtime callback. All partials, envelopes and
// noise colours are generated here, without samples from outside the game.
fn synth(cue: Cue) -> Vec<f32> {
    let ms = match cue {
        Gore(_) => 1100,
        Count => 145,
        Start => 370,
        RabbitHop => 108,
        Rip => 290,
        Squelch => 210,
        Shove => 170,
        Revive => 460,
        _ => [122, 88, 77, 126, 92, 470, 157, 480, 330, 480, 470][cue.index()],
    };
    let length = ms * RATE / 1000;
    let mut seed = 0xc0ffeec5;
    let mut low = 0.;
    let mut bass = 0.;
    (0..length)
        .map(|i| {
            let t = i as f32 / RATE as f32;
            let white = noise(&mut seed);
            low += 0.21 * (white - low);
            bass += 0.032 * (low - bass);
            let value = match cue {
                Gore(cause) => spatter(cause, t, white, low, bass),
                Count => 0.3 * pluck(t, 493.88, 29.) + 0.10 * pluck(t, 987.77, 30.),
                Start => 0.22 * pluck(t, 987.77, 11.) + 0.16 * pluck(t - 0.055, 1479.98, 13.),
                Hop => {
                    let phase = 392. * t + 1390. * t * t;
                    0.26 * (sine(phase) + 0.22 * sine(phase * 2.) + 0.07 * sine(phase * 3.))
                        * (-18. * t).exp()
                }
                RabbitHop => {
                    // A fifth above the fox, with a lighter attack. Both
                    // takeoffs stay audible when the speakers sum to mono.
                    let phase = 588. * t + 2085. * t * t;
                    0.24 * (sine(phase) + 0.13 * sine(phase * 2.)) * (-21. * t).exp()
                        + 0.045 * low * (-85. * t).exp()
                }
                Rip => {
                    // Cloth, then something that isn't cloth.
                    let tear = (0.31 * white + 0.42 * low)
                        * (0.62 + 0.38 * sine(74. * t + 210. * t * t))
                        * (-15. * t).exp();
                    tear + 0.23 * squish(t - 0.075, 250., -920., low)
                        + 0.13 * squish(t - 0.16, 390., 1250., low)
                }
                Squelch => {
                    0.33 * squish(t, 142., 1130., low)
                        + 0.21 * squish(t - 0.052, 325., -1420., low)
                        + 0.45 * bass * (-28. * t).exp()
                }
                Shove => {
                    let grunt = 118. * t - 175. * t * t;
                    0.33 * (sine(grunt) + 0.31 * sine(grunt * 2.)) * (-19. * t).exp()
                        + 0.29 * low * (-34. * t).exp()
                }
                Revive => {
                    // Two paddles and a heartbeat that decides to stay.
                    0.38 * white * (-210. * t).exp()
                        + 0.2 * pluck(t, 659.25, 15.)
                        + 0.19 * pluck(t - 0.1, 880., 13.)
                        + 0.18 * pluck(t - 0.2, 1318.51, 11.)
                }
                Bump => 0.14 * pluck(t, 127., 44.) + 0.05 * low * (-80. * t).exp(),
                Step => {
                    (0.19 * low + 0.08 * sine(182. * t)) * (-62. * t).exp()
                        + 0.04 * pluck(t - 0.009, 312., 86.)
                }
                Wood => {
                    0.22 * pluck(t, 296., 31.)
                        + 0.095 * pluck(t, 747., 55.)
                        + low * 0.15 * (-85. * t).exp()
                }
                Click => {
                    0.14 * pluck(t, 1318., 60.)
                        + 0.08 * pluck(t, 2380., 94.)
                        + 0.12 * white * (-155. * t).exp()
                }
                Best => {
                    0.14 * (pluck(t, 784., 13.)
                        + pluck(t - 0.07, 987.77, 13.)
                        + pluck(t - 0.14, 1318.51, 10.))
                }
                Tick => 0.26 * pluck(t, 1568., 44.) + 0.21 * pluck(t - 0.064, 1174., 51.),
                Bell => {
                    0.26 * pluck(t, 882., 6.8)
                        + 0.14 * pluck(t, 1315., 8.2)
                        + 0.11 * pluck(t, 2242., 13.)
                        + 0.09 * pluck(t, 3504., 35.)
                }
                Loss(Cause::Traffic) => {
                    let hit = sine(68. * t + 2.1 * (1. - (-53. * t).exp()));
                    (0.52 * hit + 0.40 * low) * (-16. * t).exp()
                        + 0.17 * pluck(t - 0.052, 144., 22.)
                }
                Loss(Cause::Water | Cause::Drift) => {
                    let mut foam = (low * 0.72 + bass * 1.4 + white * 0.085) * (-8. * t).exp();
                    for (delay, pitch) in [
                        (0., 180.),
                        (0.041, 340.),
                        (0.099, 463.),
                        (0.151, 288.),
                        (0.237, 588.),
                        (0.302, 655.),
                    ] {
                        let d = t - delay;
                        if d >= 0. {
                            foam += 0.18 * sine(d * pitch + 1400. * d * d) * (-29. * d).exp()
                        }
                    }
                    foam
                }
                Loss(Cause::Train) => {
                    0.27 * pluck(t, 90., 7.)
                        + 0.21 * pluck(t, 402., 10.)
                        + 0.16 * pluck(t, 719., 17.)
                        + 0.49 * (low + 0.36 * white) * (-11. * t).exp()
                        + 0.18 * pluck(t - 0.09, 137., 15.)
                }
            };
            value * (i as f32 / 32.).min(1.) * ((length - i) as f32 / 540.).min(1.)
        })
        .collect()
}

#[derive(Default, Debug, Clone, Copy)]
pub struct Bed {
    pub left: f32,
    pub right: f32,
    pub rail: f32,
    pub water: f32,
}
impl Bed {
    pub fn at(game: &Game) -> Self {
        let mut bed = Self::default();
        if game.mode != Mode::Play {
            return bed;
        }
        let mut nearest = 10.;
        for row in game.warning_rows() {
            let lane = game.course.lane(row);
            if lane.kind == Kind::Track && (WARNING..CLEAR).contains(&lane.clock(game.time)) {
                let dy = (game.y - row as f64).abs();
                bed.rail = bed.rail.max((1. - 0.095 * dy) as f32)
            }
        }
        for row in (game.y as i32 - 3).max(0)..=game.y as i32 + 4 {
            let lane = game.course.lane(row);
            let dy = (game.y - row as f64).abs();
            match lane.kind {
                Kind::Logs | Kind::Stones => bed.water = bed.water.max((1. - 0.32 * dy) as f32),
                Kind::Road if dy <= 2. => lane.visit(game.time, -2., 10., |b| {
                    let d = dy + 0.32 * (game.x - b.x).abs();
                    if d < nearest {
                        nearest = d;
                        let gain = ((1. - dy * 0.44) / (1. + 0.35 * d)) as f32;
                        let pan = ((b.x + 1.) * 0.1).clamp(0., 1.) as f32;
                        bed.left = gain * (1. - pan).sqrt();
                        bed.right = gain * pan.sqrt()
                    }
                }),
                _ => {}
            }
        }
        bed
    }
    fn packed(self) -> u32 {
        u32::from_ne_bytes(
            [self.left, self.right, self.rail, self.water].map(|x| (255. * x).round() as u8),
        )
    }
    fn unpack(n: u32) -> Self {
        let [left, right, rail, water] = n.to_ne_bytes().map(|v| v as f32 / 255.);
        Self {
            left,
            right,
            rail,
            water,
        }
    }
}

const SILENCE: u32 = 1 << 31;
const RESET: u32 = 1 << 30;
/// Play at half speed, an octave down. Holds until the next submission.
const SLOW: u32 = 1 << 29;
#[derive(Default)]
pub struct Bus {
    commands: AtomicU32,
    bed: AtomicU32,
}
impl Bus {
    pub fn silence(&self) {
        self.commands.store(SILENCE | RESET, Ordering::Release)
    }
    pub fn publish(&self, g: &Game) {
        if g.settings.muted || !matches!(g.mode, Mode::Play | Mode::Impact(..)) {
            self.silence();
            return;
        }
        self.send(Bed::at(g), &g.cues, false);
    }
    fn send(&self, bed: Bed, cues: &[Cue], slow: bool) {
        self.bed.store(bed.packed(), Ordering::Relaxed);
        let bits = cues.iter().fold(0, |bits, c| bits | c.mask());
        self.commands
            .try_update(Ordering::Release, Ordering::Relaxed, |old| {
                Some((old & !(SILENCE | SLOW)) | bits | if slow { SLOW } else { 0 })
            })
            .ok();
    }
    pub fn read(&self, m: &mut Mixer, out: &mut [f32]) {
        let bits = self.commands.fetch_and(SILENCE | SLOW, Ordering::Acquire);
        if bits & RESET != 0 {
            m.reset()
        }
        if bits & SILENCE != 0 {
            out.fill(0.);
            return;
        }
        m.slow_motion = bits & SLOW != 0;
        m.render(bits, Bed::unpack(self.bed.load(Ordering::Relaxed)), out)
    }
}

/// A single Android output stream, with independent warning and impact
/// voices. An impact resets only the mixer on the side where it happened.
#[derive(Default)]
pub struct Soundtrack {
    buses: [Bus; 2],
    split: AtomicBool,
    slow: AtomicBool,
}

impl Soundtrack {
    pub fn silence(&self) {
        for bus in &self.buses {
            bus.silence();
        }
    }

    /// Submit each cue once, including on frames where sound is disabled.
    pub fn publish(&self, session: &mut Session) -> bool {
        let enabled = session.animate() && !session.game.settings.muted;
        let split = session.duo.is_some();
        // Leaving a replay must not let its tail run on at full speed.
        let slow = session.replay.is_some();
        if !enabled
            || split != self.split.load(Ordering::Relaxed)
            || slow != self.slow.swap(slow, Ordering::Relaxed)
        {
            self.silence();
        }
        if let Some(duo) = &mut session.duo {
            for (bus, game) in self.buses.iter().zip(&mut duo.players) {
                if enabled {
                    match duo.stage {
                        DuoStage::Countdown(_) => bus.send(Bed::default(), &game.cues, false),
                        DuoStage::Finishing if game.mode == Mode::Play => bus.silence(),
                        _ => bus.publish(game),
                    }
                }
                game.cues.clear();
            }
        } else if let Some(hunt) = &mut session.hunt {
            if enabled {
                let gain = 0.25 + 0.75 * (hunt.speed / hunt.top_speed()) as f32;
                let pan = hunt.pan() as f32;
                let mut bed = Bed {
                    left: gain * (1. - pan).sqrt(),
                    right: gain * pan.sqrt(),
                    ..Bed::default()
                };
                if hunt.train() {
                    bed.rail = gain;
                }
                self.buses[0].send(bed, &hunt.stage.cues, false);
            }
            hunt.stage.cues.clear();
        } else if let Some(replay) = &mut session.replay {
            let game = replay.game_mut();
            if enabled {
                self.buses[0].send(Bed::at(game), &game.cues, true);
            }
            game.cues.clear();
        } else if enabled {
            self.buses[0].publish(&session.game);
        }
        session.game.cues.clear();
        self.split.store(split, Ordering::Release);
        enabled
    }

    pub fn read(&self, mixers: &mut [Mixer; 2], out: &mut [f32]) {
        if !self.split.load(Ordering::Acquire) {
            self.buses[0].read(&mut mixers[0], out);
            return;
        }
        // Bounded scratch space even if the device changes its burst size.
        // Keep some crossfeed so both sides remain audible on one speaker.
        let mut second = [0.; 512];
        for block in out.chunks_mut(second.len()) {
            self.buses[0].read(&mut mixers[0], block);
            self.buses[1].read(&mut mixers[1], &mut second[..block.len()]);
            for (a, b) in block
                .as_chunks_mut::<2>()
                .0
                .iter_mut()
                .zip(second.as_chunks::<2>().0)
            {
                a[0] = 0.78 * a[0] + 0.2 * b[0];
                a[1] = 0.2 * a[1] + 0.78 * b[1];
            }
        }
    }
}

pub struct Mixer {
    sounds: &'static [Vec<f32>; CUES.len()],
    cursors: [usize; CUES.len()],
    bed: Bed,
    noise: u32,
    slow: f32,
    fast: f32,
    /// Half samples, so slow motion can stop between two of them.
    n: usize,
    duck: f32,
    slow_motion: bool,
    held: bool,
}
impl Default for Mixer {
    fn default() -> Self {
        static SAMPLES: LazyLock<[Vec<f32>; CUES.len()]> = LazyLock::new(|| CUES.map(synth));
        Self {
            sounds: &SAMPLES,
            cursors: [usize::MAX; CUES.len()],
            bed: Bed::default(),
            noise: 17483,
            slow: 0.,
            fast: 0.,
            n: 0,
            duck: 1.,
            slow_motion: false,
            held: false,
        }
    }
}
impl Mixer {
    fn reset(&mut self) {
        self.cursors.fill(usize::MAX);
        self.bed = Bed::default();
        self.duck = 1.
    }
    pub fn render(&mut self, bits: u32, target: Bed, out: &mut [f32]) {
        const LOSS_MASK: u32 = (1 << Count.index()) - (1 << Loss(Cause::Traffic).index());
        let loss = bits & LOSS_MASK != 0;
        if loss {
            self.reset()
        }
        for (i, pos) in self.cursors.iter_mut().enumerate() {
            if bits & (1 << i) != 0 && (!loss || LOSS_MASK & (1 << i) != 0) {
                *pos = 0
            }
        }
        for frame in out.as_chunks_mut::<2>().0 {
            // At half speed every other output falls between two samples.
            let step = !self.slow_motion || self.held;
            self.held = self.slow_motion && !self.held;
            let mut high = 0.;
            let mut low = 0.;
            let mut priority = false;
            for (i, (snd, pos)) in self.sounds.iter().zip(&mut self.cursors).enumerate() {
                if let Some(&(mut s)) = snd.get(*pos) {
                    if !step {
                        // The position moves on the next output.
                    } else if self.slow_motion {
                        s = 0.5 * (s + snd.get(*pos + 1).copied().unwrap_or_default());
                    }
                    if matches!(CUES[i], Tick | Bell | Loss(_) | Gore(_) | Count | Start) {
                        high += s;
                        priority |= *pos < RATE / 5
                    } else {
                        low += s
                    }
                    *pos += usize::from(step);
                }
            }
            self.duck += if priority {
                (0.27 - self.duck) * 0.02
            } else {
                (1. - self.duck) * 0.0005
            };
            let ease = |a: &mut f32, b: f32| *a += (b - *a) * 0.0018;
            ease(&mut self.bed.left, target.left);
            ease(&mut self.bed.right, target.right);
            ease(&mut self.bed.rail, target.rail);
            ease(&mut self.bed.water, target.water);
            let t = self.n as f32 / (2 * RATE) as f32;
            self.n = (self.n + if self.slow_motion { 1 } else { 2 }) % (2 * RATE);
            let white = noise(&mut self.noise);
            self.slow += 0.017 * (white - self.slow);
            self.fast += 0.23 * (white - self.fast);
            let motor = 0.085 * sine(87. * t + 0.35 * sine(4. * t))
                + 0.042 * sine(174. * t)
                + 0.09 * self.slow;
            let track = self.bed.rail
                * (0.13 * sine(61. * t)
                    + 0.42 * self.slow
                    + 0.14 * self.fast * (0.6 + 0.4 * sine(14. * t)));
            let stream =
                self.bed.water * (0.05 * self.fast + 0.09 * self.slow) * (0.9 + 0.1 * sine(3. * t));
            for (out, gain) in frame.iter_mut().zip([self.bed.left, self.bed.right]) {
                let mix = high + self.duck * (low + motor * gain + stream + track);
                *out = mix / (1. + 0.5 * mix.abs())
            }
        }
    }
}

#[cfg(test)]
mod tests;

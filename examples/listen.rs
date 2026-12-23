//! Render the production mixer as stereo f32le, 48 kHz, to stdout.
use road_crossing::{
    game::Cause,
    sound::{Bed, Cue::*, Mixer, RATE},
};
use std::io::{self, Write};
fn main() -> io::Result<()> {
    let mut mixer = Mixer::default();
    let mut out = io::BufWriter::new(io::stdout().lock());
    for ms in (0..16600).step_by(10) {
        let cue = match ms {
            120 => Bump.mask(),
            500 | 1180 | 1750 | 2350 | 4080 => Hop.mask(),
            700 => Step.mask() | Best.mask(),
            1380 => Wood.mask(),
            1950 => Click.mask(),
            2550 => Step.mask(),
            2900 => Tick.mask(),
            3400 | 3900 => Bell.mask(),
            4280 => Step.mask(),
            6800 => Loss(Cause::Train).mask(),
            7500 => Loss(Cause::Traffic).mask(),
            8240 => Loss(Cause::Water).mask(),
            9000 => Gore(Cause::Traffic).mask(),
            10300 => Gore(Cause::Train).mask(),
            11600 => Gore(Cause::Water).mask(),
            12900 => Gore(Cause::Drift).mask(),
            14200 => Rip.mask(),
            14900 => Squelch.mask(),
            15500 => Shove.mask(),
            16000 => Revive.mask(),
            _ => 0,
        };
        let mut bed = Bed::default();
        if (500..1800).contains(&ms) {
            let t = (ms - 500) as f32 / 1300.;
            bed.left = 0.8 * (1. - t);
            bed.right = 0.8 * t;
        }
        if (1750..3250).contains(&ms) {
            bed.water = 0.9
        }
        if (4900..6650).contains(&ms) {
            bed.rail = 1.
        }
        let mut stereo = [0.; RATE / 50];
        mixer.render(cue, bed, &mut stereo);
        for v in stereo {
            out.write_all(&v.to_le_bytes())?
        }
    }
    out.flush()
}

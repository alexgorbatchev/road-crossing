//! The rabbit's ears have independent hinges at the crown and tips.
//! They trail takeoff and spring forward when the feet touch down.
use super::*;

pub(super) const FUR: Color = 0xfff8f1;
pub(super) const SHADE: Color = 0xc5bddb;
pub(super) const PAW: Color = 0x8f7caa;
const ROSE: Color = 0xff8296;
const EYE: Color = 0x2e1a37;

pub(super) fn tail(m: &mut Model, base: Pose) {
    m.solid(base.at(0., 0., 0.07), (0.23, 0.21, 0.20), 0.076, SHADE);
    m.solid(base.at(0., 0., 0.127), (0.212, 0.19, 0.166), 0.068, FUR);
}

pub(super) fn head(m: &mut Model, p: Pose, g: &Game, lift: f64, recoil: f64, out: bool) {
    let beat = g.time as f64 * 0.003;
    let settle = g.squash();
    m.taper(p, (0.59, 0.49, 0.416), (0.54, 0.434), 0.112, FUR);
    m.solid(p.at(0., 0.14, -0.118), (0.488, 0.206, 0.156), 0.064, SHADE);
    for side in [-1., 1.] {
        let wag = (beat + 1.7 * side).sin();
        let fold = 0.22 + 0.38 * lift + 0.45 * recoil + 0.15 * settle + 0.08 * wag;
        let ear = p
            .at(side * 0.143, 0.014, 0.135)
            .roll(side * fold)
            .tilt(0.12 - 0.75 * lift + 0.28 * settle);
        // The same ear the fox would lose.
        if side < 0. || g.wounds == 0 {
            m.taper(
                ear.at(0., 0., 0.165),
                (0.13, 0.112, 0.34),
                (0.171, 0.135),
                0.036,
                FUR,
            );
            let tip = ear.at(0., 0., 0.306).tilt(0.21 * wag - 0.37 * lift);
            m.taper(
                tip.at(0., 0., 0.081),
                (0.175, 0.14, 0.196),
                (0.141, 0.106),
                0.043,
                FUR,
            );
            m.solid(tip.at(0., 0., 0.151), (0.14, 0.102, 0.091), 0.036, SHADE);
            m.taper(
                ear.at(0., -0.06, 0.196),
                (0.065, 0.025, 0.24),
                (0.095, 0.024),
                0.01,
                ROSE,
            );
            m.taper(
                tip.at(0., -0.065, 0.05),
                (0.096, 0.025, 0.127),
                (0.068, 0.022),
                0.01,
                ROSE,
            );
        }

        let eye = p.at(side * 0.145, -0.232, 0.023);
        if out {
            for angle in [-0.78, 0.78] {
                m.solid(eye.roll(angle), (0.032, 0.045, 0.135), 0.008, EYE);
            }
        } else {
            let blink = recoil > 0.48 || (g.time % 3460 > 3365 && lift == 0.);
            m.solid(
                eye,
                (0.094, 0.055, if blink { 0.021 } else { 0.121 }),
                0.023,
                EYE,
            );
            if !blink {
                m.solid(
                    eye.at(-0.016, -0.03, 0.028),
                    (0.034, 0.012, 0.038),
                    0.005,
                    0xffffff,
                );
            }
        }
        m.solid(
            p.at(side * 0.199, -0.199, -0.065),
            (0.133, 0.08, 0.072),
            0.026,
            0xffacb3,
        );
        m.solid(
            p.at(side * 0.054, -0.242, -0.097),
            (0.133, 0.10, 0.113),
            0.043,
            0xffffff,
        );
    }
    m.solid(
        p.at(0., -0.286, -0.055),
        (0.095, 0.073, 0.067),
        0.021,
        0xc34264,
    );
}

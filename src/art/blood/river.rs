use super::*;

// Each tooth is fixed to its own jaw. Both jaws turn about the same hinge.
fn piranha(m: &mut Model, pose: Pose, gap: f64, small: bool) {
    let (back, belly, fin) = if small {
        (0xd71d42, 0xff893d, 0x710337)
    } else {
        (0x0c526e, 0x2de2bd, 0x123353)
    };
    let upper = pose.tilt(-gap * 0.37);
    let lower = pose.tilt(gap * 0.86);
    m.taper(
        pose.at(0., 0.176, 0.067),
        (0.96, 0.69, 0.82),
        (0.74, 0.52),
        0.19,
        back,
    );
    m.taper(
        pose.at(0., 0.204, 0.58).tilt(-0.21),
        (0.145, 0.503, 0.42),
        (0.05, 0.097),
        0.032,
        fin,
    );
    for side in [-1., 1.] {
        let flipper = pose.at(side * 0.56, 0.146, -0.105).roll(side * 1.87);
        m.taper(flipper, (0.163, 0.337, 0.427), (0.075, 0.102), 0.045, fin);
    }
    m.solid(
        pose.at(0., -0.097, 0.),
        (0.89, 0.239, 0.61),
        0.132,
        0x490f2a,
    );
    m.solid(
        lower.at(0., -0.281, -0.082),
        (0.59, 0.35, 0.134),
        0.114,
        0xcd1440,
    );
    for (jaw, sign, color) in [(upper, 1., back), (lower, -1., belly)] {
        m.taper(
            jaw.at(0., -0.244, sign * 0.255),
            (1.11, 0.94, 0.356),
            (0.989, 0.86),
            0.154,
            color,
        );
        m.solid(
            jaw.at(0., -0.279, sign * 0.127),
            (1.03, 0.878, 0.107),
            0.114,
            0x590a31,
        );
        m.solid(
            jaw.at(0., -0.67, sign * 0.165),
            (1.07, 0.193, 0.155),
            0.065,
            belly,
        );
        for i in -2..=2 {
            let tooth = jaw.at(i as f64 * 0.193, -0.684, -sign * 0.016);
            let tooth = if sign > 0. { tooth.roll(PI) } else { tooth };
            m.taper(tooth, (0.177, 0.137, 0.24), (0.015, 0.018), 0.013, CREAM);
        }
    }
    for side in [-1., 1.] {
        let eye = upper.at(side * 0.333, -0.465, 0.466);
        m.solid(eye, (0.284, 0.285, 0.286), 0.073, 0xffc13d);
        m.solid(
            eye.at(-side * 0.014, -0.1, 0.045),
            (0.123, 0.123, 0.153),
            0.043,
            0x24102b,
        );
        m.solid(
            eye.at(-side * 0.019, -0.159, 0.088),
            (0.041, 0.04, 0.046),
            0.012,
            0xffffff,
        );
        m.solid(
            eye.at(0., -0.057, 0.114).roll(-side * 0.35),
            (0.327, 0.184, 0.1),
            0.024,
            fin,
        );
    }
}
impl Canvas<'_> {
    pub(super) fn whirlpool(&mut self, hit: Hit) {
        let (x, y) = hit.center();
        let t = hit.age;
        let drift = hit.cause == Cause::Drift;
        if t > 0.99 {
            return;
        }
        let size = ((0.99 - t) / 0.3).min(1.);
        // Spiralling jets of spray follow the river's projected surface.
        let count = if drift { 5 } else { 3 };
        for i in 0..count {
            let theta = t * 9. + TAU * i as f64 / count as f64;
            let radius = if drift {
                (23. + 3. * i as f64) * size
            } else {
                (8. + t * 38.) * size
            };
            let arc: [Point; 10] = std::array::from_fn(|n| {
                let a = theta + n as f64 * 0.095;
                let dx = radius * a.cos();
                (x + dx, y + SLOPE * dx + 0.19 * radius * a.sin())
            });
            self.line(&arc, 3.5 * size, 0x47d9ed);
            self.line(&arc[..6], 1.5 * size, 0xd2ffff);
        }
    }
    pub(in crate::art) fn bloody_splash(&mut self, g: &Game, cause: Cause) {
        let hit = Hit::new(self, g, cause);
        let (x, y) = hit.center();
        let t = hit.age;
        for i in 0..18 {
            let phase = (t - 0.009 * i as f64) / 0.56;
            if !(0.0..1.).contains(&phase) {
                continue;
            }
            let angle = i as f64 * 2.4;
            let dx = (12. + phase * 37.) * angle.sin();
            let dz = 4. * phase * (1. - phase) * (17. + (i * 29 % 37) as f64);
            let dy = dx * SLOPE + (4.5 + 3.5 * phase) * angle.cos() - dz;
            self.circle(x + dx, y + dy, 3.6 * (1. - phase), 0x69eefe, 249);
            self.circle(
                x + dx - 0.45,
                y + dy - 0.67,
                1.28 * (1. - phase),
                CREAM,
                230,
            );
        }
    }
    pub(super) fn river_attack(&mut self, g: &Game, hit: Hit) {
        let (x, y) = hit.center();
        let t = hit.age;
        let drift = hit.cause == Cause::Drift;
        if t > 0.99 {
            return;
        }
        let size = ((0.99 - t) / 0.3).min(1.);
        if drift {
            for i in 0..3 {
                let a = t * 7. + i as f64 * TAU / 3.;
                let radius = (hit.burst.abs() * 68. + 11.).min(39.);
                let dx = a.cos() * radius;
                let dy =
                    SLOPE * dx + a.sin() * radius * 0.49 - 14. - 12. * (t * 8. + i as f64).sin();
                let pos = (x + dx, y + dy);
                let mut m = Model::for_canvas(self, pos, Rect(-31., -31., 62., 62.), 3);
                let pose = Pose::new()
                    .scaled(0.58 * size * (t / 0.09).clamp(0.01, 1.))
                    .yaw(0.39 - 1.07 * a.cos())
                    .tilt(-0.61)
                    .roll(0.59 * a.sin());
                piranha(&mut m, pose, 0.51 + 0.46 * (t * 28. + i as f64).cos(), true);
                m.draw(self);
            }
        } else if t < 0.83 {
            let leap = t / 0.83;
            let height = 4. * leap * (1. - leap);
            let pos = (x + 7. * (t - 0.25), y - 40. * height);
            let mut m = Model::for_canvas(self, pos, Rect(-76., -76., 152., 152.), 3);
            let gap = 1.08 * (-hit.burst / 0.084).clamp(0., 1.);
            let scale = (leap * 6.).min(1.) * ((1. - leap) * 4.).min(1.);
            if scale > 0.01 {
                let pose = Pose::new()
                    .scaled(scale * 1.48)
                    .yaw(0.29)
                    .tilt(-0.68 + 0.56 * hit.burst.sin())
                    .roll(0.22 * (t * 13.).sin());
                piranha(&mut m, pose, gap, false);
                m.draw(self);
            }
        }
        if hit.burst < 0. {
            let progress = t / (t - hit.burst);
            let rise = if drift {
                8. + 21. * (PI * progress).sin()
            } else {
                19. * progress + 3. * (PI * progress).sin()
            };
            let pos = (x, y - rise);
            let mut m = Model::for_canvas(self, pos, Rect(-51., -52., 102., 101.), 3);
            let pose = Pose::new()
                .scaled(1. - 0.15 * progress)
                .yaw(0.28 + PI * (1. - progress).powi(2))
                .roll(0.28 * (TAU * progress).sin());
            fox::draw_body(
                &mut m,
                pose,
                g.time,
                0.84 * progress,
                0.65 * progress,
                0.,
                0.18,
            );
            m.draw(self);
        }
    }
}

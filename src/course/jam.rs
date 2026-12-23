//! Traffic behind a body in the road. Every position is a function of time
//! alone, so the queue looks the same at any frame rate and after a rebuild.
use super::*;

/// Distance over which a driver eases to a stop.
const BRAKING: f64 = 0.8;
/// Any stationary gap this wide contains the centre of a column with room
/// for the courier's half-tile footprint, so a queue is never a wall.
pub const QUEUE_GAP: f64 = 1.6;
const STANDOFF: f64 = 0.45;

// Follow the free path until it nears the limit, then approach the limit
// without ever crossing it. Returns the position and the share of speed left.
fn brake(free: f64, limit: f64) -> (f64, f64) {
    let room = limit - free;
    if room >= BRAKING {
        (free, 1.)
    } else if room <= -BRAKING {
        (limit, 0.)
    } else {
        let u = room + BRAKING;
        (limit - u * u / (4. * BRAKING), u / (2. * BRAKING))
    }
}

impl Lane {
    pub(super) fn visit_queue(
        &self,
        x: f64,
        at: u64,
        time: u64,
        (lo, hi): (f64, f64),
        mut f: impl FnMut(Body, f64),
    ) {
        // Measure along the direction of travel. `front` is a leading bumper.
        let dir = self.speed.signum();
        let speed = self.speed.abs();
        let pitch = speed * PERIOD as f64 / 1000.;
        let travel = speed * self.clock(at) as f64 / 1000.;
        let since = speed * (time - at) as f64 / 1000.;
        let (near, far) = if dir > 0. { (lo, hi) } else { (-hi, -lo) };
        let mut emit = |front: f64, share: f64, b: Body| {
            let center = front - b.len / 2.;
            if front >= near && center - b.len / 2. <= far {
                f(
                    Body {
                        x: dir * center,
                        ..b
                    },
                    self.speed * share,
                );
            }
        };
        // The bumper that did it is already touching the body and drives on.
        let line = dir * x - 0.3;
        let mut order: Vec<(f64, Body)> = self
            .bodies
            .iter()
            .map(|&b| {
                let front = dir * b.x + b.len / 2. + travel;
                (line - (line - front).rem_euclid(pitch), b)
            })
            .collect();
        order.sort_by(|a, b| b.0.total_cmp(&a.0));
        for &(front, b) in &order {
            let mut front = front + pitch + since;
            while front - b.len <= far {
                emit(front, 1., b);
                front += pitch;
            }
        }
        let mut limit = dir * x - STANDOFF;
        let mut lap = 0.;
        while !order.is_empty() {
            for &(front, b) in &order {
                if limit < near {
                    return;
                }
                let (front, share) = brake(front - lap + since, limit);
                emit(front, share, b);
                limit -= b.len + QUEUE_GAP;
            }
            lap += pitch;
        }
    }
}

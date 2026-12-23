//! Bodies left on the course by earlier attempts.
use super::*;

/// How far from the centre of a floating body a landing still holds.
const FLOAT: f64 = 0.45;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Wreck {
    pub row: i32,
    pub x: f64,
    pub time: u64,
}

impl Course {
    pub fn wrecks(&self) -> &[Wreck] {
        &self.wrecks
    }

    /// Leave a body where it fell. On a road the traffic behind it stops for
    /// good. A train does not. In a river it snags in the nearest column.
    pub fn leave_body(&mut self, row: i32, x: f64, time: u64) -> Wreck {
        let wet = matches!(self.lane(row).kind, Logs | Stones);
        let wreck = Wreck {
            row,
            x: if wet { x.round().clamp(0., 8.) } else { x },
            time,
        };
        self.wrecks.push(wreck);
        self.restore_jams();
        wreck
    }

    pub(crate) fn clear_bodies(&mut self) {
        self.wrecks.clear();
        for lane in &mut self.rows {
            lane.jam = None;
        }
    }

    /// A body in the water holds still while the logs drift by.
    pub fn floats(&self, row: i32, x: f64) -> bool {
        matches!(self.lane(row).kind, Logs | Stones)
            && self
                .wrecks
                .iter()
                .any(|w| w.row == row && (w.x - x).abs() <= FLOAT + 1e-10)
    }

    pub(super) fn restore_jams(&mut self) {
        for w in &self.wrecks {
            let Some(lane) = usize::try_from(w.row - self.base)
                .ok()
                .and_then(|i| self.rows.get_mut(i))
            else {
                continue;
            };
            // Only the first body stops a road. Nothing reaches later ones.
            if lane.kind == Road && lane.jam.is_none() {
                lane.jam = Some((w.x, w.time));
            }
        }
    }

    /// A meadow crossed by one road or track, for a vehicle under control.
    pub(crate) fn arena(seed: u64, row: i32, kind: Kind) -> Self {
        let mut rng = Random(seed);
        let mut rows: VecDeque<_> = (0..row + 90)
            .map(|_| Lane::bank(0, rng.next_u32()))
            .collect();
        rows[row as usize].kind = kind;
        Self {
            plans: rows.iter().map(Plan::record).collect(),
            rng,
            focus: row,
            base: 0,
            rows,
            wrecks: vec![],
        }
    }

    pub(crate) fn drive(&mut self, row: i32, body: Body, speed: f64, direction: f64) {
        let lane = &mut self.rows[(row - self.base) as usize];
        // Keep the lane's sign through a full stop. It sets which way the
        // vehicle faces.
        lane.speed = direction;
        lane.driven = Some((body, speed));
    }
}

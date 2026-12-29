//! The walls of a nest in a soft jaw (`seat_check_soft`): where they stand, and how deep the
//! nest is open from the face of its jaw.
//! Provenance: our own geometry of a circle and of straight walls.

use crate::accessory::nest::NestShape;
use crate::held_stock::{Range, TOL};

/// The wall of a nest at `x` along its jaw, furthest into the jaw.
pub(super) fn wall_at(shape: &NestShape, x: f64) -> Option<f64> {
    match shape {
        NestShape::Circle { diameter, centre } => {
            let half = 0.25 * diameter * diameter - (x - centre[0]).powi(2);
            (half >= 0.0).then(|| centre[1] + half.sqrt())
        }
        NestShape::Outline { loops } => {
            let edges = loops.iter().flat_map(|l| l.iter().zip(l.iter().cycle().skip(1)));
            let cross = edges.filter(|(a, b)| (a[0] - x) * (b[0] - x) <= 0.0 && a[0] != b[0]);
            cross.map(|(a, b)| a[1] + (b[1] - a[1]) * (x - a[0]) / (b[0] - a[0])).reduce(f64::max)
        }
    }
}

/// How deep a nest is open from the face of its jaw (y = 0) over all of `x`:
/// the highest box on the face that no wall of the nest goes into. 0 when a wall
/// stands at the face there.
pub(super) fn open_depth(shape: &NestShape, x: Range) -> f64 {
    if x.1 <= x.0 {
        return 0.0;
    }
    match shape {
        // Its walls come nearest at the ends of `x`.
        NestShape::Circle { diameter, centre } => {
            let half = |x: f64| (0.25 * diameter * diameter - (x - centre[0]).powi(2)).max(0.0).sqrt();
            let half = half(x.0).min(half(x.1));
            if half > 0.0 && centre[1] - half <= TOL { (centre[1] + half).max(0.0) } else { 0.0 }
        }
        NestShape::Outline { loops } => {
            let (mut depth, mut inside, middle) = (f64::INFINITY, false, 0.5 * (x.0 + x.1));
            for (a, b) in loops.iter().flat_map(|l| l.iter().zip(l.iter().cycle().skip(1))) {
                let y = |x: f64| a[1] + (b[1] - a[1]) * (x - a[0]) / (b[0] - a[0]);
                let (from, to) = (a[0].min(b[0]).max(x.0), a[0].max(b[0]).min(x.1));
                if from > to {
                    continue;
                }
                // This wall over `x`: a level or slanted one, or one straight in.
                let (y0, y1) = if a[0] == b[0] { (a[1], b[1]) } else { (y(from), y(to)) };
                if y0.max(y1) > TOL {
                    depth = depth.min(y0.min(y1));
                }
                if (a[0] > middle) != (b[0] > middle) && y(middle) > TOL {
                    inside = !inside;
                }
            }
            if inside && depth > TOL && depth.is_finite() { depth } else { 0.0 }
        }
    }
}

#[cfg(test)]
#[path = "seat_check_nest_tests.rs"]
mod tests;

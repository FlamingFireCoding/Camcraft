//! What a V2 Bore or a V2 Circular may count on of the program ahead (#4889),
//! beside the reader of the copies of a pattern folder (`copies`, `pilots`,
//! #9212), which reads the stock and the drills at each place. This only takes
//! away: a suppressed operation cuts nothing, a move with a pose of its own is
//! not along the axis of an upright hole, a probe that sets the work offset
//! moves all that was cut before it, and a copy that stands past the edge of
//! the plate of the first place has the raw stock.
//!
//! One function reads the program, `Inputs::of`. The answer and the stamp are
//! both made from it, so nothing drives a path that is not in its stamp.
//!
//! Provenance: our own document model of the program order (#3012).

use std::hash::Hasher;

use flecs_ecs::prelude::World;

use super::ahead::{Ahead, ahead_of, digest_of};
use super::copies::{Placing, V, near};
use super::pilots::{DrillAhead, drills_at_each_place};
use crate::geometry::Point3;
use crate::model;
use crate::operation::OpParams;

/// All that this module reads of the document.
struct Inputs {
    /// The operations ahead in the setup, and for each one if a probe after it sets a work offset.
    ahead: Vec<(Ahead, bool)>,
    /// An operation of the program stands before such a probe.
    moved: bool,
    /// The copies of the operation and of the ones ahead; none for one place.
    placing: Option<Placing>,
}

impl Inputs {
    fn of(world: &World, name: &str, setup: Option<&str>, with_moves: bool) -> Self {
        let ahead = ahead_of(world, name, setup, with_moves);
        let zero = |a: &Ahead| {
            let op = model::find_by_name(world, &a.name).and_then(|e| model::operation_of(world, &e));
            op.is_some_and(|op| !op.suppressed && matches!(op.params, OpParams::Probe { set_wcs: Some(_), .. }))
        };
        let probes: Vec<bool> = ahead.iter().map(zero).collect();
        let last = probes.iter().rposition(|p| *p).unwrap_or(0);
        let moved = ahead.iter().zip(&probes).take(last).any(|(a, probe)| !a.suppressed && !probe);
        let ahead = ahead.into_iter().enumerate().map(|(i, a)| (a, i < last)).collect();
        Self { ahead, moved, placing: Placing::of(world, name) }
    }

    /// What was cut ahead stands where it was planned, and the program cuts it.
    fn in_place(&self) -> bool {
        !self.moved && !self.ahead.iter().any(|(a, _)| a.cut && a.suppressed)
    }
}

/// The program ahead of one operation. The default is no drill.
#[derive(Debug, Clone, Default)]
pub struct Opened {
    /// The drills, one list for each place that the operation is cut at.
    places: Vec<Vec<DrillAhead>>,
    /// The places beside the first one.
    copies: Vec<V>,
    /// The stock that was lowered ahead does not count.
    raw: bool,
}

impl Opened {
    /// The program ahead of `name` in its setup.
    #[must_use]
    pub fn of(world: &World, name: &str, setup: Option<&str>) -> Self {
        let read = Inputs::of(world, name, setup, true);
        let raw = !read.in_place();
        let copies = read.placing.iter().flat_map(|p| p.own.iter().map(|(_, c)| *c)).filter(|c| !near(*c, [0.0; 3])).collect();
        let drills = read.ahead.into_iter().filter(|(a, before)| !before && !a.suppressed).map(|(a, _)| a).collect();
        let mut places = drills_at_each_place(read.placing.as_ref(), drills);
        places.iter_mut().flatten().for_each(|d| d.moves.retain(|m| m.axis.is_none() && m.rotary.is_none()));
        Self { places, copies, raw }
    }

    /// The grid of the program ahead tells the stock in the box of `reach` round `c` at each place. It has the cells of the plate of
    /// the first place only (`plate`): what a copy has beside them, or past the edge of the plate, is not in it.
    #[must_use]
    pub fn told(&self, plate: Option<(Point3, Point3)>, c: [f64; 2], reach: f64) -> bool {
        if self.raw {
            return false;
        }
        let Some((lo, hi)) = plate else { return self.copies.is_empty() };
        let (lo, hi) = ([lo.x, lo.y], [hi.x, hi.y]);
        let inside = |i: usize| c[i] - reach >= lo[i] && c[i] + reach <= hi[i];
        let meets = |o: &V, i: usize| c[i] + o[i] + reach > lo[i] && c[i] + o[i] - reach < hi[i];
        self.copies.iter().all(|o| (0..2).all(|i| inside(i) && meets(o, i)))
    }

    /// The radius that is open at each place, by `read`, the radius that the drills of one place opened there: the smallest one.
    pub fn open(&self, read: impl Fn(&[DrillAhead]) -> Option<f64>) -> f64 {
        self.places.iter().map(|drills| read(drills).unwrap_or(0.0)).reduce(f64::min).unwrap_or(0.0)
    }
}

/// All of [`Inputs`] into the stamp. The digest of an operation ahead has the signature of its path, which is its moves; one that cut
/// nothing gives nothing to the answer but its share in `moved`.
pub(crate) fn write(world: &World, name: &str, setup: Option<&str>, h: &mut std::hash::DefaultHasher) {
    let read = Inputs::of(world, name, setup, false);
    let put = |places: &[V], h: &mut std::hash::DefaultHasher| {
        h.write_usize(places.len());
        places.iter().flatten().for_each(|v| h.write_u64(v.to_bits()));
    };
    h.write_u8(u8::from(read.moved) + 2 * u8::from(read.placing.is_some()));
    if let Some(p) = &read.placing {
        put(&p.own.iter().map(|(_, c)| *c).collect::<Vec<V>>(), h);
    }
    for (a, before) in read.ahead.iter().filter(|(a, _)| a.cut) {
        h.write_u64(digest_of(std::slice::from_ref(a)));
        h.write_u8(u8::from(a.suppressed) + 2 * u8::from(*before));
        if let Some(p) = &read.placing {
            h.write_u8(u8::from(p.with(a)));
            put(&p.places(a), h);
        }
    }
}

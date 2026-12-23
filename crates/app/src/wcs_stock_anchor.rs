//! #8281: a WCS origin placed on one of the 27 points of the stock box
//! remembers that point (`schema::WcsStockAnchor`), so a later change of
//! the stock moves the origin with it (`SetStock`, one undo step). An
//! origin typed, picked or placed any other way has no anchor and stays.
//! This module reads and writes the anchor and turns its point words.
//!
//! Provenance: our own design notes over our own WCS and stock model; no
//! vendor material.

use flecs_ecs::prelude::*;

use crate::geometry::Aabb;
use crate::schema::WcsStockAnchor;

/// How far apart, in mm, an origin and an anchor point can be and still
/// count as "the origin is on that point" (the commands store the point
/// as computed, so a real match is exact to the last bits).
pub const SAME_MM: f64 = 1e-6;

/// The anchor of a WCS entity, if its origin was placed on a stock point.
#[must_use]
pub fn of_entity(world: &World, entity: &Entity) -> Option<WcsStockAnchor> {
    entity.entity_view(world).try_get::<&WcsStockAnchor>(Clone::clone)
}

/// The anchor of a setup's WCS as declared (`None`: the active setup).
#[must_use]
pub fn of_setup(world: &World, declared: Option<&str>) -> Option<WcsStockAnchor> {
    crate::setup::wcs_entity(world, declared).and_then(|e| of_entity(world, &e))
}

/// Write the anchor on a WCS entity: `None` removes it, so a fixed origin
/// is stored as absent (what every older file holds).
pub fn set(world: &World, entity: &Entity, anchor: Option<&WcsStockAnchor>) {
    let view = entity.entity_view(world);
    match anchor {
        Some(a) => {
            view.set(a.clone());
        }
        None => {
            view.remove(world.component::<WcsStockAnchor>());
        }
    }
}

/// The point of `cell` on box `b` (`model::anchor_point` with the stored
/// indices).
#[must_use]
pub fn point(b: &Aabb, cell: [u8; 3]) -> [f64; 3] {
    crate::model::anchor_point(b, cell.map(usize::from))
}

/// The cell of three axis indices, each 0 (low), 1 (centre) or 2 (high);
/// `None` for any other index.
#[must_use]
pub fn cell(index: [usize; 3]) -> Option<[u8; 3]> {
    let mut out = [0u8; 3];
    for (o, i) in out.iter_mut().zip(index) {
        *o = u8::try_from(i).ok().filter(|v| *v <= 2)?;
    }
    Some(out)
}

/// The index of a stock point word of MCP `set_wcs`: "min" 0, "center"
/// 1, "max" 2.
#[must_use]
pub fn index_of_word(word: &str) -> Option<u8> {
    match word {
        "min" => Some(0),
        "center" => Some(1),
        "max" => Some(2),
        _ => None,
    }
}

/// Whether `at` is on `cell` of box `b`.
#[must_use]
pub fn is_on(b: &Aabb, cell: [u8; 3], at: [f64; 3]) -> bool {
    point(b, cell).iter().zip(at).all(|(p, a)| (p - a).abs() <= SAME_MM)
}

#[cfg(test)]
mod tests {
    use super::{cell, index_of_word};

    #[test]
    fn a_cell_takes_three_indices_up_to_two() {
        assert_eq!(cell([0, 1, 2]), Some([0, 1, 2]));
        assert_eq!(cell([0, 3, 2]), None, "3 is not an index");
        assert_eq!(["min", "center", "max", "mid"].map(index_of_word), [Some(0), Some(1), Some(2), None]);
    }
}

//! #8281: the WCS moves that a new stock box brings. Each WCS anchored on
//! a point of the stock (`schema::WcsStockAnchor`) whose origin is still
//! on that point of the old box goes to the same point of the new box, in
//! the same undo step as the stock (`SetStock` holds the moves).
//!
//! Provenance: our own design notes over our own WCS and stock commands;
//! no vendor material.

use flecs_ecs::prelude::World;

use crate::commands::{CommandError, SetWcsOrigin};
use crate::geometry::{Aabb, Point3};
use crate::model;
use crate::schema::{Name, WcsStockAnchor};
use crate::wcs_stock_anchor::{is_on, point};

/// The origin moves for stock entity `stock` when its box becomes `new`.
/// An origin that something else moved off its anchored point stays
/// (it is no longer "on the corner"); an origin already on the new point
/// needs no move. A move that the WCS refuses (a rotary pivot pushed out
/// of range) refuses the stock change by name.
pub(super) fn followers(world: &World, stock: &str, new: Option<Aabb>) -> Result<Vec<SetWcsOrigin>, CommandError> {
    let (Some(new), Some(old)) = (new, model::stock_world_aabb_named(world, stock)) else {
        return Ok(Vec::new());
    };
    let mut anchored = Vec::new();
    world.each_entity::<(&Name, &WcsStockAnchor)>(|_, (name, anchor)| {
        if anchor.stock == stock {
            anchored.push((name.0.clone(), anchor.clone()));
        }
    });
    anchored.sort_by(|a, b| a.0.cmp(&b.0));
    let mut moves = Vec::new();
    for (name, anchor) in anchored {
        let Some(entity) = model::find_by_name(world, &name).filter(|e| model::is_wcs(world, e)) else {
            continue;
        };
        let Some(at) = model::transform_of(world, &entity).map(|l| [l.pos.x, l.pos.y, l.pos.z]) else {
            continue;
        };
        if !is_on(&old, anchor.cell, at) || is_on(&new, anchor.cell, at) {
            continue;
        }
        let [x, y, z] = point(&new, anchor.cell);
        moves.push(SetWcsOrigin::following(world, &name, anchor, Point3::new(x, y, z))?);
    }
    Ok(moves)
}

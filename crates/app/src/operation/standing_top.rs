//! #9164: how high the stock stands in a setup with "Its own stock" in the hold
//! of the setup before it. The new block takes only the material over its own
//! outline away, so the rest stands round it to its old height. The first
//! traverse of an operation comes from an unknown X/Y and goes over all of it.
//!
//! The height is the one of the program sim ([`crate::rest::standing_stock`]).
//! Where the sim refuses the program ahead, it is the top of the uncut blocks
//! that the stock comes from: no cut makes a block higher.
//!
//! Provenance: our own design over our own program sim.

use std::sync::{Arc, PoisonError};

use flecs_ecs::prelude::World;

use crate::cl::TiltedFrame;
use crate::geometry::{Point3, transform_point};
use crate::stock_sim::carry::{self, Entry};
use crate::stock_sim::{Columns, Dexel};

/// The stock that stands, by the digest of the program ahead that made it.
pub(crate) type StandingGrids = std::sync::Mutex<std::collections::HashMap<u64, Arc<Dexel>>>;

/// The grids that are kept: one for each setup of a usual document.
const KEPT: usize = 8;

/// The highest point of the stock that stands in `setup` when the program gets
/// to it, along the tool axis of `frame` (`None`: world Z). Minus infinity when
/// the setup's own stock is all there is.
pub(super) fn of(world: &World, op_name: &str, setup: Option<&str>, frame: Option<&TiltedFrame>, grids: &StandingGrids) -> f64 {
    let height = |p: Point3| frame.map_or(p.z, |f| f.z_local(p));
    let Some(key) = crate::rest::clipped_digest(world, op_name, setup) else { return f64::NEG_INFINITY };
    let kept = grids.lock().unwrap_or_else(PoisonError::into_inner).get(&key).cloned();
    let grid = match kept {
        Some(grid) => Ok(grid),
        // A refusal is not kept: the digest does not say that a cut ahead was
        // generated since.
        None => crate::rest::standing_stock(world, op_name, setup).and_then(|g| g.map(Arc::new).ok_or_else(|| "no stock".to_owned())),
    };
    let Ok(grid) = grid else { return uncut_top(world, setup, height) };
    let top = grid_top(&grid, height);
    let mut kept = grids.lock().unwrap_or_else(PoisonError::into_inner);
    if kept.len() >= KEPT && !kept.contains_key(&key) {
        kept.clear();
    }
    kept.insert(key, grid);
    top
}

/// The highest corner of a column of `grid`. A column stands for its whole cell.
fn grid_top(grid: &Dexel, height: impl Fn(Point3) -> f64) -> f64 {
    let cols = Columns::of_grid(grid);
    let half = 0.5 * cols.cell();
    let mut top = f64::NEG_INFINITY;
    for iy in 0..cols.ny() {
        for ix in 0..cols.nx() {
            let z = cols.top_at(ix, iy);
            if !z.is_finite() {
                continue;
            }
            let c = cols.center(ix, iy);
            for (dx, dy) in [(-half, -half), (half, -half), (-half, half), (half, half)] {
                top = top.max(height(Point3::new(c.x + dx, c.y + dy, z)));
            }
        }
    }
    top
}

/// The highest corner of the blocks that the stock of `setup` comes from, back
/// to the last new block, as each of them stands in `setup`.
fn uncut_top(world: &World, setup: Option<&str>, height: impl Fn(Point3) -> f64) -> f64 {
    let mut top = f64::NEG_INFINITY;
    let Some(into) = crate::setup::effective(world, setup) else { return top };
    let mut at = into.clone();
    while let Some(before) = crate::setup_stock::previous(world, &at) {
        let stays = carry::one_machine(world, &before, &at).is_ok()
            && matches!(carry::entry(world, Some(&before), Some(&at)), Ok(Entry::Clip | Entry::Carry(_)));
        let turn = crate::setup_relative::transform_between(world, &before, &into);
        let (true, Ok(turn)) = (stays, turn) else { break };
        if let Some(b) = crate::model::stock_world_aabb_for(world, Some(&before)) {
            for x in [b.min.x, b.max.x] {
                for y in [b.min.y, b.max.y] {
                    for z in [b.min.z, b.max.z] {
                        top = top.max(height(transform_point(Point3::new(x, y, z), turn.pos, turn.rot)));
                    }
                }
            }
        }
        at = before;
    }
    top
}

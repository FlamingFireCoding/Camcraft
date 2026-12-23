//! #8281: the WCS moves that a stock change brings. Each WCS anchored on
//! a point of the stock (`WcsStockAnchor`) whose origin is still on that
//! point of the old box goes to the same point of the new box, in the
//! same undo step as the stock. Every command that writes a stock box
//! holds one [`WcsFollow`]: `SetStock`, `MoveModel` (a stock that follows
//! the part), `AlignPartToSetup` (a re-fitted stock) and `UpdateModel` (a
//! from-model stock rewritten by a re-import).
//!
//! Provenance: our own design notes over our own WCS and stock commands;
//! no vendor material.

use flecs_ecs::prelude::{Entity, World};

use crate::commands::{Command, CommandError, SetWcsOrigin};
use crate::geometry::{Aabb, Point3, Triangle};
use crate::model;
use crate::schema::Name;
use crate::wcs_stock_anchor::{WcsStockAnchor, is_on, point};

/// The origin moves of one stock change, applied and undone with it.
#[derive(Default)]
pub struct WcsFollow {
    /// Origins that go to the same point of the new box.
    moves: Vec<SetWcsOrigin>,
    /// Anchored origins that something moved off their point: they stay,
    /// and the status line says so.
    stayed: Vec<String>,
    /// Origins held where they are with the anchor dropped
    /// ([`WcsFollow::holding_program_z`]).
    fixed: Vec<SetWcsOrigin>,
}

impl WcsFollow {
    /// The moves for each (stock entity, its box after the change). An
    /// origin already on the new point needs no move. A move that the WCS
    /// refuses (a rotary pivot pushed out of range) refuses the change.
    pub(super) fn of<'a>(world: &World, changes: impl IntoIterator<Item = (&'a str, Option<Aabb>)>) -> Result<Self, CommandError> {
        let mut out = Self::default();
        for (stock, new) in changes {
            let (Some(new), Some(old)) = (new, model::stock_world_aabb_named(world, stock)) else { continue };
            for (name, anchor, at) in anchored(world, stock) {
                if is_on(&new, anchor.cell, at) {
                    continue;
                }
                if !is_on(&old, anchor.cell, at) {
                    out.stayed.push(name);
                    continue;
                }
                let [x, y, z] = point(&new, anchor.cell);
                out.moves.push(SetWcsOrigin::following(world, &name, anchor, Point3::new(x, y, z))?);
            }
        }
        Ok(out)
    }

    /// The moves for each stock entity in `copies` when its facets become
    /// `tris` at its own placement (`UpdateModel`'s from-model copies).
    pub(super) fn of_copies(world: &World, copies: &[Entity], tris: &[Triangle]) -> Result<Self, CommandError> {
        let named: Vec<(String, Option<Aabb>)> = copies
            .iter()
            .filter_map(|e| Some((model::name_of(world, e)?, model::placed_facets_aabb(tris, model::transform_of(world, e).unwrap_or_default()))))
            .collect();
        Self::of(world, named.iter().map(|(n, b)| (n.as_str(), *b)))
    }

    /// The same change, but an origin it would move along Z stays where it
    /// is and drops its anchor (`face_to_size` places its new box from
    /// program Z, which must keep the meaning the user typed). A move in
    /// X and Y only goes ahead.
    pub(super) fn holding_program_z(mut self, world: &World) -> Result<Self, CommandError> {
        let (z, keep): (Vec<_>, Vec<_>) = std::mem::take(&mut self.moves).into_iter().partition(SetWcsOrigin::moves_z);
        self.moves = keep;
        for m in z {
            let here = model::find_by_name(world, m.entity_name()).and_then(|e| model::transform_of(world, &e)).unwrap_or_default();
            self.fixed.push(SetWcsOrigin::for_planned_origin(world, m.entity_name(), m.entity_name(), here.pos)?.unanchored());
        }
        Ok(self)
    }

    /// (WCS entity, new origin) of each origin this change moves.
    #[must_use]
    pub fn moved(&self) -> Vec<(&str, Point3)> {
        self.moves.iter().map(|w| (w.entity_name(), w.origin())).collect()
    }

    /// The WCS entities anchored on the stock that stay, off their point.
    #[must_use]
    pub fn stayed(&self) -> &[String] {
        &self.stayed
    }

    /// The WCS entities held where they are with the anchor dropped.
    pub fn fixed(&self) -> impl Iterator<Item = &str> {
        self.fixed.iter().map(SetWcsOrigin::entity_name)
    }

    pub(super) fn apply(&self, world: &World) {
        for wcs in self.moves.iter().chain(&self.fixed) {
            wcs.apply(world);
        }
    }

    pub(super) fn invert(&self, world: &World) {
        for wcs in self.moves.iter().chain(&self.fixed).rev() {
            wcs.invert(world);
        }
    }
}

/// (WCS entity, anchor, origin) of each placed WCS anchored on `stock`,
/// by name.
fn anchored(world: &World, stock: &str) -> Vec<(String, WcsStockAnchor, [f64; 3])> {
    let mut names = Vec::new();
    world.each_entity::<(&Name, &WcsStockAnchor)>(|_, (name, anchor)| {
        if anchor.stock == stock {
            names.push((name.0.clone(), anchor.clone()));
        }
    });
    names.sort_by(|a, b| a.0.cmp(&b.0));
    names
        .into_iter()
        .filter_map(|(name, anchor)| {
            let entity = model::find_by_name(world, &name).filter(|e| model::is_wcs(world, e))?;
            let at = model::transform_of(world, &entity)?.pos;
            Some((name, anchor, [at.x, at.y, at.z]))
        })
        .collect()
}

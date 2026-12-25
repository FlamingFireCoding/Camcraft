//! #8281: the WCS moves that a stock change brings. Each WCS anchored on
//! a point of the stock (`WcsStockAnchor`) whose origin is still on that
//! point of the old box goes to the same point of the new box, in the
//! same undo step as the stock. Every command that writes a stock box
//! holds one [`WcsFollow`]: `SetStock`, `MoveModel` (a stock that follows
//! the part), `AlignPartToSetup` (a re-fitted stock) and `UpdateModel` (a
//! from-model stock rewritten by a re-import). An anchor whose setup does
//! not read that stock (it takes what an earlier setup leaves) does not
//! count: its origin stays (`wcs_stock_anchor::counts`). A command that
//! makes a setup stop reading its own block (`SetSetupStockSource`, a turn,
//! a link, `DeleteSetup`) holds one too: [`WcsFollow::onto_carried`].
//!
//! Provenance: our own design notes over our own WCS and stock commands;
//! no vendor material.

use flecs_ecs::prelude::{Entity, World};

use crate::commands::{Command, CommandError, SetWcsOrigin};
use crate::geometry::{Aabb, Point3, Triangle};
use crate::model;
use crate::schema::Name;
use crate::setup_rehold::Rehold;
use crate::wcs_stock_anchor::{WcsStockAnchor, counts, holds, is_on, point};

/// The origin moves of one stock change, applied and undone with it.
#[derive(Default)]
pub struct WcsFollow {
    /// Origins that go to the same point of the new box.
    moves: Vec<SetWcsOrigin>,
    /// Origins held where they are with the anchor dropped
    /// ([`WcsFollow::holding_program_z`]).
    fixed: Vec<SetWcsOrigin>,
}

impl WcsFollow {
    /// The moves for each (stock entity, its box after the change). An
    /// origin already on the new point needs no move. A move that the WCS
    /// refuses (a rotary pivot pushed out of range) refuses the change.
    pub(super) fn of<'a>(world: &World, changes: impl IntoIterator<Item = (&'a str, Option<Aabb>)>) -> Result<Self, CommandError> {
        Self::after(world, changes, &Rehold::default())
    }

    /// [`WcsFollow::of`] for a command that also writes the holds `rehold`:
    /// the anchors are read on the setups as it leaves them.
    pub(super) fn after<'a>(
        world: &World,
        changes: impl IntoIterator<Item = (&'a str, Option<Aabb>)>,
        rehold: &Rehold,
    ) -> Result<Self, CommandError> {
        let mut out = Self::default();
        for (stock, new) in changes {
            let (Some(new), Some(old)) = (new, model::stock_world_aabb_named(world, stock)) else { continue };
            for (name, anchor, at) in anchored(world, stock) {
                if is_on(&new, anchor.cell, at) || !counts(world, &name, &anchor, rehold) {
                    continue;
                }
                // Something moved it off its point: it stays
                // (`wcs_origin_watch` names it on the status line).
                if !is_on(&old, anchor.cell, at) {
                    continue;
                }
                let [x, y, z] = point(&new, anchor.cell);
                out.moves.push(SetWcsOrigin::following(world, &name, anchor, Point3::new(x, y, z))?);
            }
        }
        out.onto_carried(world, rehold)?;
        Ok(out)
    }

    /// The moves of a command that writes the holds `rehold` and no stock.
    pub(super) fn rehold(world: &World, rehold: &Rehold) -> Result<Self, CommandError> {
        Self::after(world, [], rehold)
    }

    /// A setup that stops reading its own block takes what an earlier setup
    /// leaves. An origin that went with the own block, away from the block
    /// that setup stands on from now, goes to the same point of that one:
    /// left behind, it would be off the material by the size of the change.
    /// With the two blocks alike (a datum copy) nothing moves, a turn
    /// included: the origin stays as it did before #8281.
    fn onto_carried(&mut self, world: &World, rehold: &Rehold) -> Result<(), CommandError> {
        for setup in crate::setup::names(world) {
            let wcs = crate::setup::wcs_entity_name(world, Some(&setup));
            let Some(entity) = model::find_by_name(world, &wcs).filter(|e| model::is_wcs(world, e)) else { continue };
            let (Some(anchor), Some(at)) = (crate::wcs_stock_anchor::of_entity(world, &entity), model::transform_of(world, &entity)) else { continue };
            let at = [at.pos.x, at.pos.y, at.pos.z];
            if !holds(world, &wcs, &anchor, at) || counts(world, &wcs, &anchor, rehold) {
                continue;
            }
            let Some((now, then)) = rehold.carried_block(world, &setup) else { continue };
            if !is_on(&now, anchor.cell, at) {
                let [x, y, z] = point(&then, anchor.cell);
                self.moves.push(SetWcsOrigin::following(world, &wcs, anchor, Point3::new(x, y, z))?);
            }
        }
        Ok(())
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

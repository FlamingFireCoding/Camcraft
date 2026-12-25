//! #8281: the WCS moves that a stock change brings. Each WCS anchored on
//! a point of the stock (`WcsStockAnchor`) whose origin is still on that
//! point of the old box goes to the same point of the new box, in the
//! same undo step as the stock. Every command that writes a stock box
//! holds one [`WcsFollow`]: `SetStock`, `MoveModel` (a stock that follows
//! the part), `AlignPartToSetup` (a re-fitted stock) and `UpdateModel` (a
//! from-model stock rewritten by a re-import). So does each command that
//! changes which stock a setup reads (`SetSetupStockSource`, a turn, a
//! link and its end, `DeleteSetup`). The box is the one the setup reads
//! ([`goes_to`]): its own block, or, when it takes what an earlier setup
//! leaves, the block that stock is cut from. A change of a block that the
//! setup does not read moves nothing.
//!
//! Provenance: our own design notes over our own WCS and stock commands;
//! no vendor material.

use flecs_ecs::prelude::{Entity, World};

use crate::commands::{Command, CommandError, SetWcsOrigin};
use crate::geometry::{Aabb, Point3, Triangle};
use crate::model;
use crate::schema::{Location, Name};
use crate::setup_rehold::Rehold;
use crate::wcs_stock_anchor::{SAME_MM, WcsStockAnchor, counts, is_on, point};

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
    /// The moves for each (stock entity, its new facets, their placement)
    /// that the user states.
    pub(super) fn of<'a>(world: &World, stocks: impl IntoIterator<Item = (&'a str, &'a [Triangle], Location)>) -> Result<Self, CommandError> {
        Self::after(world, &Rehold { stocks: stocks.into_iter().collect(), ..Default::default() })
    }

    /// The same for the stocks that go with the part.
    pub(super) fn with_part<'a>(world: &World, stocks: impl IntoIterator<Item = (&'a str, &'a [Triangle], Location)>) -> Result<Self, CommandError> {
        Self::after(world, &Rehold { stocks: stocks.into_iter().collect(), with_part: true, ..Default::default() })
    }

    /// The moves of a command that writes `rehold`: each anchored origin on
    /// its point of the stock its setup reads until now goes to the same
    /// point of the stock its setup reads then. One that something moved off
    /// its point stays (`wcs_origin_watch` names it on the status line). A
    /// move that the WCS refuses (a rotary pivot pushed out of range)
    /// refuses the change.
    pub(super) fn after(world: &World, rehold: &Rehold) -> Result<Self, CommandError> {
        let mut out = Self::default();
        for (name, anchor, at) in anchored(world) {
            let Some((to, left)) = goes_to(world, &name, &anchor, at, rehold) else { continue };
            let apart = |p: [f64; 3]| to.iter().zip(p).any(|(a, b)| (a - b).abs() > SAME_MM);
            // The place where it stands is none to go back to.
            let left = left.filter(|l| apart(*l));
            // A stale `left` is written over even where nothing moves.
            if apart(at) || anchor.left != left {
                let placed = Some(anchor.placed.unwrap_or(at)).filter(|p| apart(*p));
                let anchor = WcsStockAnchor { left, placed, ..anchor };
                out.moves.push(SetWcsOrigin::following(world, &name, anchor, Point3::new(to[0], to[1], to[2]))?);
            }
        }
        Ok(out)
    }

    /// The moves for each stock entity in `copies` when its facets become
    /// `tris` at its own placement (`UpdateModel`'s from-model copies).
    pub(super) fn of_copies(world: &World, copies: &[Entity], tris: &[Triangle]) -> Result<Self, CommandError> {
        let named: Vec<(String, Location)> =
            copies.iter().filter_map(|e| Some((model::name_of(world, e)?, model::transform_of(world, e).unwrap_or_default()))).collect();
        Self::with_part(world, named.iter().map(|(n, at)| (n.as_str(), tris, *at)))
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

/// Where the origin `at` of the WCS `wcs` goes with the command `rehold`,
/// and the place its anchor then remembers (`WcsStockAnchor::left`): the
/// anchored point of the stock its setup reads then. `None` when it is not on
/// that point of the stock its setup reads until now, or when two setups that
/// do not both read the anchor's stock place that WCS (no one block is right
/// for both).
fn goes_to(world: &World, wcs: &str, anchor: &WcsStockAnchor, at: [f64; 3], rehold: &Rehold) -> Option<([f64; 3], Option<[f64; 3]>)> {
    let before = Rehold::default();
    let mut placing = crate::setup::names(world).into_iter().filter(|n| crate::setup::wcs_entity_name(world, Some(n)) == wcs);
    let setup = placing.next().filter(|_| placing.next().is_none());
    let standing = |r: &Rehold| r.standing_block(world, setup.as_deref()?);
    let own = |r: &Rehold| Some((point(&r.own_block(world, &anchor.stock)?, anchor.cell), None));
    let on = |b: Option<Aabb>| b.is_some_and(|b| is_on(&b, anchor.cell, at));
    let (was, now) = (counts(world, wcs, anchor, &before), counts(world, wcs, anchor, rehold));
    let on_own = || on(before.own_block(world, &anchor.stock));
    // The place left on the own block goes with that block when the part takes
    // the block along; a block that the user states while the setup does not
    // read it leaves the place alone.
    let left = anchor.left.filter(|_| !was).unwrap_or(at);
    let left_is_on = || before.own_block(world, &anchor.stock).is_some_and(|b| is_on(&b, anchor.cell, left));
    let kept = || {
        let goes = rehold.with_part && left_is_on();
        Some(rehold.own_block(world, &anchor.stock).filter(|_| goes).map_or(left, |b| point(&b, anchor.cell)))
    };
    match (was, now) {
        (true, true) => own(rehold).filter(|_| on_own()),
        (true, false) => standing(rehold).filter(|_| on_own()).map(|b| (point(&b, anchor.cell), kept())),
        (false, false) => standing(rehold).filter(|_| on(standing(&before))).map(|b| (point(&b, anchor.cell), kept())),
        // Back on its own stock: a new block in another hold (#320). In the
        // hold of the setup before it that stock may be larger than what
        // stands there, so the origin goes onto it only if it left that very
        // point; else to where the user placed it, as if nothing had followed.
        (false, true) if on(standing(&before)) => {
            let new = setup.as_deref().is_some_and(|s| rehold.new_hold(world, s));
            if new || left_is_on() { own(rehold) } else { Some((anchor.placed.unwrap_or(at), None)) }
        }
        // Placed on its own block while that did not count: with it again.
        (false, true) => own(rehold).filter(|_| on_own()),
    }
}

/// (WCS entity, anchor, origin) of each placed WCS that holds an anchor,
/// by name.
fn anchored(world: &World) -> Vec<(String, WcsStockAnchor, [f64; 3])> {
    let mut names = Vec::new();
    world.each_entity::<(&Name, &WcsStockAnchor)>(|_, (name, anchor)| {
        names.push((name.0.clone(), anchor.clone()));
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

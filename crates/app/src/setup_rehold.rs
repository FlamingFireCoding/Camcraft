//! #8281: the stock a setup will start from once a command has written the
//! holds it plans. A command that turns a part, or places one setup
//! relative to another, can change the #317 rule's answer
//! ([`crate::setup_stock::implicit`]): a setup that read its own block then
//! takes what the setup before it leaves, or the other way round. The
//! origins that go with a changed stock (`commands::wcs_follow_stock`) are
//! decided on the setup as the command leaves it.
//!
//! Provenance: our own reading of our own setup rules (#316, #317, #320);
//! no vendor material.

use flecs_ecs::prelude::World;

use crate::geometry::Aabb;
use crate::schema::Location;
use crate::setup_align::{compose, inverse, stored};
use crate::setup_stock::StockSource;

/// The holds one command writes; the default writes none, so it reads the
/// document as it stands.
#[derive(Default)]
pub struct Rehold<'a> {
    /// Each setup whose part alignment changes, with the new alignment.
    pub turned: Vec<(&'a str, Option<Location>)>,
    /// (setup, parent): the setup the command places relative to another.
    pub linked: Option<(&'a str, &'a str)>,
    /// (setup, source): the stock source the command picks.
    pub picked: Option<(&'a str, StockSource)>,
    /// The setup the command deletes.
    pub removed: Option<&'a str>,
}

impl Rehold<'_> {
    fn alignment(&self, world: &World, setup: &str) -> Option<Location> {
        match self.turned.iter().find(|(n, _)| *n == setup) {
            Some((_, next)) => *next,
            None => stored(world, setup),
        }
    }

    fn parent(&self, world: &World, setup: &str) -> Option<String> {
        match self.linked {
            Some((n, parent)) if n == setup => Some(parent.to_owned()),
            _ => crate::setup_relative::relative_to(world, setup),
        }
    }

    /// The setup that stands before `setup` once the command is written.
    fn previous(&self, world: &World, setup: &str) -> Option<String> {
        let names: Vec<String> = crate::setup::names(world).into_iter().filter(|n| self.removed != Some(n.as_str())).collect();
        let i = names.iter().position(|n| n == setup)?;
        names.get(i.checked_sub(1)?).cloned()
    }

    /// [`crate::setup_stock::effective`] as the command leaves it.
    #[must_use]
    pub fn source(&self, world: &World, setup: &str) -> Option<StockSource> {
        let prev = self.previous(world, setup)?;
        let picked = self.picked.filter(|(n, _)| *n == setup).map(|(_, s)| s);
        if let Some(picked) = picked.or_else(|| crate::setup_stock::stored(world, setup)) {
            return Some(picked);
        }
        let linked = self.parent(world, setup).as_deref() == Some(prev.as_str());
        let same_hold = crate::setup_relative::same(self.alignment(world, &prev), self.alignment(world, setup));
        Some(if linked || !same_hold { StockSource::FromPrevious } else { StockSource::Own })
    }

    /// Whether `setup` starts from its own stock block.
    #[must_use]
    pub fn reads_own(&self, world: &World, setup: &str) -> bool {
        self.source(world, setup) != Some(StockSource::FromPrevious)
    }

    /// The uncut block that `setup` stands on once it takes what the setups
    /// before it leave: the block of the first of them that starts from its
    /// own stock. (Where it stands in the frame `setup` holds now, and in
    /// the frame `setup` holds after the command.) `None` when `setup` reads
    /// its own stock, or that block cannot be placed.
    #[must_use]
    pub fn carried_block(&self, world: &World, setup: &str) -> Option<(Aabb, Aabb)> {
        let mut from = setup.to_owned();
        for _ in crate::setup::names(world) {
            if self.reads_own(world, &from) {
                break;
            }
            from = self.previous(world, &from)?;
        }
        if from == setup || !self.reads_own(world, &from) {
            return None;
        }
        let tris = crate::model::world_facets(world, &crate::setup::stock_entity(world, Some(&from))?)?;
        let out = inverse(stored(world, &from).unwrap_or_default());
        let seen = |held: Option<Location>| crate::model::placed_facets_aabb(&tris, compose(held.unwrap_or_default(), out));
        Some((seen(stored(world, setup))?, seen(self.alignment(world, setup))?))
    }
}

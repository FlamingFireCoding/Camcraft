//! The scoped salt of #7575: the rotary verify reads the flute against
//! the part now, so a cache judged before it may hold a clean verdict on
//! a program that gouges. Each rotary kind's cache reads Stale once. The
//! salt also carries the turns that the verdict read (#7667,
//! `rotary_turns`): a program judged clean on a machine with one A
//! rotary is not judged for a machine whose control turns B in the same
//! block, so mounting another chain reads Stale and the post refuses
//! until a regenerate. No other kind's stamp moves.
//! Provenance: our own staleness design (`stamp`, the scoped-salt
//! pattern of #7117 and #7342); no vendor material.

use std::hash::Hasher;

use flecs_ecs::prelude::World;

use super::OpParams;

/// Write the #7575 salt and the machine's turns for a rotary kind.
pub(super) fn write(world: &World, setup: Option<&str>, params: &OpParams, h: &mut std::hash::DefaultHasher) {
    if super::rotary_law::rotary_tolerance(params).is_none() || skip_salt() {
        return;
    }
    h.write(b"rotary-flute-7575");
    let turns = super::rotary_turns::of(crate::machine::of_setup(world, setup).1.as_ref());
    h.write(format!("{turns:?}").as_bytes());
}

#[cfg(test)]
thread_local! {
    /// Test seam: digest as a document saved before the salt did.
    static SKIP_SALT: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

#[cfg(test)]
fn skip_salt() -> bool {
    SKIP_SALT.with(std::cell::Cell::get)
}

#[cfg(not(test))]
const fn skip_salt() -> bool {
    false
}

#[cfg(test)]
#[path = "stamp_7575_tests.rs"]
mod tests;

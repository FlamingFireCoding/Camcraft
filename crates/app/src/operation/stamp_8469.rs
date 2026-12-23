//! The scoped salt of #8469: an inside 2D Contour whose entry is not a
//! Ramp and whose level transition is a straight Ramp no longer ramps a
//! lower level in a straight chord across the uncut core; it zig-zags
//! along the lead-in and the ring. The path moves on unchanged inputs, so
//! a cache made before (which can hold that chord under `OpStatus::Ok`)
//! reads Stale once and refuses to post until regenerated. A Ramp entry, a
//! zig-zag entry ramp (its ramp angle over 0), the Outside side and every
//! other kind keep their stamp.
//! Provenance: our own staleness design (`stamp`, the #3704 law, the
//! #8267 / #8279 pattern); no vendor material.

use std::hash::Hasher;

use super::OpParams;
use crate::machining2d::Side;
use crate::machining3d::Entry3D;

/// Whether this op can hold a lower level's straight Ramp-transition
/// chord that #8469 replaced (the bore side: Inside, or Auto that the
/// application may resolve to Inside).
pub(super) fn applies(params: &OpParams) -> bool {
    let OpParams::Contour { entry, links, side, .. } = params else {
        return false;
    };
    *side != Side::Outside && *entry != Entry3D::Ramp && links.transition == Some(Entry3D::Ramp) && !links.approach.ramp_zigs()
}

/// Write the #8469 salt into `h` where [`applies`] holds.
pub(super) fn write(params: &OpParams, h: &mut std::hash::DefaultHasher) {
    if applies(params) && !skip_salt() {
        h.write(b"contour-ramp-transition-on-path-8469");
    }
}

#[cfg(test)]
thread_local! {
    /// Test seam (#8469): digest as a document saved before the salt did.
    static SKIP_RAMP_TRANSITION_SALT: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

#[cfg(test)]
fn skip_salt() -> bool {
    SKIP_RAMP_TRANSITION_SALT.with(std::cell::Cell::get)
}

#[cfg(not(test))]
const fn skip_salt() -> bool {
    false
}

#[cfg(test)]
#[path = "stamp_8469_tests.rs"]
mod tests;

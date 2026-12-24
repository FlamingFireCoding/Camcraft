//! The entry settings of the V2 2D Pocket (#7794): the descent angle of the
//! helix that enters each level, read from the pitch or the angle that the
//! old planner reads for that level, and the pre-drilled entry, refused by
//! name. Provenance: our own design record
//! `docs/decisions/7794-v2-pocket-entries.md`; the pitch of a helix of
//! radius r at angle a is 2 pi r tan(a) (Machinery's Handbook, helical
//! interpolation).

use crate::entry::Entry3D;
use crate::links::Links;

use super::PocketParams;

/// The refusal of a pre-drilled entry (#3750 puts it first in the entry
/// order): the pocket recipe opens its rings from a helix centred on its
/// seed, and has no entry into a hole.
pub(super) const PREDRILLED: &str = "does not plan a pre-drilled entry yet: its rings open from a helix; turn Pre-drilled entry off";

/// `links` with the two helix settings of the approach at their defaults:
/// they are planned here, and `supported_approach` reads the rest. A
/// pre-drilled entry is refused by name first.
pub(super) fn cleared(links: &Links) -> Result<Links, &'static str> {
    if links.approach.predrilled {
        return Err(PREDRILLED);
    }
    let mut out = *links;
    let d = crate::approach::Approach::DEFAULT;
    (out.approach.helix_pitch, out.approach.helix_angle) = (d.helix_pitch, d.helix_angle);
    Ok(out)
}

/// How much a fitted pitch is raised (relative) so that the kernel's whole
/// half-turns, rounded up from the drop, come out at exactly the turns of
/// the fit and not one half-turn more: 1e-12 of the pitch, far under any
/// tolerance of the path.
const FIT: f64 = 1e-12;

/// The pitch (mm per turn) that the old planner asks for the helix of the
/// level at `z`, `prev` the level above it (`None` at the first), as
/// `descent::plan_arm` reads it: after the first level of a Helix level
/// transition, `links.helix_pitch`, and with 0 there its own law of one turn
/// for each 2 r of drop (`links::helix_turns`); else the entry's helix angle
/// or pitch (`Approach::entry_pitch`). 0 when no pitch is asked: a Helix
/// transition of pitch 0 after an entry of pitch 0 keeps the V2 law, as V2
/// planned it before #7794.
fn asked(p: &PocketParams, prev: Option<f64>) -> f64 {
    let (links, r) = (&p.links, p.helix_radius);
    let entry = links.approach.entry_pitch(r);
    match prev {
        Some(_) if links.transition == Some(Entry3D::Helix) && links.helix_pitch > 0.0 => links.helix_pitch,
        Some(_) if links.transition == Some(Entry3D::Helix) && entry > 0.0 => 2.0 * r,
        _ => entry,
    }
}

/// The descent angle (degrees) of the helix of the level at `z`, `prev` the
/// level above it (`None` at the first); each V2 helix starts `air` over the
/// top (#7786). The pitch asked (`asked`) is capped as the old planner caps
/// it (`links::helix_turns`, at least one whole turn): its drop of the level
/// in whole turns of at most that pitch. That cap is then fitted in whole
/// turns to the V2 drop from the top plus `air`, so the helix starts there
/// exactly, under the clearance plane, and is never steeper than the old
/// planner's helix of the level nor than the pitch asked. No pitch asked
/// keeps the V2 law: the ramp angle of the links. `validate` holds each
/// pitch at 0 or more and each angle under 90 degrees.
pub(super) fn helix_angle(p: &PocketParams, prev: Option<f64>, z: f64, air: f64) -> f64 {
    let (pitch, r) = (asked(p, prev), p.helix_radius);
    if !(pitch > 0.0 && r > 0.0) {
        return p.links.ramp_angle;
    }
    let whole = |drop: f64, per: f64| drop / (drop / per).ceil().max(1.0);
    // The old planner's helix of the first level starts at the plunge height
    // over the top (`descent::descent_from`), of each later one at the level above.
    let from = prev.unwrap_or((p.top_z + p.links.approach.plunge_height).min(p.clearance_z));
    let fitted = whole((p.top_z - z) + air, whole(from - z, pitch)) * (1.0 + FIT);
    (fitted / (std::f64::consts::TAU * r)).atan().to_degrees()
}

#[cfg(test)]
#[path = "pocket_v2_entry_tests.rs"]
mod tests;

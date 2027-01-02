//! The entry settings of the V2 2D Pocket (#7794): the descent angle of the
//! helix that enters each level, from the pitch or the angle that the page
//! shows for that level, the upper limit of that angle, and the pre-drilled
//! entry, refused by name. Provenance: our own design record
//! `docs/decisions/7794-v2-pocket-entries.md`; the pitch of a helix of
//! radius r at angle a is 2 pi r tan(a) (Machinery's Handbook, helical
//! interpolation).

use crate::entry::Entry3D;
use crate::links::Links;

use super::super::v2_shared::steepest;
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

/// The pitch of the Helix level transition, the row "Descent helix pitch":
/// a number that stays stored while its row is hidden neither drives a path
/// nor refuses one.
fn transition_pitch(links: &Links) -> f64 {
    if links.transition == Some(Entry3D::Helix) { links.helix_pitch } else { 0.0 }
}

/// True when a helix pitch or a helix angle is set: the circles round an
/// island (`islands`) open from a helix of the ramp angle and read none.
pub(super) fn pitched(links: &Links) -> bool {
    let (a, d) = (&links.approach, crate::approach::Approach::DEFAULT);
    transition_pitch(links) != 0.0 || a.helix_pitch != d.helix_pitch || a.helix_angle != d.helix_angle
}

/// The refusal of a typed pitch or angle that goes down steeper than
/// [`steepest`] on the helix radius: 15 degrees, or less where the maker of
/// the tool states less (`max_ramp`). It names the field of the page and the
/// most it may hold. The ramp angle of the links is not read here: it drives
/// each level that has no pitch of its own, as before #7794.
pub(super) fn too_steep(p: &PocketParams, max_ramp: Option<f64>) -> Option<String> {
    let (a, round) = (&p.links.approach, std::f64::consts::TAU * p.helix_radius);
    let (most, stated) = steepest(max_ramp);
    let degrees = |pitch: f64| (pitch / round).atan().to_degrees();
    let entry = if a.helix_angle > 0.0 { ("Helix angle", a.helix_angle, true) } else { ("Helix pitch", a.helix_pitch, false) };
    let fields = [entry, ("Descent helix pitch", transition_pitch(&p.links), false)];
    let (field, deg, angle) = fields
        .into_iter()
        .filter(|(_, typed, _)| *typed > 0.0 && round > 0.0)
        .map(|(field, typed, angle)| (field, if angle { typed } else { degrees(typed) }, angle))
        .find(|(_, deg, _)| most <= 0.0 || *deg > most + 1e-9)?;
    let head = format!("cannot enter by a helix of {deg:.2} degrees, set by {field}");
    if most <= 0.0 {
        return Some(format!("{head}: the maker of this tool allows no ramp. Use another tool"));
    }
    let who = if stated { "the maker of this tool allows" } else { "the steepest entry helix is" };
    // Rounded down, so that the number of the text is accepted.
    let down = |v: f64| (v * 1000.0).floor() / 1000.0;
    let fit = if angle { format!("{} degrees", down(most)) } else { format!("{:.3} mm", down(round * most.to_radians().tan())) };
    Some(format!("{head}: {who} {:.3} degrees. Set {field} to {fit} or less", down(most)))
}

/// How much a fitted pitch is raised (relative) so that the kernel's whole
/// half-turns, rounded up from the drop, come out at exactly the turns of
/// the fit and not one half-turn more: 1e-12 of the pitch, far under any
/// tolerance of the path.
const FIT: f64 = 1e-12;

/// The pitch (mm per turn) that the page shows for the helix of a level,
/// `later` for each level after the first: there a Helix level transition has
/// its own field, and with no transition each level is entered as the first
/// one is. 0 where that field is not set: such a level keeps the V2 law of
/// before #7794, the ramp angle of the links, also when the other field is set.
fn asked(p: &PocketParams, later: bool) -> f64 {
    if later && p.links.transition == Some(Entry3D::Helix) {
        transition_pitch(&p.links)
    } else {
        p.links.approach.entry_pitch(p.helix_radius)
    }
}

/// The descent angle (degrees) of the helix of the level at `z` (`later`:
/// not the first); each V2 helix starts `air` over the top (#7786). The pitch
/// asked (`asked`) is fitted in whole turns to the drop from there: at most
/// the pitch asked, at least one whole turn, and the helix starts at the top
/// plus the air exactly, under the clearance plane. `too_steep` has refused a
/// pitch over the limit. `validate` holds each pitch at 0 or more and each
/// angle under 90 degrees.
pub(super) fn helix_angle(p: &PocketParams, later: bool, z: f64, air: f64) -> f64 {
    let (pitch, r) = (asked(p, later), p.helix_radius);
    if !(pitch > 0.0 && r > 0.0) {
        return p.links.ramp_angle;
    }
    // The drop is the very expression of the kernel's helix start
    // (`Heights::start`), so the fit and the kernel agree to the bit.
    let drop = (p.top_z - z) + air;
    let fitted = drop / (drop / pitch).ceil().max(1.0) * (1.0 + FIT);
    (fitted / (std::f64::consts::TAU * r)).atan().to_degrees()
}

#[cfg(test)]
#[path = "pocket_v2_entry_tests.rs"]
mod tests;

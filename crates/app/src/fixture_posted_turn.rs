//! Whether the pose of an A table under a B head can be read for the steel that rides the part (#9934).
//! The letters of a path have B outside, and this table is outside of its head. So a pose or a turn that
//! uses the two is read by the joints of the solver ([`crate::pole_swing`]), about the exact X and Y. Where
//! the machine file does not permit that, the job is refused by name.
//!
//! Provenance: the product of rotations along a serial chain (J. J. Craig, "Introduction to Robotics",
//! ch. 2-3), through our own pose law and joint solver; no vendor source consulted.

use crate::cl::{Toolpath, axis_to_angles, tilt_chain::lattice_angle};
use crate::fixture_table_head::{along, pair, poses, table_and_head};
use crate::machine::{AxisLimits, Machine, tilt_chain};
use crate::pole_swing::Swings;
use crate::posting::index_swing::{RotaryLine, rotary_line};
use crate::swing_pieces::{angle_about_x, short_about_x};
use crate::verify::HeadTilt;

/// The steel that rides the part can be judged on each pose and each turn of `path`. `swings` has the
/// moves that turn on a way of their own, and `joints` says that the post writes the joints of the solver
/// ([`crate::pole_swing::JointsOf`]). A post that does not writes A alone.
///
/// # Errors
/// By name. A turn of one letter alone needs no such reading, and a line that no move uses is not read.
pub(crate) fn readable(m: &Machine, path: &Toolpath, swings: Option<&Swings>, joints: bool) -> Result<(), String> {
    let Some((HeadTilt::B, table)) = table_and_head(m) else { return Ok(()) };
    let read = if tilt_chain::JointTrack::new(m).has_pair() {
        swings.map_or(Ok(()), |s| lines_in_use(m, table, path, s, joints))
    } else if letters_part(path, joints) {
        let unstated = pair(m).and_then(|(a, b)| [a, b].into_iter().find(|r| r.axis.is_none()));
        Err(unstated.map_or_else(|| "its A and B rotaries do not turn about X and Y".to_owned(), |r| format!("its {} rotary states no axis", r.name)))
    } else {
        Ok(())
    };
    read.map_err(|why| format!("a fixture that rides the part is not judged: {why} ({} turns the table on {} and tilts the head)", m.model, table.name))
}

/// The solver takes a line that stands a little off X or Y, and `swings` turn about the exact one. So the
/// line of each rotary that one of them uses has to be exact.
fn lines_in_use(m: &Machine, table: &AxisLimits, path: &Toolpath, swings: &Swings, joints: bool) -> Result<(), String> {
    if !joints {
        // A alone, on the tool angle about X: a line along -X only changes the sign of the word.
        let along_x = matches!(rotary_line(table), RotaryLine::Horizontal(u) if u[0].abs() >= 1.0 - 1e-9);
        return if along_x { Ok(()) } else { Err("the line of its table rotary is not along X".to_owned()) };
    }
    // A pose that the solver refuses hides the angles after it: each line then counts as used.
    let (mut turned, mut tilted) = (true, true);
    if let Ok(poses) = poses(m, HeadTilt::B, path) {
        let turns = || (0..swings.posted.path.moves.len()).filter_map(|at| swings.posted.source(at)).filter_map(|at| Some((poses.get(at.checked_sub(1)?)?, poses.get(at)?)));
        turned = turns().any(|(from, to)| from.table != 0.0 || to.table != 0.0);
        // Half a turn about each level line stands the tool on its head: a head held there is as good as one at zero.
        tilted = turns().any(|(from, to)| from.head != to.head || to.head % 180.0 != 0.0);
    }
    if turned && !along(table, 0) {
        return Err("the line of its table rotary is not along +X".to_owned());
    }
    if tilted && !pair(m).is_some_and(|(_, head)| along(head, 1)) {
        return Err("the line of its head rotary is not along +Y".to_owned());
    }
    Ok(())
}

/// With no pair the laws read the letters of `path`. True when the machine does not hold them:
///
/// - The post writes the letters as they come. With the two off zero, at an end of a move or from one end to
///   the other, A outside is a different pose (#10196 has the program itself).
/// - The post writes A alone, and A takes its own way about X, or a pose is off the YZ plane.
fn letters_part(path: &Toolpath, joints: bool) -> bool {
    // An angle at the step of the program. One that is no number stays none, and is off zero.
    let word = |v: f64| if v.is_finite() { lattice_angle(v) } else { v };
    let pose = |axis: Option<[f64; 3]>| {
        let [a, b, _] = axis.map_or([0.0; 3], axis_to_angles);
        ([word(a), word(b)], axis.is_none_or(|axis| angle_about_x(axis).is_some()))
    };
    // The first move starts on its own pose, and no axis is the upright (`verify::midpose`).
    let mut held = pose(path.moves.first().and_then(|mv| mv.axis));
    let parts = path.moves.iter().any(|mv| {
        let from = held;
        if mv.axis.is_some() {
            held = pose(mv.axis);
        }
        let off = |k: usize| from.0[k] != 0.0 || held.0[k] != 0.0;
        off(0) && off(1) && (joints || !(from.1 && held.1))
    });
    parts || (!joints && short_about_x(path).is_some())
}

#[cfg(test)]
#[path = "fixture_posted_turn_tests.rs"]
mod tests;

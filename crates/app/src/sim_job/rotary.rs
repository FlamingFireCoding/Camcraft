//! The A axis of a sim job (#2224): whether the machine of the setup turns the part about X through
//! the zero of the program, and whether the operations turn it while they cut. Only that axis is
//! stated; each other rotary is a reason for a refusal.
//! Provenance: our own rule. The posts state an indexed or turning A about the Y0 Z0 of the work
//! offset ("Y0 Z0 ON THE A CENTERLINE"), and `camcraft-gcode` reads it so.

use camcraft_sim::sim_bundle::BundleRotary;

use super::scope::JobOp;
use crate::cl::Toolpath;
use crate::machine::Machine;

/// The most (mm) that the work offset may be off the line of the A axis.
const ON_THE_LINE: f64 = 1e-6;
/// Two tool axes that differ by less than this in each component are the same.
const SAME_AXIS: f64 = 1e-9;

/// Whether a positive A of `machine` turns against the sense of ISO 841 (`-X`), with the work
/// offset at `from_pivot` from a point of the rotary's line.
///
/// # Errors
/// Why the job cannot state an A axis for this setup.
pub(super) fn a_axis(machine: Option<&Machine>, from_pivot: Option<[f64; 3]>) -> Result<bool, String> {
    let machine = machine.ok_or("no machine is mounted, so no A axis is known")?;
    let mut rotaries = machine.axes.iter().filter(|a| a.rotary);
    let a = match (rotaries.next(), rotaries.count()) {
        (None, _) => return Err("its machine has no A axis".to_owned()),
        (Some(a), 0) => a,
        (Some(_), more) => return Err(format!("its machine has {} rotary axes, and the job states one A axis only", more + 1)),
    };
    if !a.name.eq_ignore_ascii_case("A") {
        return Err(format!("its rotary axis is {}, and the job states an A axis only", a.name));
    }
    if a.turns_part != Some(true) || !a.direction.is_standard() {
        return Err("its A axis is not one that turns the part in the stated sense".to_owned());
    }
    let reversed = match a.axis {
        Some([x, y, z]) if y == 0.0 && z == 0.0 && x != 0.0 && x.is_finite() => x < 0.0,
        _ => return Err("its A axis does not turn about X".to_owned()),
    };
    if let Some([_, y, z]) = from_pivot
        && !(y.abs() <= ON_THE_LINE && z.abs() <= ON_THE_LINE)
    {
        return Err(format!("its work offset is Y{y:.3} Z{z:.3} off the centerline of the A axis"));
    }
    Ok(reversed)
}

/// `path` with each tool axis upright, for the rules that do not ask where the part stands. A move
/// that no turn about X gives is refused.
pub(super) fn upright(path: &Toolpath) -> Result<Toolpath, String> {
    let mut out = path.clone();
    for m in &mut out.moves {
        if m.axis.take().is_some_and(|a| a[0].abs() > SAME_AXIS) {
            return Err("a tilted or rotary move that A does not give: its tool leans along X".to_owned());
        }
    }
    Ok(out)
}

/// Whether the tool axis changes inside `path`: A then turns while the tool moves.
fn turns(path: &Toolpath) -> bool {
    let axis = |k: usize| path.moves.get(k).map(|m| m.axis.unwrap_or([0.0, 0.0, 1.0]));
    (1..path.moves.len()).any(|k| match (axis(k - 1), axis(k)) {
        (Some(a), Some(b)) => (0..3).any(|i| (a[i] - b[i]).abs() > SAME_AXIS),
        _ => false,
    })
}

/// The manifest entry of a job whose machine has the A axis `sense` ([`a_axis`]).
pub(super) fn entry(sense: &Result<bool, String>, ops: &[JobOp]) -> Option<BundleRotary> {
    let reversed = *sense.as_ref().ok()?;
    Some(BundleRotary { reversed, continuous: ops.iter().any(|op| turns(&op.path)) })
}

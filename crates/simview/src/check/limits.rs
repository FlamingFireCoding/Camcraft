//! The limit judgment of `camcraft-sim check` (#2586): each move against
//! the machine's stated strokes and feed ceilings, by the pure machine
//! check of #2585. A stroke of the machine file is in PROGRAM
//! coordinates (`assets/machines/AGENTS.md`, `travel`), so the moves are
//! judged as the program states them, with no work offset. A stroke that
//! the machine file does not state is named as not judged.
//! #5120: the moves of an indexed A section are stored in the part
//! frame; the machine X, Y and Z are read back by turning each one about
//! X by the index that its tool direction states. The A word itself is
//! not judged here: the rotary travel and rate stay with #2592, and the
//! pose gate of `judge` is not this check's path.
//! Provenance: general machine-tool practice; the judgment is
//! `camcraft_post::machine::MachineCheck`.

use camcraft_post::machine::{MachineCheck, SourceLocation};
use camcraft_sim::cl::Toolpath;
use camcraft_sim::geometry::Point3;

use super::inputs::MachineFile;
use super::program::Program;
use super::report::Report;

const CHECK: &str = "machine limits";

/// The move as the machine's slides make it: the part-frame `mv` turned
/// back about X by the index that its tool direction states. The reader
/// states the direction `(0, -sin turn, cos turn)` on every move of the
/// section (#5091), so the turn reads back as `atan2(-ay, az)` and the
/// X coordinate passes through unchanged. The arc-less law of the
/// reader holds: an arc or a cycle at an index other than 0 is refused
/// by line before a section is stored.
#[must_use]
fn unturned(mv: &camcraft_sim::cl::Move) -> camcraft_sim::cl::Move {
    let Some(a) = mv.axis else { return *mv };
    let turn = (-a[1]).atan2(a[2]).to_degrees();
    if turn == 0.0 {
        return *mv;
    }
    let (s, c) = (-turn).to_radians().sin_cos();
    let rx = |p: Point3| Point3::new(p.x, p.y * c - p.z * s, p.y * s + p.z * c);
    let mut out = *mv;
    out.from = rx(mv.from);
    out.to = rx(mv.to);
    // The slide move has no pose: the strokes and the feed ceilings are
    // the machine's X, Y and Z alone, and the pose gate is not this
    // check's path (#5014 rewrites it).
    out.arc = None;
    out.axis = None;
    out.rotary = None;
    out
}

/// Judge each move that the run knows against `m`.
pub fn check(program: &Program, m: Option<&MachineFile>, report: &mut Report) {
    let Some(m) = m else {
        return report.not_judged(CHECK, "no machine file is given (--machine)");
    };
    let unstated: Vec<&str> = ["X", "Y", "Z"]
        .iter()
        .enumerate()
        .filter(|(k, _)| m.machine.axis(*k).and_then(|a| a.travel).is_none())
        .map(|(_, l)| *l)
        .collect();
    if !unstated.is_empty() {
        report.not_judged(CHECK, &format!("{} states no stroke for {}: travel is not judged on it", m.name, unstated.join(", ")));
    }
    let (mut judged, mut found) = (0usize, 0usize);
    for s in &program.sections {
        for ((mv, line), skip) in s.moves.iter().zip(&s.lines).zip(&s.skip) {
            if *skip {
                continue;
            }
            // An indexed move is judged as the machine's slide move. The
            // reader states the tool direction on every move of the
            // section; a move without one there cannot be read back, so
            // it is named instead of judged as the wrong frame.
            let path = if s.index_a.is_some() && mv.axis.is_none() {
                report.not_judged(CHECK, &format!("line {line}: an indexed move states no tool direction: the machine position is not judged"));
                continue;
            } else {
                Toolpath::new(vec![unturned(mv)])
            };
            let mut c = MachineCheck::default();
            // The NC moves are program coordinates already: the origin is zero.
            c.check_path(&m.machine, Some(SourceLocation::NcLine(*line)), &path, [0.0; 3], [false; 3], true);
            for p in &c.problems {
                found += 1;
                report.fail(CHECK, &p.replacen(": move 0 ", ": the move ", 1));
            }
            judged += 1;
        }
    }
    if judged > 0 && found == 0 {
        let what = if unstated.is_empty() { "each move is inside the strokes and feed ceilings" } else { "each move is inside the stated strokes and feed ceilings" };
        report.pass(CHECK, &format!("{judged} moves: {what} of {}", m.name));
    }
}

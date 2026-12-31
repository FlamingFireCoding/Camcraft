//! The play seed of a posted program (#2587, slice b): the inputs of
//! `camcraft_sim::play::FieldPlay` built from the arguments of
//! `camcraft-sim check` - the NC file, the post or dialect, the machine
//! file, the stock box and the T map - with no world and no UI. Each played
//! move keeps its NC line, so a window can map a line to its playback
//! position and back.
//!
//! The seed plays what the check reads, in the stock's frame (the first
//! section's work offset). It refuses what it cannot place, by NC line:
//! a G28, G30 or G53 move with no known position, a section in another
//! work offset whose origin is not given, and a section on a turned part
//! about another line than the stock's Y0 Z0. The moves on a turned part
//! are in the part frame, each with its tool axis: the field cuts them as
//! they are.
//! A turn of A before the first move of X, Y or Z has no known tool
//! position (#2224). It is left out and not refused: it cuts nothing, the
//! next move states its own angle, and the check names its line.
//! With no part model the seed plays material, not a verdict.
//!
//! Provenance: our own mapping over the `check` read path and the
//! `camcraft_sim::play` seed types; the box facets are the outward
//! quad split of our own app's `accessory::mesh::cuboid`.

use std::path::Path;
use std::sync::{Arc, OnceLock};
use std::time::{Duration, Instant};

use camcraft_sim::cl::{Move, MoveKind};
use camcraft_sim::geometry::{Point3, Triangle};
use camcraft_sim::play::{PlayInputs, PlayOpPlan};
use camcraft_sim::stock_sim::auto_cell;

use crate::check::args::{Args, ToolSpec};
use crate::check::frames::{shift, shifted, span};
use crate::check::{read_inputs, Inputs};
use crate::generic;
use crate::playback::{Band, Place, Rig, Said};

/// A program ready to play: the inputs of `FieldPlay::from_seed` and the
/// NC line of each move it plays.
#[derive(Clone, Debug)]
pub struct PlaySeed {
    pub inputs: PlayInputs,
    /// The 1-based NC line of each played move, in playing order (the
    /// moves of all ops, one after the other, as `PlayIndex` counts them).
    pub lines: Vec<usize>,
    /// The whole length of the tool of each played move, mm, where it is stated (#9060).
    pub lengths: Vec<Option<f64>>,
    /// The A angle (degrees, as the program states it) that each played
    /// move is cut at, the middle one while A turns (#2224); 0 for a move
    /// that is not turned.
    pub index_a: Vec<f64>,
    /// What the program says of each played move besides its path (#9456):
    /// its tool, its work offset and where that offset is in the stock's frame.
    pub said: Vec<Arc<Said>>,
    /// Each played move at its program words, in the stock's frame: what
    /// the slides of the machine do.
    pub words: Vec<Move>,
    /// The shank and the holder of the tool of each played move (#9061); none where the
    /// whole length is not stated.
    pub bands: Vec<Arc<[Band]>>,
    /// The machine to pose at the playhead, or why there is none.
    pub machine: Result<Rig, String>,
}

impl PlaySeed {
    /// The playback position (moves cut, as `FieldPlay::seek` takes it)
    /// just before the first move of NC line `line`, or `None` when no
    /// played move is on that line.
    #[must_use]
    pub fn position_of(&self, line: usize) -> Option<usize> {
        self.lines.iter().position(|l| *l == line)
    }

    /// The NC line of the move that a playhead at position `k` cuts next,
    /// or `None` at the end.
    #[must_use]
    pub fn line_at(&self, k: usize) -> Option<usize> {
        self.lines.get(k).copied()
    }
}

/// The time since the first read of this clock: the seed's host clock.
fn monotonic() -> Duration {
    static ORIGIN: OnceLock<Instant> = OnceLock::new();
    ORIGIN.get_or_init(Instant::now).elapsed()
}

/// The closed, outward box `lo..hi` as 12 triangles.
fn cuboid(lo: Point3, hi: Point3) -> Vec<Triangle> {
    let c = |i: usize| {
        Point3::new(
            if i & 1 == 0 { lo.x } else { hi.x },
            if i & 2 == 0 { lo.y } else { hi.y },
            if i & 4 == 0 { lo.z } else { hi.z },
        )
    };
    let quads = [[0, 2, 3, 1], [4, 5, 7, 6], [0, 1, 5, 4], [2, 6, 7, 3], [0, 4, 6, 2], [1, 3, 7, 5]];
    quads
        .iter()
        .flat_map(|q| [Triangle::new(c(q[0]), c(q[1]), c(q[2])), Triangle::new(c(q[0]), c(q[2]), c(q[3]))])
        .collect()
}

/// The shank and the holder of `tool` over its tip, from the flute up.
fn stack(tool: &ToolSpec) -> Vec<Band> {
    let (Some(mut from), Some(holder)) = (tool.flute, tool.holder) else { return Vec::new() };
    let mut out = Vec::new();
    for (diameter, length) in tool.shank.into_iter().chain([holder]) {
        out.push(Band { radius: 0.5 * diameter, from, to: from + length });
        from += length;
    }
    out
}

/// The play seed of the program of `a`.
///
/// # Errors
/// The bad input of [`read_inputs`], and each move the seed cannot place,
/// named by its NC lines.
pub fn seed(a: &Args) -> Result<PlaySeed, String> {
    seed_of(a, read_inputs(a)?)
}

/// The play seed of `inputs`, which the caller read for `a` ([`read_inputs`]).
///
/// # Errors
/// Each move the seed cannot place, named by its NC lines.
pub fn seed_of(a: &Args, inputs: Inputs) -> Result<PlaySeed, String> {
    seed_from(a, inputs, generic::folder().as_deref().map_err(Clone::clone))
}

/// [`seed_of`] with the generic machine (#9248) read from the folder `machines`.
///
/// # Errors
/// As [`seed_of`].
pub fn seed_from(a: &Args, inputs: Inputs, machines: Result<&Path, String>) -> Result<PlaySeed, String> {
    let Inputs { mut program, job, machine, a_axis, .. } = inputs;
    let name = &a.program;
    // A sim job (#2588) gives the stock and the tools; a seed never plays the empty box.
    let (tools, stock_box) = match &job {
        None => (&a.tools, a.stock),
        Some(j) => (&j.tools, j.play_box().map_err(|why| format!("{name}: {why}"))?),
    };
    let origin = program.sections.first().and_then(|s| s.origin);
    let machine = generic::rig(machine.as_ref(), origin, a_axis.is_some(), stock_box, machines);
    // A posted program goes home with G28 or G53. Where the picture has put the
    // stock on a table (#9248), home is known in the picture, and the program is
    // read again for that place: here only, the checks have read their own.
    if a.wcs.is_empty()
        && !program.skipped_lines().is_empty()
        && let (Ok(rig), Some(offset)) = (&machine, program.sections.first().map(|s| s.offset))
        && *rig.place() != Place::Stated
        && let Ok(again) = read_inputs(&Args { wcs: [(offset, rig.origin())].into(), ..a.clone() })
    {
        program = again.program;
    }
    let skipped = program.skipped_lines();
    if !skipped.is_empty() {
        let list: Vec<String> = skipped.iter().map(ToString::to_string).collect();
        return Err(format!(
            "{name}: lines {}: a G28, G30 or G53 move, or the move after it or after a change of work offset, in a work offset with no --wcs has no known position, and the play seed does not guess one",
            list.join(", ")
        ));
    }
    let base = program.sections.first().map(|s| (s.offset, s.origin));
    let (mut ops, mut lines, mut lengths, mut bands) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    let (mut index_a, mut said, mut words) = (Vec::new(), Vec::new(), Vec::new());
    for s in &program.sections {
        let Some((first, last)) = span(&s.lines, &s.skip) else { continue };
        let Some(d) = base.and_then(|b| shift(b, (s.offset, s.origin))) else {
            return Err(format!(
                "{name}: lines {first}-{last} (G{}): the machine positions of this work offset and the stock's are not both given (--wcs)",
                53 + s.offset
            ));
        };
        // The law of the stock check (#5120): the part turns about the section's own offset's
        // Y0 Z0, and that is the stock's line only when the two offsets differ along X alone.
        if let Some(a) = s.first_on_part()
            && (d[1] != 0.0 || d[2] != 0.0)
        {
            return Err(format!(
                "{name}: lines {first}-{last} (G{}): cut at A{a} about this work offset's Y0 Z0, and the stock's offset has another Y or Z origin",
                53 + s.offset
            ));
        }
        // A post can send the spindle home before the first tool: there is no
        // tool to draw and nothing is cut, so the play starts after it.
        if s.tool.is_none() && s.moves.iter().all(|mv| mv.kind == MoveKind::Rapid) {
            continue;
        }
        let Some(n) = s.tool else {
            return Err(format!("{name}: lines {first}-{last}: no tool is loaded (no T word before them)"));
        };
        // `read_inputs` refused each T that `--tools` or the job does not state.
        let Some(tool) = tools.get(&n) else { return Err(format!("{name}: line {first}: the size of T{n} is not stated")) };
        ops.push(PlayOpPlan {
            name: format!("T{n} (line {first})"),
            moves: s.moves.iter().map(|mv| shifted(mv, d)).collect(),
            radius: 0.5 * tool.diameter,
            ball: tool.ball,
            cone: tool.cone(),
            corner: tool.corner,
            drill: tool.point.is_some(),
            rotary: None,
            lathe: None,
            undercut: None,
        });
        lines.extend_from_slice(&s.lines);
        lengths.extend(s.moves.iter().map(|_| s.length));
        index_a.extend((0..s.moves.len()).map(|k| s.on_part(k).unwrap_or(0.0)));
        words.extend(s.moves.iter().enumerate().map(|(k, mv)| shifted(&s.at_words(k, mv), d)));
        let section = Arc::new(Said { tool: n, offset: format!("G{}", 53 + s.offset), shift: d });
        said.extend(std::iter::repeat_n(section, s.lines.len()));
        let stack: Arc<[Band]> = stack(tool).into();
        bands.extend(s.moves.iter().map(|_| Arc::clone(&stack)));
    }
    if ops.is_empty() {
        return Err(format!("{name}: the program has no move to play"));
    }
    let [x0, y0, z0, x1, y1, z1] = stock_box;
    let r_min = ops.iter().map(|o| o.radius).fold(f64::INFINITY, f64::min);
    let cell = a.cell.unwrap_or_else(|| auto_cell(r_min, x1 - x0, y1 - y0));
    let inputs = PlayInputs {
        stock_facets: cuboid(Point3::new(x0, y0, z0), Point3::new(x1, y1, z1)),
        ops,
        cell,
        part: None,
        tol: Err("no part model: the play seed plays material, not a verdict".to_owned()),
        rest: Vec::new(),
        clock: monotonic,
    };
    Ok(PlaySeed { inputs, lines, lengths, index_a, said, words, bands, machine })
}

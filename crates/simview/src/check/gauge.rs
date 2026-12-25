//! The gauge line of `camcraft-sim check` (#9060): the whole length of each
//! tool, and the moves that state where the gauge line goes, not the tip.
//!
//! A program with the tool length compensation on (`G43`) states tip
//! positions. The Z slide carries the gauge line, one tool length over the
//! tip. `G28`, `G30` and `G53` are the exception: they state the gauge line
//! (the compensation does not act on them). The reader has one point and
//! marks the ends whose Z is such a place, so [`settle`] puts the tip of such a move one length under what it states.
//! After it, each check has one rule: the gauge line is the tip plus the
//! length of the tool.
//!
//! The run reads a program as if the compensation is on at each move.
//!
//! Provenance: RS-274/NGC (NISTIR 6556) for `G28`, `G30`, `G53`, `G90` and
//! `G91`; the length is the flute + shank + holder stack of #5903.

use std::collections::BTreeMap;

use super::args::ToolSpec;
use super::program::Program;

/// What a finding says of a tool whose length is not known.
const NO_LENGTH: &str = "the T map states no whole length (flute=, holder=): the height of the spindle over the tip is not known";

/// Why the height of the spindle over the tip of `tool` is not known.
#[must_use]
pub fn unknown(tool: Option<u32>) -> String {
    match tool {
        Some(_) => format!("{}: {NO_LENGTH}", name(tool)),
        None => "no tool is called before these lines (no T word): the height of the spindle over the tip is not known".to_owned(),
    }
}

/// The name of the tool of a section.
#[must_use]
pub fn name(tool: Option<u32>) -> String {
    tool.map_or_else(|| "(no T word)".to_owned(), |n| format!("T{n}"))
}

/// The whole length (flute + shank + holder, mm) of a tool from the T map,
/// the stack that the fixture law reads; `None` for a tool that the map
/// does not state with a flute and a holder.
#[must_use]
pub fn length(tool: Option<u32>, tools: &BTreeMap<u32, ToolSpec>) -> Option<f64> {
    let t = tools.get(&tool?)?;
    Some(t.flute? + t.shank.map_or(0.0, |s| s.1) + t.holder?.1)
}

/// Give each section of `program` the length of its tool, and put the tip
/// one length under each Z that states the gauge line. The G-code reader
/// marks these ends (`Section::gauge`). A section with no known length, no
/// known origin keeps its moves as they are, and so does a move on a turned
/// part: `Section::at_words` lowers it, where Z is the Z of the slide.
pub fn settle(program: &mut Program, tools: &BTreeMap<u32, ToolSpec>) {
    for s in &mut program.sections {
        s.length = length(s.tool, tools);
        let Some(down) = s.length.filter(|_| s.origin.is_some()) else { continue };
        let turned: Vec<bool> = (0..s.moves.len()).map(|k| s.on_part(k).is_some()).collect();
        for ((mv, [from, to]), _) in s.moves.iter_mut().zip(&s.gauge).zip(turned).filter(|(_, turned)| !turned) {
            if *from {
                mv.from.z -= down;
            }
            if *to {
                mv.to.z -= down;
            }
        }
    }
}

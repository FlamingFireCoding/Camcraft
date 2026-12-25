//! The gauge line of `camcraft-sim check` (#9060): the whole length of each
//! tool, and the moves that state where the gauge line goes, not the tip.
//!
//! A program with the tool length compensation on (`G43`) states tip
//! positions. The Z slide carries the gauge line, one tool length over the
//! tip. `G28`, `G30` and `G53` are the exception: they state the gauge line
//! (the compensation does not act on them). The parser has one point, so
//! [`settle`] puts the tip of such a move one length under what it states.
//! After it, each check has one rule: the gauge line is the tip plus the
//! length of the tool.
//!
//! The run reads a program as if the compensation is on at each move.
//!
//! Provenance: RS-274/NGC (NISTIR 6556) for `G28`, `G30`, `G53`, `G90` and
//! `G91`; the length is the flute + shank + holder stack of #5903.

use std::collections::BTreeMap;

use super::args::ToolSpec;
use super::program::{code, g_words, has_axis, Program};

/// What a finding says of a tool whose length is not known.
pub const NO_LENGTH: &str = "the T map states no whole length (flute=, holder=): the height of the spindle over the tip is not known";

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

/// Whether the code of one NC line sends the gauge line to a stated Z: a
/// `G53` with a Z word, or a `G28` or `G30` with a Z word or no axis word.
fn states_gauge_z(text: &str, words: &[f64]) -> bool {
    let z = has_axis(text, 'Z');
    let bare = !z && !has_axis(text, 'X') && !has_axis(text, 'Y');
    (words.contains(&53.0) && z) || ((words.contains(&28.0) || words.contains(&30.0)) && (z || bare))
}

/// Give each section of `program` the length of its tool, and put the tip
/// of each Z reference move one length under the gauge line that the move
/// states, with the moves that stay at that height. A section with no known
/// length, no known origin or an A index keeps its moves as they are.
pub fn settle(program: &mut Program, text: &str, tools: &BTreeMap<u32, ToolSpec>) {
    // The code of each line, its G words, and whether G91 is on there.
    let mut incremental = false;
    let lines: Vec<(String, Vec<f64>, bool)> = text
        .lines()
        .map(|l| {
            let words = g_words(l);
            for g in &words {
                incremental = if *g == 91.0 { true } else if *g == 90.0 { false } else { incremental };
            }
            (code(l), words, incremental)
        })
        .collect();
    // Whether the last Z is a place of the gauge line.
    let mut gauge = false;
    for s in &mut program.sections {
        s.length = length(s.tool, tools);
        let down = s.length.filter(|_| s.origin.is_some() && s.index_a.is_none()).unwrap_or(0.0);
        for (k, mv) in s.moves.iter_mut().enumerate() {
            let line = s.lines.get(k).copied().unwrap_or_default();
            let Some((text, words, incremental)) = lines.get(line.wrapping_sub(1)) else { continue };
            // The first move of a G28 line goes to its intermediate point, a tip.
            let last = s.lines.get(k + 1) != Some(&line);
            let from = gauge;
            gauge = if last && states_gauge_z(text, words) {
                true
            } else if has_axis(text, 'Z') || mv.to.z != mv.from.z {
                // An increment from a place of the gauge line is one too.
                from && *incremental
            } else {
                from
            };
            if from {
                mv.from.z -= down;
            }
            if gauge {
                mv.to.z -= down;
            }
        }
    }
}

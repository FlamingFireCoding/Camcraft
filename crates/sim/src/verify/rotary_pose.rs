//! The turns the rotary law reads between two poses (#7667): the rotary
//! words that the posted block commands, each on its own straight line.
//! One rule: the verify reads the letters that the post writes. The
//! pose letters jump where the axis passes ±Y (A = ±90: B is free there
//! and `atan2` reads 0 on one side and 180 on the other), so what that
//! jump does depends on the machine:
//!
//! - one A rotary about X: the posts that turn A inside a cut write one
//!   angle about X and count on the short way. Nothing leans along X;
//! - an A-and-B pair with A outer: the posts write the joints of
//!   [`Chain::solve`]. B stays where the cut does not need it;
//! - every other machine - a pair with B outer, whose control does turn
//!   B 180 degrees in that block, a chain that is not known, no machine:
//!   the letters, as they are.
//!
//! A move that the post refuses (a pose out of reach, a joint out of
//! its travel, no continuous branch) is read by its letters too: where
//! the words are not known, no finding is taken away.
//! Provenance: our own `cl::pose` and `cl::tilt_chain` laws, read the
//! way our own posts write them; no vendor material consulted.

use crate::cl::tilt_chain::{chain_axis, lattice_angle, Chain};
use crate::cl::{angles_to_axis, axis_to_angles, x_tool_angle, Move, MoveKind};

/// Which rotary words the machine's posts write for a pose.
#[derive(Clone, Debug, Default, PartialEq)]
pub enum RotaryTurns {
    /// The pose letters: B is the outer rotary, or the chain is not known.
    #[default]
    Letters,
    /// The machine's only rotary is an A about X: one unwrapped angle.
    LoneA,
    /// An A-and-B pair whose outer rotary is A: the solved joints.
    AOuter(Box<Chain>),
}

/// One end of a move: the letters, and the words where they are known
/// (`[A, B]` of the pair, `[A, 0]` of a lone A).
#[derive(Clone, Copy, Debug, PartialEq)]
struct End {
    letters: [f64; 3],
    words: Option<[f64; 2]>,
}

/// The turn of one move, from the pose held coming in to its own.
#[derive(Clone, Copy, Debug)]
pub(super) struct Swing {
    from: End,
    to: End,
}

impl Swing {
    fn words(&self) -> Option<([f64; 2], [f64; 2])> {
        self.from.words.zip(self.to.words)
    }

    /// The tool axis `s` of the way along, each word on its own straight
    /// line, as the controller runs them. Upright when the letters say
    /// nothing a vector can hold.
    pub(super) fn axis(&self, s: f64) -> [f64; 3] {
        let on = |a: f64, b: f64| a + (b - a) * s;
        if let Some((a, b)) = self.words() {
            return chain_axis([on(a[0], b[0]), on(a[1], b[1])]);
        }
        let (a, b) = (self.from.letters, self.to.letters);
        angles_to_axis([on(a[0], b[0]), on(a[1], b[1]), on(a[2], b[2])]).unwrap_or([0.0, 0.0, 1.0])
    }

    /// Whether any word turns inside the move.
    pub(super) fn turns(&self) -> bool {
        self.words().map_or(self.from.letters != self.to.letters, |(a, b)| a != b)
    }

    /// The widest turn of one word, degrees (the sample count's).
    pub(super) fn widest(&self) -> f64 {
        let (a, b) = self.words().unwrap_or_else(|| {
            let two = |l: [f64; 3]| [l[0], l[1]];
            (two(self.from.letters), two(self.to.letters))
        });
        (b[0] - a[0]).abs().max((b[1] - a[1]).abs())
    }
}

/// The pose held over a path, stepped move by move as a post steps it.
pub(super) struct Track<'a> {
    turns: &'a RotaryTurns,
    at: End,
    /// The pair's held joints, as `machine::tilt_chain::JointTrack`.
    held: Option<[f64; 2]>,
}

impl<'a> Track<'a> {
    /// Standing on the first move's own pose, upright when it has none.
    pub(super) fn new(turns: &'a RotaryTurns, first: Option<&Move>) -> Self {
        let letters = first.and_then(|m| m.axis).map_or([0.0; 3], axis_to_angles);
        let mut t = Self { turns, at: End { letters, words: None }, held: None };
        t.at = t.end(letters, false);
        t
    }

    /// The move's swing; a move that states no axis keeps the pose.
    pub(super) fn step(&mut self, m: &Move) -> Swing {
        let from = self.at;
        if let Some(a) = m.axis {
            self.at = self.end(axis_to_angles(a), m.kind != MoveKind::Rapid);
        }
        Swing { from, to: self.at }
    }

    /// The words held now (the tests' view).
    #[cfg(test)]
    pub(super) fn words(&self) -> Option<[f64; 2]> {
        self.at.words
    }

    fn end(&mut self, letters: [f64; 3], cut: bool) -> End {
        let words = match self.turns {
            RotaryTurns::Letters => None,
            RotaryTurns::LoneA => self.about_x(letters),
            RotaryTurns::AOuter(chain) => {
                let step = chain.solve(letters, self.held, cut).ok();
                if let Some(s) = &step {
                    self.held = s.held;
                }
                step.filter(|s| s.broken.is_none() && chain.travel_refusal(s.joints).is_none()).map(|s| [s.joints[0], s.joints[1]])
            }
        };
        End { letters, words }
    }

    /// The angle about X, counted on from the held one the short way
    /// (-180 included, 180 not: the posts' own `Math.round`), read off
    /// the letters at the stream's 0.001 degree.
    fn about_x(&self, letters: [f64; 3]) -> Option<[f64; 2]> {
        let t = x_tool_angle(letters.map(lattice_angle))?;
        let Some([held, _]) = self.at.words else { return Some([t, 0.0]) };
        let d = t - held;
        Some([held + d - 360.0 * (d / 360.0 + 0.5).floor(), 0.0])
    }
}

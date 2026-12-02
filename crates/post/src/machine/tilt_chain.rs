//! The joint angles of a two-rotary tilt chain (#4417): which angles an
//! A rotary about X and a B rotary about Y must hold so that the tool
//! stands on the axis the stream's letters state, for the nest order
//! that the machine file gives, chosen from the angles the rotaries
//! already hold.
//!
//! One rule, one implementation: the solve lives in
//! [`crate::cl::tilt_chain`], next to the pose law it solves for - the
//! prelude's `chainAngles` (through the host call in `post::tilt_chain`),
//! the machine check ([`JointTrack`]) and the sim's replay timeline
//! (#4500) all call the same [`Chain::solve`] with the same held state,
//! so the check judges and the replay turns the solution the post
//! writes. This module keeps the post's own faces on the chain: the
//! chain of a [`Machine`], a lone pose's angles, and the held walk the
//! check steps over each move in order.
//!
//! Provenance: the product of rotations along a serial chain (J. J.
//! Craig, "Introduction to Robotics", ch. 2-3) and our own pose law
//! (`cl::pose`: axis = Ry(B)·Rx(A)·Z, B the outer factor). A head chain
//! puts its outer (parent) rotary on the left of the product; a table
//! chain turns the work, so the tool seen from the work takes the
//! inverse and the rotary nearest the work is on the left.

use super::Machine;
use crate::cl::{Move, MoveKind, Toolpath};

pub use crate::cl::tilt_chain::{Chain, Rotary, Step, TiltNest, tilt_nest, CUT_TURN_MAX};

/// The tilt pair of `m`, read from the rotaries that a post script
/// sees for it (`post::machine::mirror`, then `script_props`).
#[must_use]
pub fn of_machine(m: &Machine) -> Chain {
    let props = crate::post::machine::script_props(&crate::post::machine::mirror(m));
    props.get("rotaries").map(Chain::from_rotaries).unwrap_or_default()
}

/// The joint angles [A, B, C] that the machine's rotaries hold for the
/// pose-law `letters` of a lone pose (no held angles): the first
/// solution inside the travel. A machine without the pair, and a pose
/// that turns at most one of the two, keep the letters.
///
/// # Errors
/// The refusal text, shared word for word with the post prelude.
pub fn joint_angles(m: &Machine, letters: [f64; 3]) -> Result<[f64; 3], String> {
    of_machine(m).solve(letters, None, false).map(|s| s.joints)
}

/// The held state of one toolpath, as the post keeps it for a section:
/// the joints of the last leaning move. The machine check steps it over
/// each move in order.
#[derive(Clone, Debug)]
pub struct JointTrack {
    chain: Chain,
    held: Option<[f64; 2]>,
}

impl JointTrack {
    #[must_use]
    pub fn new(m: &Machine) -> Self {
        Self { chain: of_machine(m), held: None }
    }

    #[must_use]
    pub fn has_pair(&self) -> bool {
        self.chain.has_pair()
    }

    /// The joint solution of a leaning move, the one the post writes.
    /// None for a move that states no lean: no axis, an upright axis, or
    /// a C-axis live-tool move. A rapid is not a cut.
    pub fn step(&mut self, mv: &Move) -> Option<Result<Step, String>> {
        if mv.rotary.is_some() {
            return None;
        }
        let axis = mv.axis.filter(|a| !crate::cl::is_vertical(a))?;
        Some(self.step_letters(crate::cl::axis_to_angles(axis), mv.kind != MoveKind::Rapid))
    }

    /// The joint solution of a pose the record commands (#5013): the
    /// letters the post's letter walk RESOLVED - the words the record
    /// carries, never a canonical re-derivation of the move's axis. One
    /// state with the prelude's `chainAngles`: the same [`Chain::solve`]
    /// on the same letters, so the check judges the joint solution the
    /// post writes after a branch change too.
    pub fn step_letters(&mut self, letters: [f64; 3], cut: bool) -> Result<Step, String> {
        let step = self.chain.solve(letters, self.held, cut);
        if let Ok(s) = &step {
            self.held = s.held;
        }
        step
    }
}

/// The joint solution that [`JointTrack`] judges for each move of `path`
/// (None where a move states no lean).
#[must_use]
pub fn path_joints(m: &Machine, path: &Toolpath) -> Vec<Option<Result<Step, String>>> {
    let mut track = JointTrack::new(m);
    path.moves.iter().map(|mv| track.step(mv)).collect()
}

//! Whether a tangent arc or line lead (#8079) is one the post would hold
//! the program for - it meets the setup's workholding, leaves the machine's
//! travel - or comes too near to steel: the lead's own moves, exactly as
//! the program would post them, handed to the caller's laws.
//!
//! The kernel holds no steel law of its own. It writes the lead on a
//! trial program that starts where the tool stands, in the pose it holds,
//! with the move that follows it (the pass's first chord after a lead-in,
//! the retract or the exit after a lead-out), and asks the caller's
//! [`LeadSteel`], beside the moves lead-off makes in their place. A lead
//! with a reason against it is not written: the pass keeps
//! lead-off's plunge or lift, so its moves there are lead-off's. Rounds 3
//! to 6 of #8652 read windows past the part's ends in its place; each
//! left out a place where steel can stand (over the part's length, beside
//! the pass).
//!
//! Provenance: our own code (#8079); no vendor material consulted.

use crate::cl::Toolpath;

/// The post's own laws over one lead, as the caller runs them.
pub trait LeadSteel: Sync + std::fmt::Debug {
    /// Why the lead `path` is not written, or `None` where every move of it
    /// is proved good. `off` is what lead-off writes there: the plunge and
    /// the same first chord, or the same rise. Both stand in the facets'
    /// frame, their tips the real tool's. What cannot be judged, or what
    /// the machine cannot hold, is a reason, never `None`.
    fn strikes(&self, path: &Toolpath, off: &Toolpath) -> Option<String>;
}

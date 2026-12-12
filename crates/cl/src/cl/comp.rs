//! Cutter radius compensation in the control (M13.11): the span of a
//! path a control offsets itself, and the geometry it is programmed
//! with. Provenance: RS-274 / ISO 6983 G41 (left) / G42 (right) / G40
//! (cancel) and the published startup / cancel block behaviour of
//! Fanuc-style controls - the offset vector is established over the
//! straight block that carries G41/G42 and withdrawn over the one that
//! carries G40, so both must be linear and at least the offset long.
//! Our own model; no vendor material consulted.

use super::moves::Move;

/// Which side of the programmed path the cutter stands on, looking
/// along the travel: `Left` is G41, `Right` is G42.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CompSide {
    Left,
    Right,
}

/// One compensated stretch of a path. `moves[first..=last]` are the
/// CUTTER-CENTRE moves - what the machine actually does, what the
/// stock simulation, the verifier and every golden read - and
/// `programmed` is the text the post writes IN THEIR PLACE: the
/// engage block (the lead-in, carrying G41/G42), the part contour the
/// control offsets by `radius`, and the cancel block (the lead-out,
/// carrying G40). The two agree by construction: a Fanuc-style control
/// ramps the offset over the engage block and withdraws it over the
/// cancel block, so the tool centre runs `moves[first]` and
/// `moves[last]` exactly, and the offset contour between them is the
/// centre walk the generator proved. The post never emits a
/// compensated span through a script that cannot voice it - the engine
/// refuses by name.
#[derive(Clone, PartialEq)]
pub struct CompSpan {
    pub side: CompSide,
    /// The nominal cutter radius, mm: what the control's register must
    /// hold in control mode; in wear mode the radius the centre path
    /// was walked at (the register then holds only the wear delta).
    pub radius: f64,
    /// Wear compensation (#38): `programmed` is the cutter-centre walk
    /// itself, so the register must hold the wear delta, NOT the
    /// radius - a full radius there cuts the part a radius undersize.
    pub wear: bool,
    /// Index of the engage move (the lead-in) in the path.
    pub first: usize,
    /// Index of the cancel move (the lead-out) in the path, inclusive.
    pub last: usize,
    /// The programmed geometry replacing `first..=last`, chained
    /// (`programmed[0].from == moves[first].from`, the last `to` is
    /// `moves[last].to`); its first move carries the engage, its last
    /// the cancel.
    pub programmed: Vec<Move>,
    /// Which cutter-centre moves each programmed move stands for
    /// (#5054): `anchors[k]` is the index of the LAST centre move that
    /// `programmed[k]` stands for, so it stands for the moves after
    /// `anchors[k - 1]` (after `first - 1` for the engage) up to
    /// `anchors[k]`. A post places a record that sits on the centre
    /// moves (a plasma THC lock) between the programmed moves by it.
    /// Empty is the old law: the engage stands for `first` and every
    /// other programmed move for `last`.
    pub anchors: Vec<usize>,
}

/// The derived form, with `anchors` only when set (#5054): a span with
/// none prints as it did before the field, so the fingerprints of
/// recorded cuts keep their values.
impl std::fmt::Debug for CompSpan {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let mut d = f.debug_struct("CompSpan");
        d.field("side", &self.side)
            .field("radius", &self.radius)
            .field("wear", &self.wear)
            .field("first", &self.first)
            .field("last", &self.last)
            .field("programmed", &self.programmed);
        if !self.anchors.is_empty() {
            d.field("anchors", &self.anchors);
        }
        d.finish()
    }
}

impl CompSpan {
    /// Does the span sit inside a path of `len` moves, with a chained,
    /// non-empty programmed replacement? The door the dump and the
    /// loader check before trusting a span.
    #[must_use]
    pub fn is_sane(&self, moves: &[Move]) -> bool {
        let (Some(c0), Some(c1)) = (moves.get(self.first), moves.get(self.last)) else {
            return false;
        };
        let (Some(p0), Some(p1)) = (self.programmed.first(), self.programmed.last()) else {
            return false;
        };
        self.first <= self.last
            && self.radius.is_finite()
            && self.radius > 0.0
            && self.programmed.len() >= 2
            && p0.from == c0.from
            && p1.to == c1.to
            && p0.arc.is_none()
            && p1.arc.is_none()
            && self.programmed.windows(2).all(|w| w[0].to == w[1].from)
            && self.programmed.iter().all(|m| m.is_finite())
            && self.anchors_sane()
    }

    /// Are the anchors absent, or one for each programmed move, in
    /// order, inside `first..=last`, with the cancel standing for
    /// `last`?
    #[must_use]
    pub fn anchors_sane(&self) -> bool {
        self.anchors.is_empty()
            || (self.anchors.len() == self.programmed.len()
                && self.anchors.first().is_some_and(|a| *a >= self.first)
                && self.anchors.last() == Some(&self.last)
                && self.anchors.windows(2).all(|w| w[0] <= w[1]))
    }

    /// The centre move each programmed move is placed at (the anchor
    /// of the post's records): the stated anchors, or the old law.
    #[must_use]
    pub fn anchor(&self, k: usize) -> usize {
        match self.anchors.get(k) {
            Some(a) => *a,
            None if k == 0 => self.first,
            None => self.last,
        }
    }
}

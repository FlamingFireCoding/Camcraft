//! Where steel stands beside the soft jaws of a vise (`seat_check_soft`): how far a
//! pair or a block reaches into a jaw, and the words on it.
//! Provenance: our own geometry over the vise frame.

use super::super::jaw;
use super::super::shims::{self, Kind, Shim};
use super::super::Steel;
use super::{Soft, open_depth};
use crate::geometry::{Point3, quat_rotate_point};
use crate::held_stock::{Plan, Range, TOL};
use crate::vise::ViseParams;
use crate::vise_grip::{self, around};

/// Do two ranges share more than a touch?
fn meet(a: Range, b: Range) -> bool {
    a.1.min(b.1) - a.0.max(b.0) > TOL
}

/// A span of the plan `plan` read in the frame of the jaw `own`, which is
/// parallel to it: the two along axes differ by a sign and a shift, so the
/// same steel is read in both frames (#9669 review, BLOCKER 2).
fn into_jaw(span: Range, own: &Plan, plan: &Plan) -> Range {
    let (o0, p0) = (own.local(0.0, 0.0).0, plan.local(0.0, 0.0).0);
    let sign = (own.local(1.0, 0.0).0 - o0) * (plan.local(1.0, 0.0).0 - p0)
        + (own.local(0.0, 1.0).0 - o0) * (plan.local(0.0, 1.0).0 - p0);
    let (lo, hi) = (sign * span.0 + o0 - sign * p0, sign * span.1 + o0 - sign * p0);
    (lo.min(hi), lo.max(hi))
}

impl Soft<'_> {
    /// Its steel (along, across, Z) with no nest in it, from the corners of the
    /// box: a plain jaw that faces the other way is the same steel.
    pub(super) fn steel_box(&self, plan: &Plan) -> [Range; 3] {
        let (at, half) = (&self.steel.at, 0.5 * self.width);
        let mut out = [(f64::INFINITY, f64::NEG_INFINITY); 3];
        for k in 0..8 {
            let pick = |bit: i32, a: f64, b: f64| if k & bit == 0 { a } else { b };
            let corner = Point3::new(pick(1, -half, half), pick(2, 0.0, self.thickness), pick(4, 0.0, self.height));
            let d = quat_rotate_point(at.rot, corner);
            let (along, across) = plan.local(at.pos.x + d.x, at.pos.y + d.y);
            for (r, v) in out.iter_mut().zip([along, across, at.pos.z + d.z]) {
                *r = (r.0.min(v), r.1.max(v));
            }
        }
        out
    }

    /// How far into this jaw it is open for a pair or a block that stands in
    /// it, read from the spans `along` and `z` of [`out_of_place`] and not from
    /// the origin of the steel (#9669 review, BLOCKER 2): to the wall of a
    /// nest that has no floor at its height (cut through), as it is cut, with
    /// its clearance. 0 where steel can meet it: the jaw then counts as a full
    /// block.
    fn open(&self, along: Range, z: Range, plan: &Plan) -> f64 {
        let foot = self.steel.at.pos.z;
        let Some(n) = self.nest else { return 0.0 };
        let Some(own) = Plan::of(&self.steel.at).filter(|q| q.parallel_to(plan)) else { return 0.0 };
        let floor = (foot, foot + self.height - n.depth);
        // The nest opens at y = 0 of the jaw, which must be the side of the part.
        let (a, b) = (own.world(0.0, 0.0), own.world(0.0, 1.0));
        let faces_part = (plan.local(b.0, b.1).1 > plan.local(a.0, a.1).1) == self.fixed_side;
        if !faces_part || meet(z, floor) {
            return 0.0;
        }
        let (bar, jaw) = (into_jaw(along, &own, plan), around(0.0, self.width));
        n.cut().map_or(0.0, |cut| open_depth(&cut, (bar.0.max(jaw.0) + TOL, bar.1.min(jaw.1) - TOL)))
    }
}

/// Why a pair of parallels or a block cannot stand where it is drawn (#9470,
/// #9499), and what to do: it runs across the jaws, or it reaches past the
/// clamping face of a soft jaw that it meets in height and along the jaws, or
/// past the vise's own jaw, which it must meet in height (#9669 review). A cut
/// that clears the drawn bar can go into the real one.
///
/// A soft jaw stands against the vise's jaw, so its face is where its thickness
/// ends, also when it is drawn deeper. A bar on the vise floor meets the steel
/// under a nest; only one that is cut through has room for it ([`Soft::open`]).
pub(in crate::seat_check) fn out_of_place(t: &Shim, v: &Steel, p: &ViseParams, plan: &Plan, soft: &[Soft]) -> Option<(String, String)> {
    let name = &t.steel.name;
    if t.across() {
        return Some((format!("the parallels '{name}' do not run along its jaws"), PAIR_ADVICE.into()));
    }
    let (deep, whose, gap) = deepest(t, v, p, plan, soft);
    let (stand, advice) = match &t.kind {
        Kind::Bars { rails, spacing, .. } if spacing + 2.0 * rails.thickness > gap + TOL => {
            ("stand", format!("{PAIR_ADVICE}: a narrower pair, at most {gap:.3} mm over both bars"))
        }
        Kind::Bars { .. } => ("stand", PAIR_ADVICE.to_owned()),
        Kind::Block { .. } => ("stands", BLOCK_ADVICE.to_owned()),
    };
    (deep > TOL).then(|| (format!("the {} '{name}' {stand} {deep:.3} mm in {whose}", t.word()), advice))
}

/// What to do with a pair, and with a block, that stands in a jaw.
pub(in crate::seat_check) const PAIR_ADVICE: &str = "stand the parallels between the jaws, along them";
pub(in crate::seat_check) const BLOCK_ADVICE: &str = "stand the block between the jaws";

/// How far a pair or a block reaches into the steel of a jaw, in which jaw, and the room
/// between the faces that it must stand between ([`out_of_place`]).
pub(in crate::seat_check) fn deepest(t: &Shim, v: &Steel, p: &ViseParams, plan: &Plan, soft: &[Soft]) -> (f64, String, f64) {
    let at = t.steel.at.pos;
    // The footprint of the pair or of the block in the vise plan: its (along,
    // across, Z) spans. A block reads its eight corners through its own
    // rotation, as [`Soft::steel_box`] reads a jaw; a pair reads its rails.
    let (along, across, z) = match &t.kind {
        Kind::Bars { rails, spacing, .. } => {
            let wide = spacing + 2.0 * rails.thickness;
            (around(rails.along, rails.length), around(plan.local(at.x, at.y).1, wide), (at.z, at.z + t.height))
        }
        Kind::Block { foot, .. } => {
            // #9669: the one footprint rule, shared with the selection; the Z
            // span is the block's real height range through its rotation
            // (review, BLOCKER 2). The across span here cuts the block to the
            // range of the vise; each soft jaw reads its own cut below.
            let spans = shims::block_spans(t.steel, *foot, t.height, plan);
            let across = shims::block_across_within(t.steel, *foot, t.height, plan, &[(-0.5 * p.width, 0.5 * p.width)]);
            (spans[0], across, spans[2])
        }
    };
    let own = vise_grip::jaws(p);
    // #9721 review of the rework, SHOULD-FIX: a block reads each jaw with that
    // one jaw's along range, and the reading keeps the largest true depth.
    // One joined span read the steel beside the vise as steel beside a
    // shorter soft jaw. A pair reads its one span against every face, as it
    // did before.
    let cut = |x: &[(f64, f64)]| match &t.kind {
        Kind::Block { foot, .. } => shims::block_across_within(t.steel, *foot, t.height, plan, x),
        _ => across,
    };
    let (mut deep, mut whose) = (f64::NEG_INFINITY, None::<&Soft>);
    // The faces that it must stand between, and the soft jaw that has them. The
    // steel of the vise itself (`seat_check_jaw`) counts only where it meets it
    // in height (#9669 review, SHOULD-FIX): a block that stands on top of a soft
    // jaw stands over the vise's jaw too, and names no depth in steel it does
    // not touch.
    let (mut lo, mut hi) = ((f64::NEG_INFINITY, None::<&Soft>), (f64::INFINITY, None::<&Soft>));
    for part in jaw::steel(p) {
        let floor = v.at.pos.z;
        let span = match &t.kind {
            Kind::Block { foot, .. } => part.wide_span(t.steel, *foot, t.height, plan, floor, around(0.0, p.width)),
            Kind::Bars { .. } => part.meets(z, floor).then_some(across),
        };
        let Some(past) = span.and_then(|on| part.past(on)) else { continue };
        deep = past.max(deep);
        if part.plus { hi.0 = part.face().min(hi.0) } else { lo.0 = part.face().max(lo.0) }
    }
    for j in soft {
        let [jaw_along, jaw_across, jz] = j.steel_box(plan);
        if !meet(along, jaw_along) || !meet(z, jz) {
            continue;
        }
        let open = j.open(along, z, plan);
        let span = cut(&[jaw_along]);
        if j.fixed_side {
            let face = jaw_across.0.min(own.1 - j.thickness) + open;
            let d = span.1 - face;
            if d > deep {
                deep = d;
                whose = Some(j);
            }
            if face < hi.0 {
                hi = (face, Some(j));
            }
        } else {
            let face = jaw_across.1.max(own.0 + j.thickness) - open;
            let d = face - span.0;
            if d > deep {
                deep = d;
                whose = Some(j);
            }
            if face > lo.0 {
                lo = (face, Some(j));
            }
        }
    }
    let whose = whose.map_or("a jaw".to_owned(), |j| format!("the soft jaw '{}'", j.steel.name));
    (deep, whose, (hi.0 - lo.0).max(0.0))
}

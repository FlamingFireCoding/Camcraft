//! A block, a pair of parallels, a soft jaw or a fixture from a file that stands in the bed of a
//! built-in vise (#9674, #10061, #10164, `seat_check`): the steel under the floor, down to the
//! table. No steel can stand there on a machine. It stands on the floor, higher than it is
//! drawn, and a program that clears the drawn one can cut into the real one.
//!
//! - **One rule for each vise**: with plain jaws, with soft jaws, with no stock in it,
//!   tilted, or beside a stock that cannot be read. So it is asked here, one time, after
//!   the seat was judged, and not in one of its paths.
//! - **The shape as it is drawn** (#10164, [`depth`]): the facets of the piece, never its sizes.
//!   An import over a block keeps the sizes of the old block. So a bar of a pair, a notch
//!   and a leg of a fixture are each read where they are, and no box stands for them.
//! - **A touch is not steel in steel**: a share of up to [`TOL`] on an axis of the vise is
//!   none. A block that stands on the floor, against a side of the vise, or under the
//!   vise has no finding.
//! - **The depth is a height**: from the lowest to the highest steel of the piece between the
//!   floor and the underside of the vise, where it is over the bed.
//! - **Not read here**: a strap clamp, a plate, a rotary subplate, a chuck and a mod vise.
//! - **Not read here**: the jaws, and the step of a grip jaw. `seat_check_in_a_jaw` asks them
//!   for each vise in the same way, and says it with [`say`].
//!
//! Provenance: our own geometry over the profiles of `vise::mesh` and
//! `vise::self_centering`; the cut at a plane is the one of
//! `seat_check_shims`.

use std::sync::Arc;

use flecs_ecs::prelude::World;

use super::{Finding, HOLDS_NOTHING, Level, OFF_THE_STOCK, Step, finding, is_plain};
use crate::accessory::Accessory;
use crate::geometry::{Point3, Triangle, transform_inverse_point, transform_point};
use crate::held_stock::{Range, TOL};
use crate::schema::{FixtureDef, Location};
use crate::vise::{ViseParams, ViseStyle};
use crate::{fixture, model};

/// A block by its sizes: length, width, height.
type Sizes = [f64; 3];

/// `what` at `at` as blocks, each with its own place: a block is one, and a pair of parallels
/// is its two bars. Nothing for each other accessory.
pub(super) fn blocks_of(what: &Accessory, at: &Location) -> Vec<(Sizes, Location)> {
    match *what {
        Accessory::Block { length, width, height } => vec![([length, width, height], *at)],
        Accessory::Parallels { height, thickness, length, spacing } => [-0.5, 0.5]
            .map(|side| {
                let pos = transform_point(Point3::new(0.0, side * (spacing + thickness), 0.0), at.pos, at.rot);
                ([length, thickness, height], Location { pos, ..*at })
            })
            .into(),
        _ => Vec::new(),
    }
}

/// A piece that can stand in the bed: its name, what it is, its facets in its own frame, and
/// where it stands.
struct Piece {
    name: String,
    noun: &'static str,
    facets: Arc<[Triangle]>,
    at: Location,
}

/// What a fixture that is asked here is called; `None` for one that is not asked.
fn noun_of(def: &FixtureDef) -> Option<&'static str> {
    match def.accessory {
        Some(Accessory::Block { .. }) => Some("block"),
        Some(Accessory::Parallels { .. }) => Some("parallels"),
        Some(Accessory::StepBlock { .. }) => Some("step block"),
        Some(Accessory::SoftJaw { .. }) => Some("soft jaw"),
        _ => is_plain(def).then_some("fixture"),
    }
}

/// Name each piece in the bed of a vise of setup `declared`, whose stock is from `from`: in the
/// hold that its vise has already, else in one of its own.
pub(super) fn judge(world: &World, declared: Option<&str>, from: &str, out: &mut Vec<Finding>) {
    let setup = declared.unwrap_or_default();
    let (mut vises, mut pieces) = (Vec::new(), Vec::new());
    for (name, e) in fixture::tagged(world, declared) {
        let Some(def) = fixture::def_of(world, &e) else { continue };
        let at = model::transform_of(world, &e).unwrap_or_default();
        if let Some(p) = def.vise {
            vises.push((name, p, at));
        } else if let Some((noun, facets)) = noun_of(&def).zip(model::facets_of(world, &e)) {
            pieces.push(Piece { name, noun, facets, at });
        }
    }
    for (vise, p, at) in &vises {
        for piece in &pieces {
            let Some(deep) = depth(p, at, &piece.facets, &piece.at) else { continue };
            let stands = if piece.noun == "parallels" { "stand" } else { "stands" };
            let what = format!("the {} '{}' {stands} {deep:.3} mm in the bed of the vise", piece.noun, piece.name);
            let advice = format!("lift the {} out of the bed of the vise", piece.noun);
            say(out, (vise, setup, from), what, &advice, |steps: &[Step]| still_in(steps, (vise, p, at), piece));
        }
    }
}

/// Is `f` the hold on the seat of the vise `vise` of `setup`?
pub(super) fn is_hold_on(f: &Finding, vise: &str, setup: &str) -> bool {
    f.level == Level::Hold && f.kind == OFF_THE_STOCK && f.setup == setup && f.fixture == vise
}

/// Say `what` of a block in the steel of `vise`: in the hold that the vise has already, else in
/// one of its own. `still`: does the block stand in that steel after these steps too?
pub(super) fn say(out: &mut Vec<Finding>, (vise, setup, from): (&str, &str, &str), what: String, advice: &str, still: impl Fn(&[Step]) -> bool) {
    // The hold on a vise that is beside the stock is a finding of its own. It offers no seat
    // where this one says that the vise cannot be seated.
    let beside = |f: &&mut Finding| f.kind == HOLDS_NOTHING && f.setup == setup && f.fixture == vise;
    for f in out.iter_mut().filter(beside) {
        f.refusal.get_or_insert_with(|| advice.into());
        f.steps.clear();
    }
    let Some(f) = out.iter_mut().find(|f| is_hold_on(f, vise, setup)) else {
        let mut f = finding(vise, setup, from, Level::Hold, OFF_THE_STOCK, what);
        f.refusal = Some(advice.into());
        out.push(f);
        return;
    };
    f.what = format!("{}, {what}", f.what);
    // No word of the user covers a block that cannot stand where it is.
    f.hang = None;
    // The seat stays only where it takes the vise and the block apart. A refusal that is
    // there already has the first word.
    if f.refusal.is_none() && still(&f.steps) {
        f.refusal = Some(advice.into());
        f.steps.clear();
    }
}

/// Does the piece stand in the bed after `steps` too?
fn still_in(steps: &[Step], vise: (&String, &ViseParams, &Location), piece: &Piece) -> bool {
    let (mut p, mut at, mut stands) = (vise.1, vise.2, &piece.at);
    for s in steps {
        match s {
            Step::Vise(n, to) if n == vise.0 => p = to,
            Step::Move(n, to) if n == vise.0 => at = to,
            Step::Move(n, to) if *n == piece.name => stands = to,
            _ => {}
        }
    }
    depth(p, at, &piece.facets, stands).is_some()
}

/// The bed in the frame of its vise: along the jaws, across them, and up.
pub(super) fn bed(p: &ViseParams) -> [Range; 3] {
    let across = match p.style {
        ViseStyle::Standard => (p.jaw_body_depth - p.length, p.jaw_body_depth),
        ViseStyle::SelfCentering(_) => (-0.5 * p.length, 0.5 * p.length),
    };
    // The frame of a vise with a grip step is on the step, and its floor is lower.
    let floor = -p.seat_height();
    [(-0.5 * p.width, 0.5 * p.width), across, (floor - p.base_height, floor)]
}

/// How much of the height of a body stands in the bed of the vise `p` at `at`; `None` for no
/// more than a touch.
///
/// Its surface in the bed gives the heights. Where the lowest or the highest of it is a face
/// with steel on its far side, the steel goes on to the next face, or out of the bed. A body
/// with no surface in the bed is clear of it, or has all of it inside.
fn depth(p: &ViseParams, at: &Location, facets: &[Triangle], stands: &Location) -> Option<f64> {
    let [along, across, up] = bed(p);
    let seen = |q: Point3| {
        let q = transform_inverse_point(transform_point(q, stands.pos, stands.rot), at.pos, at.rot);
        [q.x, q.y, q.z]
    };
    let facets: Vec<[[f64; 3]; 3]> = facets.iter().map(|t| [seen(t.a), seen(t.b), seen(t.c)]).collect();
    // The lowest and the highest surface in the bed, each with a point of a face at that height.
    let (mut low, mut high) = ((f64::INFINITY, None), (f64::NEG_INFINITY, None));
    for f in &facets {
        let mut poly = f.to_vec();
        for (axis, r) in [(0, along), (1, across), (2, up)] {
            poly = cut(&poly, axis, r.0 + TOL, 1.0);
            poly = cut(&poly, axis, r.1 - TOL, -1.0);
        }
        if poly.is_empty() {
            continue;
        }
        let z = poly.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |z, q| (z.0.min(q[2]), z.1.max(q[2])));
        let n = poly.len() as f64;
        let mid = [0, 1].map(|k| poly.iter().map(|q| q[k]).sum::<f64>() / n);
        // A wall has no steel over it or under it to ask for. At one height a face goes first.
        let face = (area_from_above(f) > 0.0).then_some(mid);
        if z.0 < low.0 || (z.0 == low.0 && low.1.is_none()) {
            low = (z.0, face);
        }
        if z.1 > high.0 || (z.1 == high.0 && high.1.is_none()) {
            high = (z.1, face);
        }
    }
    let middle = 0.5 * (up.0 + up.1);
    if low.0 > high.0 {
        let mid = [0.5 * (along.0 + along.1), 0.5 * (across.0 + across.1)];
        let (under, over) = faces_at(&facets, mid, middle);
        return (under.len() % 2 == 1 && over.len() % 2 == 1).then_some(up.1 - up.0);
    }
    let (mut z0, mut z1) = (low.0, high.0);
    if let Some(mid) = low.1 {
        let (under, _) = faces_at(&facets, mid, z0 - TOL);
        if under.len() % 2 == 1 {
            z0 = under.into_iter().fold(f64::NEG_INFINITY, f64::max);
        }
    }
    if let Some(mid) = high.1 {
        let (_, over) = faces_at(&facets, mid, z1 + TOL);
        if over.len() % 2 == 1 {
            z1 = over.into_iter().fold(f64::INFINITY, f64::min);
        }
    }
    // What was cut at the touch goes on to the end of the bed.
    let z0 = if z0 <= up.0 + TOL { up.0 } else { z0 };
    let z1 = if z1 >= up.1 - TOL { up.1 } else { z1 };
    // A sheet, or a face of an open mesh with no other face behind it: steel is there all the
    // same, and what is known of it is how far it is under the floor.
    Some(if z1 - z0 > TOL { z1 - z0 } else { up.1 - z0 })
}

/// Two times the area of a facet as it is seen from above.
fn area_from_above([a, b, c]: &[[f64; 3]; 3]) -> f64 {
    ((b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])).abs()
}

/// The heights of the facets on the vertical line at `at`: those under `z`, and those over it.
/// A line through the common edge of two facets meets one of them.
fn faces_at(facets: &[[[f64; 3]; 3]], at: [f64; 2], z: f64) -> (Vec<f64>, Vec<f64>) {
    let meets = |f: &&[[f64; 3]; 3]| {
        let right = |a: usize, b: usize| {
            // The same order for the two facets of an edge, so that the two agree.
            let (p, q) = if (f[a][1], f[a][0]) <= (f[b][1], f[b][0]) { (f[a], f[b]) } else { (f[b], f[a]) };
            (p[1] > at[1]) != (q[1] > at[1]) && at[0] < p[0] + (q[0] - p[0]) * (at[1] - p[1]) / (q[1] - p[1])
        };
        right(0, 1) ^ right(1, 2) ^ right(2, 0)
    };
    let height = |f: &[[f64; 3]; 3]| {
        let [a, b, c] = *f;
        let (u, v) = ([0, 1, 2].map(|k| b[k] - a[k]), [0, 1, 2].map(|k| c[k] - a[k]));
        let n = [u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0]];
        a[2] - (n[0] * (at[0] - a[0]) + n[1] * (at[1] - a[1])) / n[2]
    };
    facets.iter().filter(meets).map(height).filter(|h| h.is_finite()).partition(|h| *h < z)
}

/// The part of the convex `poly` on the side `sign` of the plane at `bound` on `axis`.
pub(super) fn cut(poly: &[[f64; 3]], axis: usize, bound: f64, sign: f64) -> Vec<[f64; 3]> {
    let off = |q: &[f64; 3]| sign * (q[axis] - bound);
    let mut out = Vec::with_capacity(poly.len() + 1);
    for (a, b) in poly.iter().zip(poly.iter().cycle().skip(1)) {
        let (da, db) = (off(a), off(b));
        if da >= 0.0 {
            out.push(*a);
        }
        // The ends are on two sides, so `da - db` is not zero.
        if (da >= 0.0) != (db >= 0.0) {
            let t = da / (da - db);
            out.push([0, 1, 2].map(|k| a[k] + t * (b[k] - a[k])));
        }
    }
    out
}

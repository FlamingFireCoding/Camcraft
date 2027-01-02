//! A top under a sliver of a stock that is read in columns (#9505): no column sees
//! stock over it, so the carrier question does not count it. The material itself is
//! read over its feet, and a small grip there is said. Only that word is added:
//! what carries the part does not change.
//! Provenance: our own design over `held_stock` and the contact of `seat_check_grip`.

use super::{gap_over_top, has_top, in_vise, lowest_over, top_of};
use crate::held_stock::{Foot, Plan, Range};
use crate::seat_check::grip::{self, Grip};
use crate::seat_check::{Finding, Scene, Steel};
use crate::geometry::Aabb;

/// A foot is read this far past the box of the stock, mm.
const MARGIN: f64 = 0.1;

/// The small grips on the tops that no column sees stock over. `holders` and `said`: the
/// steel that its own rule already judged, as for who carries the part. Where a holder
/// really clamps the part, no top says one.
pub(in crate::seat_check) fn judge(s: &Scene, holders: &[&Steel], said: &[String], clamped: bool) -> Vec<Finding> {
    if clamped {
        return Vec::new();
    }
    let film = s.held.tol;
    // A holder, and steel in a vise, keeps its holder's judgment.
    let held = |t: &Steel| holders.iter().any(|h| h.name == t.name || in_vise(t, h));
    let mut reads: Vec<(f64, &str, Grip)> = Vec::new();
    for t in s.tagged.iter().filter(|t| has_top(&t.def) && !held(t) && !said.contains(&t.name)) {
        let Some(top) = top_of(t) else { continue };
        if top.z < s.all.min.z - film || top.z > s.all.max.z + film || lowest_over(s, &top).is_some() {
            continue;
        }
        let feet: Vec<Foot> = top.feet.iter().filter_map(|f| at_the_stock(&top.plan, *f, &s.all)).collect();
        reads.extend(grip::of_unseen_feet(s, &top.plan, top.z, &feet).map(|g| (top.z, t.name.as_str(), g)));
    }
    if reads.iter().all(|r| r.2 == Grip::Held) {
        return Vec::new();
    }
    // A top that the columns see, and that carries the part at that height, hushes it.
    let unseen = reads.len();
    for t in s.tagged.iter().filter(|t| has_top(&t.def) && !held(t)) {
        let touches = gap_over_top(s, t).is_some_and(|(_, gap)| gap.abs() <= film);
        let Some(top) = top_of(t).filter(|_| touches) else { continue };
        reads.push((top.z, t.name.as_str(), grip::of_feet(s, &top.plan, top.z, &top.feet)));
    }
    let mut found = grip::said_of_tops(s, &reads);
    found.retain(|f| reads.iter().take(unseen).any(|r| r.1 == f.fixture));
    found
}

/// The part of `foot` of `plan` that is at the box of the stock; `None`: none of it.
fn at_the_stock(plan: &Plan, foot: Foot, all: &Aabb) -> Option<Foot> {
    let corners = [(all.min.x, all.min.y), (all.max.x, all.min.y), (all.max.x, all.max.y), (all.min.x, all.max.y)]
        .map(|(x, y)| plan.local(x, y));
    let span = |v: [f64; 4]| v.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |o: Range, v| (o.0.min(*v), o.1.max(*v)));
    let cut = |a: Range, b: Range| Some((a.0.max(b.0 - MARGIN), a.1.min(b.1 + MARGIN))).filter(|r| r.1 > r.0);
    Some((cut(foot.0, span(corners.map(|c| c.0)))?, cut(foot.1, span(corners.map(|c| c.1)))?))
}

//! A lower level's descent after a lift (#6138, #9219), split out of
//! `ladder_links.rs` at the 400-line seam: planned from the plunge height
//! over the floor above, or over the blend rest that stands there, with the
//! plan from the floor itself as the stand-in. Provenance: the plunge-height
//! rule of published CAM practice (`start_plane.rs`); no vendor material
//! consulted.

use crate::cl::PathBuilder;
use crate::entry::Entry3D;
use crate::geo2d::Point2;

use super::blend_rest;
use super::descent::{Cuts, Descent, Lvl, plan, push, start};
use super::descent_dive::moves_clear;
use super::ladder_links::LevelWalk;
use super::levels::Motion;
use super::start_plane::{feed_to_floor, lifted_from, rapids_under};

/// [`post_lifted`], and the note of each straight feed that is new (#9219).
/// The descent is posted a second time, on a copy, with no blend rest read:
/// a deep straight feed through the rest that this copy has too was always
/// there and stays unnamed. Each other one is named, whatever the copy did in
/// its place: a rapid into the rest, a slope, or a dive at a different point.
#[allow(clippy::too_many_arguments)]
pub(super) fn push_lifted(b: &mut PathBuilder, arm: Entry3D, zig: bool, l: &Lvl, leg: Point2, lv: &LevelWalk, tz: f64, m: &Motion) -> Cuts {
    let n0 = b.moves_len();
    let before = m.blend_rest.is_some().then(|| b.clone());
    let cuts = post_lifted(b, arm, zig, l, leg, lv, tz, m);
    let deep = blend_rest::deep_feeds(b.moves(), n0, lv.prev_z, m);
    if let Some(mut blind) = before.filter(|_| !deep.is_empty()) {
        post_lifted(&mut blind, arm, zig, l, leg, lv, tz, &m.clone().with_blend_rest(None, f64::NAN));
        let had = blend_rest::deep_feeds(blind.moves(), n0, lv.prev_z, m);
        for f in deep.iter().filter(|f| !had.iter().any(|h| h.covers(f))) {
            blend_rest::name_feed(b, f);
        }
    }
    cuts
}

/// Plan and post a lower level's descent from [`lifted_from`] after a lift
/// to `tz` (#6138). The band between the floor above and the plunge height
/// over it is cut air, but an arm that runs through it can cross an earlier
/// entry of a different shape there (the verifier's Crossing law), or no
/// longer fit where the arm from the floor did. Then the arm starts on the
/// floor above as before, and the band over its start is fed straight down
/// at the plunge feed, named: never a rapid to the floor.
#[allow(clippy::too_many_arguments)]
fn post_lifted(b: &mut PathBuilder, arm: Entry3D, zig: bool, l: &Lvl, leg: Point2, lv: &LevelWalk, tz: f64, m: &Motion) -> Cuts {
    let from = lifted_from(lv.prev_z, tz, m.links.approach.plunge_height);
    let d = plan(arm, zig, l, leg, lv.z, from, m);
    if from <= lv.prev_z {
        return push(b, &d, l, lv.z, tz, m);
    }
    let n0 = b.moves_len();
    // #9219: blend rest at its start stands over the previous floor, so the
    // descent starts from over that rest.
    let raised = blend_rest::plan_over(b, &d, arm, zig, l, leg, lv, tz, m);
    let mat_top = raised.as_ref().map_or(l.mat_top, |r| r.1);
    let (d, floor) = (raised.map_or(d, |r| r.0), l);
    let l = &Lvl { mat_top, ..*floor };
    let Some(d0) = floor_plan(b, &d, l, arm, zig, floor, leg, lv, tz, m) else {
        return push(b, &d, l, lv.z, tz, m);
    };
    let mut fed = b.clone();
    let at = start(&d0, floor, leg, m);
    // #9219: the rapid stops over the rest, and the feed goes through it, so
    // the centre-cutting law reads the rest too. `from` stays the planned
    // stop: a later rapid under it is still refused.
    let stand = blend_rest::rapid_top(b, at, lv.prev_z, m);
    if let Some(d) = blend_rest::not_center_cutting(b, at, stand, l, leg, lv, tz, m) {
        return push(b, &d, l, lv.z, tz, m);
    }
    let over = lifted_from(stand, tz, m.links.approach.plunge_height);
    feed_to_floor(&mut fed, at, tz, over, lv.prev_z, m.links.approach.plunge(m.plunge_feed));
    let cuts = push(&mut fed, &d0, floor, lv.z, lv.prev_z, m);
    if rapids_under(&fed, n0, from) {
        // The floor plan re-routed (a helix that crosses, say) and would
        // rapid down to the floor again: the lifted plan stands, and the
        // verifier names any crossing it makes.
        return push(b, &d, l, lv.z, tz, m);
    }
    *b = fed;
    cuts
}

/// The plan from the floor above, where it stands in for the lifted `d`:
/// only where the lift made the crossing or a worse stand-in (a ramp to
/// depth, say, starts over the top on both plans), the floor plan is clear,
/// and the lifted one crosses or the floor one stands down less. A short
/// ramp along the first cut that fits from the floor but not from the plunge
/// height over it stays a ramp: the lift never turns it into an axial dive
/// into the uncut stock of the level.
#[allow(clippy::too_many_arguments)]
fn floor_plan(
    b: &PathBuilder, d: &Descent, l: &Lvl, arm: Entry3D, zig: bool, floor: &Lvl, leg: Point2, lv: &LevelWalk, tz: f64, m: &Motion,
) -> Option<Descent> {
    let clear = moves_clear(b, d, l, lv.z, tz, m);
    if clear && stand_down(d) == StandDown::None {
        return None;
    }
    let d0 = plan(arm, zig, floor, leg, lv.z, lv.prev_z, m);
    let lifted_stands = (clear && stand_down(&d0) >= stand_down(d)) || !moves_clear(b, &d0, floor, lv.z, tz, m);
    (!lifted_stands).then_some(d0)
}

/// How far the asked arm stood down, least first: not at all, to a named
/// fallback arm, to an axial dive into the stock (a substituted dive, or a
/// named plunge into material), or to a refusal.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
enum StandDown {
    None,
    Fallback,
    Dive,
    Refused,
}

/// The [`StandDown`] of a planned descent.
fn stand_down(d: &Descent) -> StandDown {
    match d {
        Descent::Refused(_) => StandDown::Refused,
        Descent::Sub(_) => StandDown::Dive,
        Descent::Named(inner, _) => match **inner {
            Descent::Plunge(_) => StandDown::Dive,
            _ => stand_down(inner).max(StandDown::Fallback),
        },
        Descent::XyArc(inner, _) => stand_down(inner),
        _ => StandDown::None,
    }
}

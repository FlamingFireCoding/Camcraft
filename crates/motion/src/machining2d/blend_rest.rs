//! #9219: offset-ring fillets leave corner rest. A level-change rapid must
//! stop at the plunge height over that rest, not over the previous floor
//! as if the sharp corner had been cut. On a tilted plane a centre-cutting
//! straight feed through that rest, longer than one stepdown plus the
//! plunge height, is refused: the verifier's plunge law reads world-Z only,
//! so it cannot hold the post there.
//!
//! The column reading matches the verifier (`verify` rest chords): a flat
//! cut clears its disc down to its Z; a sloped cut clears its span only
//! at the shallower Z and its deep end at that end's Z. Samples are the
//! verifier's footprint rings. A point outside the blend's material
//! region is not stock. No region (blend off) leaves the planned top.
//! Provenance: the rapid-to-R-plane convention, applied to stock the
//! fillet did not remove. No vendor material consulted.

use crate::cl::{Move, MoveKind, PathBuilder, Toolpath};
use crate::entry::Entry3D;

use super::gen_error::GenError;
use crate::geo2d::Point2;

use super::descent::{Descent, Lvl, plan, start};
use super::ladder_links::LevelWalk;
use super::levels::Motion;
use super::start_plane::lifted_from;

/// Slack of a height comparison (mm).
const EPS: f64 = 1e-9;

/// Chord sagitta the verifier's rest chords use (mm).
const CHORD: f64 = 0.01;

/// Rim samples of one footprint ring, matching the verifier's disc.
const RIM: usize = 16;

/// Rings of the footprint disc out to the tool radius.
const RINGS: usize = 8;

/// One cutting chord and the Z it clears a column down to.
struct Span {
    a: Point2,
    b: Point2,
    z: f64,
}

/// #9219: the descent of [`plan`] from over the blend rest at its own start,
/// with the material top it was planned for. `None` where no rest stands
/// over the previous floor there: the planned descent is right as it is.
/// A second start (the plan can move it) over a higher rest is planned from
/// over the stock top.
#[allow(clippy::too_many_arguments)]
pub(super) fn plan_over(
    b: &PathBuilder, d: &Descent, arm: Entry3D, zig: bool, l: &Lvl, leg: Point2, lv: &LevelWalk, tz: f64, m: &Motion,
) -> Option<(Descent, f64)> {
    let stand = rapid_top(b, start(d, l, leg, m), lv.prev_z, m);
    if stand <= lv.prev_z + EPS {
        return None;
    }
    let over = |top: f64| {
        let high = Lvl { mat_top: top, ..*l };
        plan(arm, zig, &high, leg, lv.z, lifted_from(top, tz, m.links.approach.plunge_height), m)
    };
    let raised = over(stand);
    if rapid_top(b, start(&raised, l, leg, m), lv.prev_z, m) <= stand + EPS {
        return Some((raised, stand));
    }
    Some((over(m.top_z), m.top_z))
}

/// #9219: the straight feed at `at` through blend rest that stands to
/// `stand`, for a tool that is not centre-cutting: the helix or the ramp
/// from over the stock top, or the refusal by name. The generator asks, so
/// the frame of the plane does not matter. Rest under the rim alone counts
/// too, as in the verifier's law. `None`: the feed is allowed.
#[allow(clippy::too_many_arguments)]
pub(super) fn not_center_cutting(b: &PathBuilder, at: Point2, stand: f64, l: &Lvl, leg: Point2, lv: &LevelWalk, tz: f64, m: &Motion) -> Option<Descent> {
    let a = &m.links.approach;
    if a.center_cutting || stand <= lv.prev_z + EPS || !m.over_stock(at) {
        return None;
    }
    Some(super::descent_dive::restart(b, l, leg, lv.z, lifted_from(m.top_z.max(stand), tz, a.plunge_height), tz, m))
}

/// Material top the rapid stops over. `mat_top` unless blend rest still
/// stands higher inside the tool disc.
pub(super) fn rapid_top(b: &PathBuilder, xy: Point2, mat_top: f64, m: &Motion) -> f64 {
    let Some(region) = m.blend_rest.as_ref() else {
        return mat_top;
    };
    let r = m.tool_r();
    let top = m.top_z;
    if !(r.is_finite() && r > 0.0 && mat_top.is_finite() && top.is_finite() && top > mat_top) {
        return mat_top;
    }
    let r2 = (r + 1e-9) * (r + 1e-9);
    let cuts = spans(b.moves());
    let mut stand = mat_top;
    for q in footprint(xy, r) {
        if stand >= top - 1e-9 {
            break;
        }
        if !region.contains(q) {
            continue;
        }
        let z = column(&cuts, q, r2, top);
        if z > stand {
            stand = z;
        }
    }
    stand
}

/// The verifier's footprint about `c`, out to radius `d`: the centre,
/// then ring k at `d k / RINGS`.
fn footprint(c: Point2, d: f64) -> Vec<Point2> {
    let mut pts = vec![c];
    for k in 1..=RINGS {
        let rad = d * k as f64 / RINGS as f64;
        let n = (RIM * k).div_ceil(RINGS).max(1);
        for j in 0..n {
            let t = std::f64::consts::TAU * j as f64 / n as f64;
            pts.push(Point2::new(c.x + rad * t.cos(), c.y + rad * t.sin()));
        }
    }
    pts
}

/// Cutting spans of the moves already posted, deepest Z first.
fn spans(moves: &[Move]) -> Vec<Span> {
    let mut v = Vec::new();
    for m in moves {
        if m.kind == MoveKind::Rapid {
            continue;
        }
        let (z0, z1) = (m.from.z, m.to.z);
        let sloped = z0.is_finite() && z1.is_finite() && z0 != z1;
        let span = if sloped { z0.max(z1) } else { z1 };
        for (a, b) in m.chords(CHORD) {
            v.push(Span { a, b, z: span });
        }
        if sloped {
            let deep = if z1 < z0 { m.to } else { m.from };
            let p = Point2::new(deep.x, deep.y);
            v.push(Span {
                a: p,
                b: p,
                z: deep.z,
            });
        }
    }
    v.sort_by(|p, q| p.z.total_cmp(&q.z));
    v
}

/// Height of material still in q's column: the deepest posted cut that
/// reaches it, else the stock top.
fn column(cuts: &[Span], q: Point2, r2: f64, top: f64) -> f64 {
    for c in cuts {
        if c.z >= top {
            break;
        }
        if dist2(q, c.a, c.b) <= r2 {
            return c.z;
        }
    }
    top
}

fn dist2(p: Point2, a: Point2, b: Point2) -> f64 {
    let (dx, dy) = (b.x - a.x, b.y - a.y);
    let dd = dx * dx + dy * dy;
    let t = if dd > 0.0 && dd.is_finite() {
        (((p.x - a.x) * dx + (p.y - a.y) * dy) / dd).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let (ex, ey) = (p.x - a.x - t * dx, p.y - a.y - t * dy);
    ex * ex + ey * ey
}

/// Sentence of [`tilted_blend_hold`]. The app pin matches this text.
pub const TILTED_BLEND_HOLD: &str = "a tilted plane holds the blend level drop: a straight feed through the corner rest is longer than one stepdown plus the plunge height, so this job is refused and nothing is posted";

/// #9219: on a tilted plane the verifier's plunge law is silent (world-Z
/// only), so a straight tool-axis feed longer than one stepdown plus the
/// plunge height is refused and nothing is posted. An upright plane keeps
/// the feed. A helix or a ramp has XY motion and is not this feed.
pub fn tilted_blend_hold(tilted: bool, path: &Toolpath, stepdown: f64, plunge_height: f64) -> Result<(), GenError> {
    if !tilted {
        return Ok(());
    }
    let limit = stepdown + plunge_height;
    let deep = path.moves.iter().any(|m| {
        m.kind != MoveKind::Rapid
            && (m.from.x - m.to.x).hypot(m.from.y - m.to.y) < 1e-6
            && m.from.z - m.to.z > limit + 1e-6
    });
    if deep {
        Err(GenError::Invalid(TILTED_BLEND_HOLD.into()))
    } else {
        Ok(())
    }
}

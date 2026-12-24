//! #8738 (Fixes #8664): beside two "Do not touch" items, a kept arc must
//! not come nearer to either item than main's all-chord walk did. Item A
//! cuts a faceted ring; item B sits 0.2 mm clear of its keep-out on the
//! far side. With one floor for both, the arcs beside B were held to A's
//! least chord gap (about 0) and bowed up to the tolerance toward B.
//!
//! Input: circle R25 at 128 facets, Outside, 6 mm flat, clearance 1,
//! tolerance 0.01, no lead, Top 10, Bottom 0, stepdown 4, both items
//! Z -5..20. Each case is checked against main `d174416bd5`, measured with
//! the same exact clearance below:
//! - "review": the item corners of the #8738 pre-review, climb, no blend,
//!   no tabs. Main posts 749 moves, no arc; B's least clearance is
//!   1.199998 mm on main, and was 1.193306 mm with one floor for both.
//! - "cut": a pair from our own probe (full precision: rounding moves it),
//!   conventional, 2 tabs, blend R3. Main posts 734 moves, no arc; B is
//!   1.199999884 mm on main, and was 1.193278 mm with one floor.
//!
//! Gate map (#8738): covers camcraft_motion::machining2d (contour_avoid_arcs,
//! contour_avoid_clip, contour_avoid_piece, contour_avoid_emit).
//! Provenance: the input of the #8738 pre-review and our own probe; no vendor material.

use std::f64::consts::TAU;

use camcraft_motion::cl::{ArcPlane, Toolpath};
use camcraft_motion::entry::Entry3D;
use camcraft_motion::geo2d::{Loop, Point2, Region};
use camcraft_motion::geometry::{Point3, Triangle};
use camcraft_motion::links::Links;
use camcraft_motion::machining2d::{ContourParams, Lead, Side, contour_avoid};
use camcraft_motion::tools::ToolGeom;
use camcraft_motion::verify::{AvoidItem, AvoidSpec, Cutter};

const R: f64 = 3.0;

type Quad = [(f64, f64); 4];

const REVIEW: (Quad, Quad) = (
    [(-30.784, -3.868), (-30.101, -7.809), (-34.042, -8.493), (-34.726, -4.552)],
    [(-5.221, -31.895), (0.762, -32.336), (0.615, -34.331), (-5.369, -33.889)],
);
const CUT: (Quad, Quad) = (
    [
        (-26.368455746113977, -14.647276000633365),
        (-22.913606597606904, -19.552784879542866),
        (-29.45428510281957, -24.159250410885633),
        (-32.90913425132664, -19.253741531976132),
    ],
    [
        (28.167142335047522, 15.91405402175252),
        (24.712293186540464, 20.819562900662035),
        (31.252971691753146, 25.426028432004777),
        (34.707820840260204, 20.520519553095262),
    ],
);

/// The corners of `q`, counter-clockwise (the prism's faces then point out).
fn quad(q: Quad) -> Vec<Point2> {
    let mut pts: Vec<Point2> = q.iter().map(|&(x, y)| Point2::new(x, y)).collect();
    let area: f64 = (0..4).map(|k| pts[k].x * pts[(k + 1) % 4].y - pts[(k + 1) % 4].x * pts[k].y).sum();
    if area < 0.0 {
        pts.reverse();
    }
    pts
}

fn prism(q: &[Point2]) -> Vec<Triangle> {
    let b = |k: usize| Point3::new(q[k % 4].x, q[k % 4].y, -5.0);
    let t = |k: usize| Point3::new(q[k % 4].x, q[k % 4].y, 20.0);
    let mut v = vec![
        Triangle::new(b(0), b(2), b(1)),
        Triangle::new(b(0), b(3), b(2)),
        Triangle::new(t(0), t(1), t(2)),
        Triangle::new(t(0), t(2), t(3)),
    ];
    for k in 0..4 {
        v.push(Triangle::new(b(k), b(k + 1), t(k + 1)));
        v.push(Triangle::new(b(k), t(k + 1), t(k)));
    }
    v
}

fn inside(p: &[Point2], q: Point2) -> bool {
    (0..p.len())
        .map(|k| (p[k], p[(k + 1) % p.len()]))
        .filter(|(a, b)| (a.y > q.y) != (b.y > q.y))
        .filter(|(a, b)| q.x < a.x + (q.y - a.y) * (b.x - a.x) / (b.y - a.y))
        .count()
        % 2
        == 1
}

fn pt_seg(p: Point2, a: Point2, b: Point2) -> f64 {
    let (ex, ey) = (b.x - a.x, b.y - a.y);
    let l2 = ex * ex + ey * ey;
    let t = if l2 > 0.0 { (((p.x - a.x) * ex + (p.y - a.y) * ey) / l2).clamp(0.0, 1.0) } else { 0.0 };
    (p.x - a.x - ex * t).hypot(p.y - a.y - ey * t)
}

/// The XY gap of the segment `a`-`b` to the quad: 0 where they meet.
fn seg_gap(a: Point2, b: Point2, q: &[Point2]) -> f64 {
    if inside(q, a) || inside(q, b) {
        return 0.0;
    }
    let o = |p: Point2, s: Point2, r: Point2| (s.x - p.x) * (r.y - p.y) - (s.y - p.y) * (r.x - p.x);
    (0..4)
        .map(|k| (q[k], q[(k + 1) % 4]))
        .map(|(c, d)| {
            if o(a, b, c) * o(a, b, d) < 0.0 && o(c, d, a) * o(c, d, b) < 0.0 {
                0.0
            } else {
                pt_seg(a, c, d).min(pt_seg(b, c, d)).min(pt_seg(c, a, b)).min(pt_seg(d, a, b))
            }
        })
        .fold(f64::INFINITY, f64::min)
}

/// The XY gap of an arc to the quad: sampled every 0.01 mm, each local
/// least refined by a ternary search (the gap along the arc is smooth).
fn arc_gap(from: Point2, to: Point2, c: Point2, ccw: bool, q: &[Point2]) -> f64 {
    let r = (from.x - c.x).hypot(from.y - c.y);
    let a0 = (from.y - c.y).atan2(from.x - c.x);
    let dir = if ccw { 1.0 } else { -1.0 };
    let sweep = (dir * ((to.y - c.y).atan2(to.x - c.x) - a0)).rem_euclid(TAU);
    let f = |t: f64| {
        let p = Point2::new(c.x + r * (a0 + dir * t).cos(), c.y + r * (a0 + dir * t).sin());
        seg_gap(p, p, q)
    };
    let n = ((sweep * r / 0.01).ceil() as usize).max(64);
    let step = sweep / n as f64;
    let g: Vec<f64> = (0..=n).map(|k| f(step * k as f64)).collect();
    let mut least = g.iter().copied().fold(seg_gap(to, to, q), f64::min);
    for k in 1..n {
        if g[k] <= g[k - 1] && g[k] <= g[k + 1] {
            let (mut lo, mut hi) = (step * (k - 1) as f64, step * (k + 1) as f64);
            for _ in 0..80 {
                let (m1, m2) = (lo + (hi - lo) / 3.0, hi - (hi - lo) / 3.0);
                if f(m1) < f(m2) { hi = m2 } else { lo = m1 }
            }
            least = least.min(f((lo + hi) / 2.0));
        }
    }
    least
}

/// The least clearance of the tool to the item `q` over the whole path
/// (each move whose tip is at or under the item's top, Z 20).
fn clearance(t: &Toolpath, q: &[Point2]) -> f64 {
    t.moves
        .iter()
        .filter(|m| m.from.z.min(m.to.z) <= 20.0)
        .map(|m| {
            let (a, b) = (Point2::new(m.from.x, m.from.y), Point2::new(m.to.x, m.to.y));
            match &m.arc {
                Some(arc) if arc.plane == ArcPlane::Xy => arc_gap(a, b, arc.center, arc.ccw, q),
                _ => seg_gap(a, b, q),
            }
        })
        .fold(f64::INFINITY, f64::min)
        - R
}

fn params(climb: bool, tabs: u32, blend: bool) -> ContourParams {
    ContourParams {
        tool_diameter: 2.0 * R,
        stock_to_leave: 0.0,
        clearance_z: 15.0,
        retract_z: 12.0,
        top_z: 10.0,
        bottom_z: 0.0,
        stepdown: 4.0,
        feed: 800.0,
        plunge_feed: 200.0,
        climb,
        side: Side::Outside,
        lead: Lead::None,
        tolerance: 0.01,
        tab_count: tabs,
        tab_width: 4.0,
        tab_height: 2.0,
        entry: Entry3D::Plunge,
        helix_radius: 1.0,
        blend_turns: blend,
        blend_radius: blend.then_some(3.0),
        links: Links::PLANAR,
        picks: Default::default(),
        stock_footprint: None,
        stock_solid: None,
    }
}

#[test]
fn an_arc_beside_a_second_item_comes_no_nearer_to_it_than_main() {
    let ring: Vec<Point2> = (0..128)
        .map(|k| TAU * k as f64 / 128.0)
        .map(|a| Point2::new(25.0 * a.cos(), 25.0 * a.sin()))
        .collect();
    let part = Region::new(vec![Loop::new(ring).expect("ring")]).expect("part");
    // (case, items, climb, tabs, blend, main's least clearance of A and of B)
    let cases = [
        ("review", REVIEW, true, 0, false, (1.020451474, 1.199997965)),
        ("cut", CUT, false, 2, true, (1.020187453, 1.199999884)),
    ];
    for (name, (qa, qb), climb, tabs, blend, main) in cases {
        let (a, b) = (quad(qa), quad(qb));
        let avoid = AvoidSpec {
            items: [("A", &a), ("B", &b)]
                .into_iter()
                .map(|(label, q)| AvoidItem { label: label.into(), tris: prism(q), edges: vec![] })
                .collect(),
            cutter: Cutter::flat(&ToolGeom {
                radius: R,
                nose_radius: 0.0,
                flute_len: 15.0,
                shank_radius: R,
                shank_len: 30.0,
                holder_radius: 14.0,
                holder_len: 20.0,
            }),
            clearance: 1.0,
        };
        let t = contour_avoid(&part, &params(climb, tabs, blend), &avoid).expect("the input generates");
        let arcs = t.moves.iter().filter(|m| m.arc.is_some()).count();
        let (ca, cb) = (clearance(&t, &a), clearance(&t, &b));
        assert!(arcs > 0, "{name}: the ring away from both items stays arcs ({arcs} arcs)");
        assert!(ca >= main.0 - 1e-6, "{name}: item A {ca}, main {}", main.0);
        assert!(cb >= main.1 - 1e-6, "{name}: item B {cb}, main {}", main.1);
    }
}

//! #9658: who names a rapid in metal beside the cut of a tool that leaned. Law (d) alone names an upright
//! one. For a rapid that leans itself the height field is not sufficient, and law (d7) after it names it.
//!
//! The jobs and the points of metal are those of the second review of #9739. Each point is measured again
//! here, against the stock, the tool of the rapid and the cut, with plane geometry and no code of the laws.
//!
//! Provenance: our own fixtures; no vendor material.
//!
//! Gate map (#9658): covers camcraft_sim::verify (rapids, rapids_posed, rapid_stack_lean).

use super::sideways_rapids::rect;
use camcraft_sim::cl::{Move, MoveKind, Toolpath};
use camcraft_sim::geometry::{Point3, Triangle};
use camcraft_sim::verify::{Cutter, Mode, StandingStock, ToolGeom, VerifyContext, Warning, leaning_stack_hits, leaning_stack_suspects, verify};

type V = [f64; 3];
type Way = (V, V);

const R: f64 = 3.0;
const HALF: f64 = 12.0;
const TOP: f64 = 10.0;

struct Job {
    /// The stock from Z0 up, in strips along Y: where each strip starts and ends in X, and its top.
    stock: &'static [[f64; 3]],
    /// The tip angle of the tool, 0 for a flat end.
    point: f64,
    cut: (Way, V),
    rapid: (Way, V),
    /// A point of metal in the way of the rapid.
    metal: V,
}

/// A floor at Z6 and two rims, a cone of 90 degrees, and an upright rapid.
const TRAY: Job = Job {
    stock: &[[-12.0, -9.5, 10.0], [-9.5, 9.5, 6.0], [9.5, 12.0, 10.0]],
    point: 90.0,
    cut: (([10.2555, -12.9620, 7.1708], [12.8825, -3.8771, 5.3410]), [0.33384, 0.35355, 0.87381]),
    rapid: (([0.0, 8.99, 7.9252], [9.01, -9.3314, 7.9252]), [0.0, 0.0, 1.0]),
    metal: [9.562, -6.062, 9.938],
};

/// A step at X2, a flat end, and a rapid with the axis of the cut.
const STEP: Job = Job {
    stock: &[[-12.0, 2.0, 5.0], [2.0, 12.0, 10.0]],
    point: 0.0,
    cut: (([13.4512, 6.3471, 8.6759], [-10.9540, 6.7184, 8.6759]), [0.61992, 0.03763, 0.78376]),
    rapid: (([-3.3986, -12.0, 6.1313], [-3.3986, -12.0, 5.1313]), [0.61992, 0.03763, 0.78376]),
    metal: [3.508, -10.023, 9.945],
};

fn dot(a: V, b: V) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

/// The strips as one closed mesh. The strips are not separate boxes: the law is not sure of the top of those.
fn solid(strips: &[[f64; 3]]) -> Vec<Triangle> {
    let p = |x: f64, y: f64, z: f64| Point3::new(x, y, z);
    let mut out = Vec::new();
    let mut quad = |a: Point3, b: Point3, c: Point3, d: Point3| out.extend([Triangle::new(a, b, c), Triangle::new(a, c, d)]);
    let top_of = |k: Option<usize>| k.and_then(|k| strips.get(k)).map_or(0.0, |s| s[2]);
    for (k, &[x0, x1, top]) in strips.iter().enumerate() {
        quad(p(x0, -HALF, top), p(x1, -HALF, top), p(x1, HALF, top), p(x0, HALF, top));
        quad(p(x0, HALF, 0.0), p(x1, HALF, 0.0), p(x1, -HALF, 0.0), p(x0, -HALF, 0.0));
        let (left, right) = (top_of(k.checked_sub(1)), top_of(Some(k + 1)));
        if left < top {
            quad(p(x0, HALF, left), p(x0, -HALF, left), p(x0, -HALF, top), p(x0, HALF, top));
        }
        if right < top {
            quad(p(x1, -HALF, right), p(x1, HALF, right), p(x1, HALF, top), p(x1, -HALF, top));
        }
    }
    for (k, &[x0, x1, top]) in strips.iter().enumerate() {
        // The end of a strip has a corner where a lower strip beside it ends.
        let mut ring = vec![(x0, 0.0), (x1, 0.0)];
        ring.extend(Some(top_of(Some(k + 1))).filter(|&z| z > 0.0 && z < top).map(|z| (x1, z)));
        ring.extend([(x1, top), (x0, top)]);
        ring.extend(Some(top_of(k.checked_sub(1))).filter(|&z| z > 0.0 && z < top).map(|z| (x0, z)));
        let mid = (0.5 * (x0 + x1), 0.5 * top);
        for i in 0..ring.len() {
            let (a, b) = (ring[i], ring[(i + 1) % ring.len()]);
            out.push(Triangle::new(p(mid.0, -HALF, mid.1), p(a.0, -HALF, a.1), p(b.0, -HALF, b.1)));
            out.push(Triangle::new(p(mid.0, HALF, mid.1), p(b.0, HALF, b.1), p(a.0, HALF, a.1)));
        }
    }
    out
}

impl Job {
    /// Whether the tool on its way `way`, with the axis `a`, comes over the point of metal.
    fn meets(&self, (from, to): Way, a: V) -> bool {
        (0..=4000).any(|k| {
            let t = f64::from(k) / 4000.0;
            let w = [0, 1, 2].map(|i| self.metal[i] - from[i] - t * (to[i] - from[i]));
            let up = dot(w, a);
            let out = (dot(w, w) - up * up).max(0.0).sqrt();
            let wide = if self.point > 0.0 { up * (0.5 * self.point).to_radians().tan() } else { R };
            up > 0.0 && out < wide.min(R)
        })
    }

    /// The findings on the rapid: those of law (d) alone, and those of the laws as the app asks them.
    fn findings(&self) -> [Vec<Warning>; 2] {
        let p3 = |p: V| Point3::new(p[0], p[1], p[2]);
        let facets: Vec<Triangle> = solid(self.stock);
        let stock = rect(HALF);
        let tool = ToolGeom { radius: R, nose_radius: 0.0, flute_len: 60.0, shank_radius: R, shank_len: 1.0, holder_radius: R, holder_len: 1.0 };
        let cx = VerifyContext {
            region: &stock,
            stock: Some(&stock),
            tool: &tool,
            cutter: Some(Cutter { tip_angle: self.point, ..Cutter::flat(&tool) }),
            mode: Mode::Area,
            stock_top_z: TOP,
            clearance_z: 30.0,
            gouge_tol: 0.01,
            z_tol: 1e-3,
            stock_mesh_exact: true,
            stock_facets: Some(&facets),
            ..Default::default()
        };
        let at = |kind: MoveKind, ((p, q), axis): (Way, V)| Move { axis: Some(axis), ..Move::new(kind, p3(p), p3(q), (kind != MoveKind::Rapid).then_some(500.0)) };
        let path = Toolpath { moves: vec![at(MoveKind::Feed, self.cut), at(MoveKind::Rapid, self.rapid)], ..Toolpath::default() };
        let alone = verify(&path, &cx);
        let mut all = alone.clone();
        let standing = StandingStock { solid: Some(&facets), outline: Some(&stock), facets: Some(&facets), prior: None };
        leaning_stack_hits(&path, &cx, &[], &leaning_stack_suspects(&path, &cx), &standing, &mut all);
        [alone, all].map(|w| w.into_iter().filter(|w| matches!(w, Warning::RapidInStock { at: 1 } | Warning::ShankHit { at: 1, .. })).collect())
    }
}

#[test]
fn a_rapid_in_metal_beside_a_leaning_cut_is_named() {
    for (name, job) in [("the tray", TRAY), ("the step", STEP)] {
        let inside = |&[x0, x1, top]: &[f64; 3]| x0 < job.metal[0] && job.metal[0] < x1 && job.metal[2] < top;
        assert!(job.stock.iter().any(inside), "{name}: the point is in the stock");
        assert!(job.meets(job.rapid.0, job.rapid.1), "{name}: the rapid goes through the point");
        assert!(!job.meets(job.cut.0, job.cut.1), "{name}: the cut left the point");
        let [_, all] = job.findings();
        assert!(!all.is_empty(), "{name}: no law names the rapid");
    }
    // An upright rapid beside a cut whose shape is not known is held by law (d) itself.
    let [alone, _] = TRAY.findings();
    assert!(alone.contains(&Warning::RapidInStock { at: 1 }), "law (d) alone: {alone:?}");
}

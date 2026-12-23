//! #8469 pins: an inside 2D Contour whose entry is not a Ramp (Helix,
//! Plunge or Arc) and whose level transition is Ramp starts its second
//! level in a column that no earlier descent of the Ramp arm opened. The
//! core of the pocket still stands at the top of the cut there, so the
//! level must not ramp in a straight chord across it. Each pin measures
//! the axial engagement of every move (feeds and plunges) on a height grid
//! of the stock: a flat end mill's disc lowers the grid as it cuts.
//! Provenance: our own height-grid reading of the path and the issue's
//! input; no vendor material consulted.

use camcraft_motion::cl::{MoveKind, Toolpath};
use camcraft_motion::entry::Entry3D;
use camcraft_motion::geo2d::{Loop, Point2, Region};
use camcraft_motion::links::{Link, Links};
use camcraft_motion::machining2d::{ContourParams, Lead, Side, contour};

/// Grid pitch (mm) and the reading's margin inside the tool radius.
const PITCH: f64 = 0.2;
const INSET: f64 = 0.05;
const TOP: f64 = 36.5;
const STEP: f64 = 4.0;
/// The second level of the issue's input (levels 32.5, 28.5, 24.5, 24.0).
const SECOND: f64 = 28.5;

/// A height grid over `[lo, hi]^2`, every cell at `TOP`.
struct Grid {
    lo: f64,
    n: usize,
    h: Vec<f64>,
}

impl Grid {
    fn new(lo: f64, hi: f64) -> Self {
        let n = ((hi - lo) / PITCH).ceil() as usize + 1;
        Self { lo, n, h: vec![TOP; n * n] }
    }

    fn disc(&self, c: Point2, r: f64) -> Vec<usize> {
        let idx = |v: f64| ((v - self.lo) / PITCH).round().clamp(0.0, (self.n - 1) as f64) as usize;
        let (i0, i1, j0, j1) = (idx(c.x - r), idx(c.x + r), idx(c.y - r), idx(c.y + r));
        let mut out = Vec::new();
        for j in j0..=j1 {
            for i in i0..=i1 {
                let (x, y) = (self.lo + i as f64 * PITCH, self.lo + j as f64 * PITCH);
                if (x - c.x).hypot(y - c.y) <= r {
                    out.push(j * self.n + i);
                }
            }
        }
        out
    }

    /// The stock a tool tip at `z` over `c` meets (read [`INSET`] inside
    /// the radius `r`); a cut lowers the grid under the whole disc.
    fn meet(&mut self, c: Point2, z: f64, r: f64, cut: bool) -> f64 {
        let deep = self.disc(c, r - INSET).iter().map(|&k| self.h[k] - z).fold(0.0_f64, f64::max);
        if cut {
            for k in self.disc(c, r) {
                self.h[k] = self.h[k].min(z);
            }
        }
        deep
    }
}

/// The axial engagement of each move (0 for a rapid, which the grid
/// reads but never lowers), in move order.
fn engagement(tp: &Toolpath, tool_r: f64) -> Vec<f64> {
    let mut g = Grid::new(-25.0, 25.0);
    tp.moves
        .iter()
        .map(|m| {
            let cut = m.kind != MoveKind::Rapid;
            let mut worst = 0.0_f64;
            for (a, b) in m.segments3(0.01) {
                let len = (b.x - a.x).hypot(b.y - a.y);
                let steps = (len / PITCH).ceil().max(1.0) as usize;
                for s in 0..=steps {
                    let t = s as f64 / steps as f64;
                    let c = Point2::new(a.x + (b.x - a.x) * t, a.y + (b.y - a.y) * t);
                    let d = g.meet(c, a.z + (b.z - a.z) * t, tool_r, cut);
                    if cut {
                        worst = worst.max(d);
                    }
                }
            }
            worst
        })
        .collect()
}

fn poly(pts: &[(f64, f64)]) -> Region {
    let l = Loop::new(pts.iter().map(|&(x, y)| Point2::new(x, y)).collect()).expect("loop");
    Region::new(vec![l]).expect("region")
}

/// The issue's 40 mm square pocket with sharp corners, centred at 0.
fn square() -> Region {
    poly(&[(-20.0, -20.0), (20.0, -20.0), (20.0, 20.0), (-20.0, 20.0)])
}

/// The issue's L-shaped pocket.
fn ell() -> Region {
    poly(&[(-20.0, -20.0), (20.0, -20.0), (20.0, -5.0), (-5.0, -5.0), (-5.0, 20.0), (-20.0, 20.0)])
}

/// The issue's input: D6, Inside, climb, Top Z 36.5, Bottom Z 24,
/// stepdown 4, Perpendicular lead 3 mm, overlap 2 mm, plunge height 0,
/// the entry `entry` and a Ramp transition at `angle` degrees.
fn params(entry: Entry3D, angle: f64, overlap: f64, level: Link) -> ContourParams {
    let mut links = Links { level, transition: Some(Entry3D::Ramp), ramp_angle: angle, ..Links::PLANAR };
    links.approach.center_cutting = true;
    links.approach.overlap = overlap;
    links.approach.plunge_height = 0.0;
    ContourParams {
        tool_diameter: 6.0,
        stock_to_leave: 0.0,
        clearance_z: 51.5,
        retract_z: 41.5,
        top_z: TOP,
        bottom_z: 24.0,
        stepdown: STEP,
        feed: 800.0,
        plunge_feed: 200.0,
        climb: true,
        side: Side::Inside,
        lead: Lead::Perpendicular { length: 3.0 },
        tolerance: 0.01,
        tab_count: 0,
        tab_width: 0.0,
        tab_height: 0.0,
        entry,
        helix_radius: 1.0,
        blend_turns: false,
        blend_radius: None,
        links,
        picks: Default::default(),
        stock_footprint: None,
        stock_solid: None,
    }
}

/// Every cutting move of the path cuts at most one stepdown, and the path
/// reaches the second level (whose Ramp transition is the subject).
fn check(name: &str, region: &Region, p: &ContourParams) -> Toolpath {
    let tp = contour(region, p).unwrap_or_else(|e| panic!("{name}: {e}"));
    let deep = engagement(&tp, 3.0);
    let reached = tp.moves.iter().any(|m| (m.to.z - SECOND).abs() < 1e-6);
    assert!(reached, "{name}: the path never reaches the second level");
    for (i, (m, d)) in tp.moves.iter().zip(&deep).enumerate() {
        assert!(*d <= STEP + 0.05, "{name}: move {i} ({:?} {:?} -> {:?}) cuts {d:.3} mm deep, more than the {STEP} mm stepdown", m.kind, m.from, m.to);
    }
    tp
}

#[test]
fn a_helix_entry_with_a_ramp_transition_never_ramps_across_the_uncut_core() {
    // On main: one straight ramp from X17 Y-14 Z36.5 across the pocket to
    // X-17 Y-14 Z28.5, about 6 mm deep at the cutting feed.
    for level in [Link::Clearance, Link::Auto] {
        check(&format!("square, Helix, {level:?}"), &square(), &params(Entry3D::Helix, 15.0, 2.0, level));
    }
    check("L, Helix", &ell(), &params(Entry3D::Helix, 15.0, 2.0, Link::Clearance));
}

#[test]
fn a_plunge_entry_with_a_ramp_transition_never_ramps_across_the_uncut_core() {
    // On main: the same move, about 5 mm deep.
    for level in [Link::Clearance, Link::Auto] {
        check(&format!("square, Plunge, {level:?}"), &square(), &params(Entry3D::Plunge, 15.0, 2.0, level));
    }
    check("L, Plunge", &ell(), &params(Entry3D::Plunge, 15.0, 2.0, Link::Clearance));
}

#[test]
fn an_arc_entry_with_a_ramp_transition_never_ramps_across_the_uncut_core() {
    // The Arc entry is not the Ramp arm either: its lower levels start in
    // the same unopened column.
    check("square, Arc", &square(), &params(Entry3D::Arc, 15.0, 2.0, Link::Clearance));
}

#[test]
fn the_second_level_ramps_along_the_cut_path_not_across_the_core() {
    // The fix takes the zig-zag along the lead-in and the ring, which the
    // first level cut: every point of each descending feed of a lower
    // level lies on a feed of the first level (32.5); every level cuts the
    // same path.
    let tp = check("square, Helix, the zig-zag", &square(), &params(Entry3D::Helix, 15.0, 2.0, Link::Clearance));
    let first: Vec<(Point2, Point2)> = tp
        .moves
        .iter()
        .filter(|m| m.kind == MoveKind::Feed && (m.from.z - 32.5).abs() < 1e-6 && (m.to.z - 32.5).abs() < 1e-6)
        .flat_map(|m| m.segments3(0.01))
        .map(|(a, b)| (Point2::new(a.x, a.y), Point2::new(b.x, b.y)))
        .collect();
    let off = |q: Point2| first.iter().map(|&(a, b)| seg_dist(a, b, q)).fold(f64::INFINITY, f64::min);
    let mut read = 0;
    for (i, m) in tp.moves.iter().enumerate() {
        let descends = m.kind == MoveKind::Feed && m.to.z < m.from.z - 1e-9;
        if descends && m.to.z < 32.5 - 1e-6 {
            read += 1;
            for k in 0..=20 {
                let t = f64::from(k) / 20.0;
                let q = Point2::new(m.from.x + (m.to.x - m.from.x) * t, m.from.y + (m.to.y - m.from.y) * t);
                assert!(off(q) <= 0.02, "move {i} ({:?} -> {:?}) descends {:.3} mm off the cut path", m.from, m.to, off(q));
            }
        }
    }
    assert!(read > 0, "no descent to the second level was read");
}

fn seg_dist(a: Point2, b: Point2, q: Point2) -> f64 {
    let (dx, dy) = (b.x - a.x, b.y - a.y);
    let l2 = dx * dx + dy * dy;
    let t = if l2 > 0.0 { (((q.x - a.x) * dx + (q.y - a.y) * dy) / l2).clamp(0.0, 1.0) } else { 0.0 };
    (a.x + dx * t - q.x).hypot(a.y + dy * t - q.y)
}

#[test]
fn a_shallow_ramp_angle_and_no_overlap_stay_one_stepdown_deep() {
    // The controls of the issue. On main, the 3 degree ramp still took
    // the straight chord across the core at the last, thin level (24.5 to
    // 24, 12.4 mm deep); every lower level now zig-zags on the path.
    for entry in [Entry3D::Helix, Entry3D::Plunge] {
        check(&format!("{entry:?}, 3 deg"), &square(), &params(entry, 3.0, 2.0, Link::Clearance));
        check(&format!("{entry:?}, no overlap"), &square(), &params(entry, 15.0, 0.0, Link::Clearance));
    }
}

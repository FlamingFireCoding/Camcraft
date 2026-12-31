//! #9658: an upright rapid near the cut of a tool that leaned. The column reads such a cut as the cut of
//! an upright tool, so on the side away from the lean it is read too low: the metal there still stands.
//! The one flat top of the stock covers a part of that error. So a rapid is not read against the true
//! top of a lying bar or of a casting with a sloped top there, unless it leans itself.
//!
//! The judge is plane geometry and has no code of the laws. The tool is a convex body, so what a cut takes
//! out of one vertical line is one interval. The rapid meets what is left of the line over its own end.
//!
//! `UPRIGHT_AFTER_LEAN=<set>:<first>:<count>:<file>` writes one line for each job of a larger set to the file.
//!
//! Provenance: our own fixtures, built after the review of #9739; no vendor material.
//!
//! Gate map (#9658): covers camcraft_sim::verify (rapids, rapids_capsule, raw_top, rapid_stack_lean).

use super::edge_judge::Rng;
use camcraft_sim::cl::{Move, MoveKind, Toolpath};
use camcraft_sim::geo2d::{Loop, Point2, Region};
use camcraft_sim::geometry::{Point3, Triangle, cube, cylinder};
use camcraft_sim::verify::{Cutter, Mode, RoundBar, StandingStock, ToolGeom, VerifyContext, Warning, leaning_stack_hits, leaning_stack_suspects, verify};

type V = [f64; 3];
type Way = (V, V);

/// The bar and the box round it: half as wide, half as long, and the top.
const WIDE: f64 = 13.0;
const LONG: f64 = 15.0;
const TOP: f64 = 10.0;
const TOL: f64 = 0.01;
/// A hit is more metal than this, for a tool that is this much narrower.
const HIT: f64 = 0.05;
/// Clear is more air than this, for a tool that is this much wider.
const AIR: f64 = 0.03;

fn dot(a: V, b: V) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn add(a: V, b: V, k: f64) -> V {
    [a[0] + k * b[0], a[1] + k * b[1], a[2] + k * b[2]]
}

/// The end of a tool: its radius and the radius of its corner. 0 is a flat end, `r` a ball.
#[derive(Clone, Copy, Debug)]
struct End {
    r: f64,
    c: f64,
}

impl End {
    fn rise(&self, rho: f64) -> f64 {
        let out = rho - (self.r - self.c);
        if out <= 0.0 || self.c <= 0.0 { 0.0 } else { self.c - (self.c * self.c - out * out).max(0.0).sqrt() }
    }

    /// From `p` to the skin of the tool with its tip at the origin and its axis `a`, below 0 in it.
    fn dist(&self, p: V, a: V) -> f64 {
        let h = dot(p, a);
        let (side, under) = ((dot(p, p) - h * h).max(0.0).sqrt() - (self.r - self.c), self.c - h);
        side.max(0.0).hypot(under.max(0.0)) + side.max(under).min(0.0) - self.c
    }
}

/// Whether the feed `way` of `e` with the axis `a` took the point `p`. The distance is convex along the way.
fn took(e: &End, (from, to): Way, a: V, p: V) -> bool {
    let (run, w) = (add(to, from, -1.0), add(p, from, -1.0));
    let off = |t: f64| e.dist(add(w, run, -t), a);
    let (mut lo, mut hi) = (0.0, 1.0);
    for _ in 0..32 {
        let (u, v) = (lo + (hi - lo) / 3.0, hi - (hi - lo) / 3.0);
        let (fu, fv) = (off(u), off(v));
        if fu < 0.0 || fv < 0.0 {
            return true;
        }
        if fu <= fv { hi = v } else { lo = u }
    }
    off(lo).min(off(hi)) < 0.0
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Set {
    Bar,
    Block,
    /// A casting whose top goes down along X.
    Slope,
}

#[derive(Debug)]
struct Job {
    set: Set,
    /// A plate of the part under the half of the stock with X over 0.
    part: bool,
    /// How far the bar is turned about Z.
    turn: f64,
    end: End,
    cuts: Vec<(Way, V)>,
    rapid: Way,
}

impl Job {
    /// `q` along the stock and across it.
    fn own(&self, q: (f64, f64)) -> (f64, f64) {
        let (s, c) = self.turn.sin_cos();
        (q.0 * c + q.1 * s, q.1 * c - q.0 * s)
    }

    fn top(&self, q: (f64, f64)) -> Option<f64> {
        let (along, across) = self.own(q);
        let on = along.abs() < LONG && across.abs() < WIDE;
        on.then(|| match self.set {
            Set::Bar => TOP - WIDE + (WIDE * WIDE - across * across).sqrt(),
            Set::Block => TOP,
            Set::Slope => TOP - 3.0 + 3.0 * along / LONG,
        })
    }

    /// The highest tip at which the rapid touches metal, for a tool `more` wider. Metal over a cut that
    /// is not thicker than `thin` counts as none.
    fn touch(&self, more: f64, thin: f64, cell: f64) -> f64 {
        let ((a, b), e) = (self.rapid, self.end);
        let r = e.r + more;
        let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
        let len2 = dx * dx + dy * dy;
        let n = |lo: f64, hi: f64| ((hi - lo) / cell).ceil().max(1.0) as usize;
        let (x0, x1, y0, y1) = (a[0].min(b[0]) - r, a[0].max(b[0]) + r, a[1].min(b[1]) - r, a[1].max(b[1]) + r);
        let (nx, ny) = (n(x0, x1), n(y0, y1));
        let mut best = f64::NEG_INFINITY;
        for k in 0..nx * ny {
            let q = (x0 + (x1 - x0) * ((k % nx) as f64 + 0.5) / nx as f64, y0 + (y1 - y0) * ((k / nx) as f64 + 0.5) / ny as f64);
            let t = if len2 > 0.0 { (((q.0 - a[0]) * dx + (q.1 - a[1]) * dy) / len2).clamp(0.0, 1.0) } else { 0.0 };
            let rho = (a[0] + t * dx - q.0).hypot(a[1] + t * dy - q.1);
            let Some(mut top) = self.top(q).filter(|_| rho < r) else { continue };
            let up = e.rise((rho - more).max(0.0));
            if top - up <= best {
                continue;
            }
            // A cut takes one interval of the line: where it holds two points, it holds all between them.
            let holds = |z: f64, (way, axis): &(Way, V)| took(&e, *way, *axis, [q.0, q.1, z]);
            let floor = best.max(-20.0) + up;
            while let Some(cut) = self.cuts.iter().find(|c| holds(top - thin - 1e-6, c)) {
                if top - thin - 1e-6 <= floor || holds(floor, cut) {
                    top = floor; // no more than the best so far
                    break;
                }
                let (mut out, mut inside) = (floor, top - thin - 1e-6);
                for _ in 0..30 {
                    let m = 0.5 * (out + inside);
                    if holds(m, cut) { inside = m } else { out = m }
                }
                top = out;
            }
            best = best.max(top - up);
        }
        best
    }

    /// How deep the rapid is in metal, and how deep a wider one would be. Below 0 is air.
    fn depth(&self, cell: f64) -> (f64, f64) {
        let low = self.rapid.0[2].min(self.rapid.1[2]);
        (self.touch(-HIT, HIT, cell) - low, self.touch(AIR, 0.0, cell) - low)
    }
}

fn job(set: Set, part: bool, seed: u64) -> Job {
    let mut g = Rng(seed.wrapping_mul(0x2545_F491_4F6C_DD1D) ^ 97_390 ^ set as u64);
    let r = g.pick(&[2.0, 3.0, 4.0, 5.0, 3.175, 4.7625, 6.35]);
    let end = End { r, c: g.pick(&[r, r, r, 0.25 * r, 0.0]) };
    let turn = if g.unit() < 0.5 { 0.0 } else { g.within(-0.8, 0.8) };
    let place = |g: &mut Rng| [g.within(-14.0, 14.0), g.within(-14.0, 14.0), g.within(1.0, 8.5)];
    let mut cuts = Vec::new();
    let mut from = place(&mut g);
    for _ in 0..1 + (g.unit() * 3.0) as usize {
        let (tilt, to_side) = (g.within(0.05, 0.6), g.within(0.0, std::f64::consts::TAU));
        let axis = [tilt.sin() * to_side.cos(), tilt.sin() * to_side.sin(), tilt.cos()];
        let mut to = place(&mut g);
        if g.unit() < 0.4 {
            to[2] = from[2];
        }
        cuts.push(((from, to), axis));
        from = to;
    }
    // From over the end of the cut, or near it, to a place beside it, or straight down.
    let a = if g.unit() < 0.7 { from } else { add(from, [g.within(-4.0, 4.0), g.within(-4.0, 4.0), 0.0], 1.0) };
    let (way, len) = (g.within(0.0, std::f64::consts::TAU), g.within(1.0, 12.0));
    let down = g.unit() < 0.2;
    let b = if down { a } else { add(a, [way.cos(), way.sin(), 0.0], len) };
    let level = |p: V, z: f64| [p[0], p[1], z];
    let mut job = Job { set, part, turn, end, cuts, rapid: (level(a, 0.0), level(b, 0.0)) };
    let touch = job.touch(0.0, 0.0, 0.5);
    let z = (if touch.is_finite() { touch.clamp(1.0, TOP) } else { 5.0 }) + g.within(-0.7, 0.7);
    job.rapid = (level(a, if down { 25.0 } else { z }), level(b, z));
    job
}

/// Whether the laws name the rapid, asked as the app asks them.
fn held(j: &Job) -> bool {
    let (r, last) = (j.end.r, j.cuts.len());
    let tool = ToolGeom { radius: r, nose_radius: 0.0, flute_len: 60.0, shank_radius: r, shank_len: 1.0, holder_radius: r, holder_len: 1.0 };
    let (s, c) = j.turn.sin_cos();
    let on = |along: f64, across: f64, z: f64| Point3::new(along * c - across * s, along * s + across * c, z);
    let turned = |t: &Triangle, to: &dyn Fn(Point3) -> Point3| Triangle::new(to(t.a), to(t.b), to(t.c));
    let facets: Vec<Triangle> = if j.set == Set::Bar {
        cylinder(2.0 * WIDE, 2.0 * LONG, 64).facets.iter().map(|t| turned(t, &|p| on(p.z - LONG, p.y, TOP - WIDE - p.x))).collect()
    } else {
        let fall = if j.set == Set::Slope { 3.0 } else { 0.0 };
        let high = |p: Point3| if p.z > 0.0 { TOP - fall + fall * p.x / LONG } else { p.z };
        cube(Point3::new(-LONG, -WIDE, -16.0), Point3::new(LONG, WIDE, TOP)).facets.iter().map(|t| turned(t, &|p| on(p.x, p.y, high(p)))).collect()
    };
    let ring = [(-LONG, -WIDE), (LONG, -WIDE), (LONG, WIDE), (-LONG, WIDE)].map(|(a, b)| on(a, b, 0.0)).map(|p| Point2::new(p.x, p.y));
    let stock = Region::new(vec![Loop::new(ring.to_vec()).expect("a loop")]).expect("a region");
    let plate = cube(Point3::new(0.0, -8.0, -6.0), Point3::new(9.0, 8.0, 4.0)).facets.to_vec();
    let cx = VerifyContext {
        region: &stock,
        stock: Some(&stock),
        model: j.part.then_some(&plate[..]),
        tool: &tool,
        cutter: Some(Cutter { corner_r: j.end.c, ..Cutter::flat(&tool) }),
        mode: if j.part { Mode::Envelope } else { Mode::Area },
        stock_top_z: TOP,
        clearance_z: 30.0,
        gouge_tol: TOL,
        z_tol: 1e-3,
        analytic_stock: j.set == Set::Bar,
        stock_mesh_exact: true,
        round_bar: (j.set == Set::Bar).then(|| RoundBar::of(&facets).expect("a bar")),
        stock_facets: Some(&facets),
        ..Default::default()
    };
    let at = |kind: MoveKind, (p, q): Way, axis: V| {
        let [p, q] = [p, q].map(|p| Point3::new(p[0], p[1], p[2]));
        Move { axis: Some(axis), ..Move::new(kind, p, q, (kind != MoveKind::Rapid).then_some(500.0)) }
    };
    let mut moves: Vec<Move> = j.cuts.iter().map(|&(way, axis)| at(MoveKind::Feed, way, axis)).collect();
    moves.push(at(MoveKind::Rapid, j.rapid, [0.0, 0.0, 1.0]));
    let path = Toolpath { moves, ..Toolpath::default() };
    let mut warns = verify(&path, &cx);
    let standing = StandingStock { solid: Some(&facets), outline: Some(&stock), facets: Some(&facets), prior: None };
    leaning_stack_hits(&path, &cx, &[], &leaning_stack_suspects(&path, &cx), &standing, &mut warns);
    warns.iter().any(|w| matches!(*w, Warning::RapidInStock { at } | Warning::ShankHit { at, .. } if at == last))
}

/// The job of the review of #9739: a ball of 3/8 in leans 8 degrees and cuts the bar. The upright rapid
/// after it is 0.28 mm deep in the metal on the side away from the lean.
fn reviewed(up: f64) -> Job {
    let feed = ([-1.87980, 8.77785, 5.10662], [4.53199, 2.42524, 2.26572]);
    let z = 7.74309 + up;
    Job {
        set: Set::Bar,
        part: false,
        turn: 0.38307,
        end: End { r: 4.7625, c: 4.7625 },
        cuts: vec![(feed, [-0.07174, -0.11868, 0.99034])],
        rapid: ([4.53199, 2.42524, z], [0.0, 8.24750, z]),
    }
}

#[test]
fn an_upright_rapid_beside_a_leaning_cut_in_a_lying_bar_is_held() {
    let j = reviewed(0.0);
    let (deep, _) = j.depth(0.05);
    assert!(deep > 0.2, "{deep} mm of metal");
    assert!(held(&j), "the reviewed job, {deep} mm deep");
    assert!(!held(&reviewed(TOP - 7.74309 + 0.01)), "over the bar");
}

/// Real hits that `main` holds. The true top of the stock freed each of them, in the march (the first
/// three of each set) or in the capsule read behind it (the last ones of the bar).
#[test]
fn a_rapid_into_metal_beside_a_leaning_cut_is_held() {
    let mut missed = Vec::new();
    let jobs = [(Set::Bar, &[23, 73, 281, 1132, 1665, 1920, 4553][..]), (Set::Slope, &[411, 432, 461][..])];
    for (set, seed) in jobs.into_iter().flat_map(|(set, seeds)| seeds.iter().map(move |s| (set, *s))) {
        let j = job(set, false, seed);
        let (deep, _) = j.depth(0.1);
        assert!(deep > HIT, "{set:?} {seed}: {deep} mm of metal");
        if !held(&j) {
            missed.push(format!("{set:?} {seed}: {deep:.2} mm"));
        }
    }
    assert!(missed.is_empty(), "hits that pass: {missed:?}");
}

/// One line for each job: seed, held or not, the metal in the way, the metal in the way of a wider tool.
#[test]
fn a_larger_set_is_written_when_asked() {
    use std::io::Write;
    let Ok(ask) = std::env::var("UPRIGHT_AFTER_LEAN") else { return };
    let ask: Vec<&str> = ask.splitn(4, ':').collect();
    let set = match ask[0].trim_end_matches("-part") {
        "bar" => Set::Bar,
        "block" => Set::Block,
        _ => Set::Slope,
    };
    let (first, count): (u64, u64) = (ask[1].parse().expect("the first seed"), ask[2].parse().expect("a count"));
    let mut out = std::fs::File::create(ask[3]).expect("the file");
    for seed in first..first + count {
        let j = job(set, ask[0].ends_with("-part"), seed);
        let (deep, wide) = j.depth(0.1);
        writeln!(out, "{seed} {} {deep:.4} {wide:.4} {:?} {:?} {:?}", u8::from(held(&j)), j.end, j.cuts, j.rapid).expect("a line");
    }
}

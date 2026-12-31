//! #9658: a ball tool that leans cuts a lying bar and leaves the cut with a rapid. The law for a leaning
//! rapid read the bar by its one top, and a cut by its tip: two errors that hid each other. With the right
//! height of the cut alone, a swarf program that goes away over the side of the bar was held.
//!
//! The judge is plane geometry: a point of the bar is metal when no cut took it, and its depth is the least
//! of three distances: into the bar, into the tool of the rapid, out of each cut. No distance changes faster
//! than the point moves, so a box of the search is dropped when its middle and its size prove it.
//!
//! `LEANING_BAR=<first>:<count>:<file>:<bar or block>` writes one line for each job of a larger set to the file.
//!
//! Provenance: our own fixtures; no vendor material.
//!
//! Gate map (#9658): covers camcraft_sim::verify (rapids, rapids_posed, rapids_posed_bar, raw_top).

use super::edge_judge::Rng;
use camcraft_sim::cl::{Move, MoveKind, Toolpath};
use camcraft_sim::geo2d::{Loop, Point2, Region};
use camcraft_sim::geometry::{Point3, Triangle, cube, cylinder};
use camcraft_sim::verify::{Cutter, Mode, RoundBar, ToolGeom, VerifyContext, Warning, verify};

type V = [f64; 3];

/// The bar goes along X from 0 to `LONG`.
const BAR: f64 = 12.0;
const LONG: f64 = 48.0;
const R: f64 = 3.0;
const FLUTE: f64 = 60.0;
/// The tolerance of the law.
const TOL: f64 = 0.01;
/// Metal over this is a hit, and less than `NONE` is none: the search does not go on under it.
const HIT: f64 = 0.05;
const NONE: f64 = 0.02;
/// Jobs on a bar whose rapid is clear.
const BAR_CLEAR: [u64; 9] = [12, 14, 20, 39, 50, 61, 84, 151, 663];

fn add(a: V, b: V, k: f64) -> V {
    [a[0] + k * b[0], a[1] + k * b[1], a[2] + k * b[2]]
}

fn dot(a: V, b: V) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn unit(a: V) -> V {
    let l = dot(a, a).sqrt();
    a.map(|x| x / l)
}

/// From `p` to the skin of the ball tool with the axis `a` that goes `way`, below 0 in it.
fn dist(p: V, tip: V, a: V, way: V) -> f64 {
    let (w, long) = (add(p, add(tip, a, R), -1.0), FLUTE - R);
    let (ww, wa, dw, da) = (dot(way, way), dot(way, a), dot(way, w), dot(a, w));
    let at = |t: f64, h: f64| {
        let e = add(add(w, way, -t), a, -h);
        dot(e, e).sqrt()
    };
    // The nearest place is in the parallelogram of the way and the axis, or on an edge of it.
    let up = |t: f64| at(t, (da - t * wa).clamp(0.0, long));
    let along = |h: f64| at(if ww > 0.0 { ((dw - h * wa) / ww).clamp(0.0, 1.0) } else { 0.0 }, h);
    let det = ww - wa * wa;
    let inner = if det > 1e-12 {
        let t = (dw - wa * da) / det;
        let h = da - t * wa;
        if (0.0..=1.0).contains(&t) && (0.0..=long).contains(&h) { at(t, h) } else { f64::INFINITY }
    } else {
        f64::INFINITY
    };
    inner.min(up(0.0)).min(up(1.0)).min(along(0.0)).min(along(long)) - R
}

struct Job {
    /// A lying bar, or the block round it.
    bar: bool,
    axis: V,
    cuts: Vec<(V, V)>,
    rapid: (V, V),
}

fn job(bar: bool, seed: u64) -> Job {
    let mut g = Rng(seed.wrapping_mul(0x2545_F491_4F6C_DD1D) ^ 9658);
    // A place over the side of the bar, and the axis up to 40 degrees from straight out of it.
    let side = if bar { g.within(-1.7, 1.7) } else { g.within(-0.6, 0.6) };
    let out = [0.0, side.sin(), side.cos()];
    let axis = loop {
        let a = unit(add(out, [g.within(-1.0, 1.0), g.within(-1.0, 1.0), g.within(-1.0, 1.0)], 0.6));
        if dot(a, out) > 0.77 && a[2] > -0.3 && a[2] < 0.99 {
            break a;
        }
    };
    let place = |g: &mut Rng, x: f64| {
        let s = side + g.within(-0.35, 0.35);
        let deep = g.within(7.5, 11.8);
        [x, deep * s.sin(), deep * s.cos()]
    };
    let mut x = g.within(-2.0, LONG + 2.0);
    let mut from = place(&mut g, x);
    let mut cuts = Vec::new();
    for _ in 0..1 + (g.unit() * 3.0) as usize {
        x += g.within(-9.0, 9.0);
        let to = place(&mut g, x);
        cuts.push((from, to));
        from = to;
    }
    // Away along the axis or straight out, with some error, or back along the bar.
    let kind = g.unit();
    let dir = if kind < 0.4 { axis } else if kind < 0.8 { out } else { [g.pick(&[-1.0, 1.0]), 0.0, 0.0] };
    let bend = g.pick(&[0.0, 0.05, 0.2, 0.5]);
    let dir = unit(add(dir, [g.within(-1.0, 1.0), g.within(-1.0, 1.0), g.within(-1.0, 1.0)], bend));
    let to = add(from, dir, g.within(3.0, 16.0));
    Job { bar, axis, cuts, rapid: (from, to) }
}

/// The most metal over the rapid: a depth that is met, and one that is not reached.
fn depth(j: &Job) -> (f64, f64) {
    let way = |(p, q): (V, V)| (p, add(q, p, -1.0));
    let (rapid, cuts) = (way(j.rapid), j.cuts.iter().map(|c| way(*c)).collect::<Vec<_>>());
    let deep = |p: V| {
        let across = if j.bar { p[1].hypot(p[2]) } else { p[1].abs().max(p[2].abs()) };
        let own = (BAR - across).min(p[0]).min(LONG - p[0]).min(-dist(p, rapid.0, j.axis, rapid.1));
        // A cut can only make it less.
        if own < -2.0 { own } else { cuts.iter().map(|c| dist(p, c.0, j.axis, c.1)).fold(own, f64::min) }
    };
    let mut open = vec![([0.5 * LONG, 0.0, 0.0], 0.5 * LONG)];
    let (mut met, mut bound) = (f64::NEG_INFINITY, NONE);
    while let Some((p, half)) = open.pop() {
        let d = deep(p);
        met = met.max(d);
        let most = d + half * 3.0_f64.sqrt();
        if met > HIT || most <= NONE {
            continue;
        }
        if half < 0.005 {
            bound = bound.max(most);
            continue;
        }
        let h = 0.5 * half;
        open.extend((0..8).map(|k| (add(p, [0, 1, 2].map(|b| if k >> b & 1 == 0 { -1.0 } else { 1.0 }), h), h)));
    }
    (met, bound.max(met))
}

fn held(j: &Job) -> bool {
    let tool = ToolGeom { radius: R, nose_radius: 0.0, flute_len: FLUTE, shank_radius: R, shank_len: 1.0, holder_radius: R, holder_len: 1.0 };
    let turn = |p: Point3| Point3::new(p.z, p.y, -p.x);
    let bar: Vec<Triangle> = if !j.bar { cube(Point3::new(0.0, -BAR, -BAR), Point3::new(LONG, BAR, BAR)).facets.to_vec() } else { cylinder(2.0 * BAR, LONG, 64).facets.iter().map(|t| Triangle::new(turn(t.a), turn(t.b), turn(t.c))).collect() };
    // The part is deep in the bar: no cut comes near it.
    let part = cube(Point3::new(20.0, -0.5, -0.5), Point3::new(28.0, 0.5, 0.5)).facets.to_vec();
    let ring = [(0.0, -BAR), (LONG, -BAR), (LONG, BAR), (0.0, BAR)].map(|(x, y)| Point2::new(x, y));
    let stock = Region::new(vec![Loop::new(ring.to_vec()).expect("loop")]).expect("region");
    let cx = VerifyContext {
        region: &stock,
        stock: Some(&stock),
        model: Some(&part),
        tool: &tool,
        cutter: Some(Cutter { corner_r: R, ..Cutter::flat(&tool) }),
        mode: Mode::Envelope,
        stock_top_z: BAR,
        clearance_z: 40.0,
        gouge_tol: TOL,
        z_tol: 1e-6,
        analytic_stock: true,
        round_bar: j.bar.then(|| RoundBar::of(&bar).expect("a bar")),
        stock_facets: Some(&bar),
        ..Default::default()
    };
    let at = |k: MoveKind, (p, q): (V, V)| {
        let [p, q] = [p, q].map(|p| Point3::new(p[0], p[1], p[2]));
        Move { axis: Some(j.axis), ..Move::new(k, p, q, (k != MoveKind::Rapid).then_some(500.0)) }
    };
    let mut moves: Vec<Move> = vec![at(MoveKind::Feed, (j.cuts[0].0, j.cuts[0].0))];
    moves.extend(j.cuts.iter().map(|c| at(MoveKind::Feed, *c)));
    moves.push(at(MoveKind::Rapid, j.rapid));
    let last = moves.len() - 1;
    verify(&Toolpath { moves, ..Toolpath::default() }, &cx).contains(&Warning::RapidInStock { at: last })
}

/// Clear rapids on a bar that `main` passes, or that have air over the side of the bar only.
#[test]
fn a_leaning_ball_leaves_its_cut_in_a_lying_bar() {
    let mut refused = Vec::new();
    for seed in BAR_CLEAR {
        let j = job(true, seed);
        let (_, bound) = depth(&j);
        assert!(bound <= NONE, "{seed}: up to {bound} mm of metal");
        if held(&j) {
            refused.push(seed);
        }
    }
    assert!(refused.is_empty(), "clear rapids that are held: {refused:?}");
}

/// Metal that a ball left beside its tip plane. `main` passes each of these.
#[test]
fn a_leaning_ball_is_held_in_the_metal_that_a_ball_left() {
    let mut missed = Vec::new();
    for (bar, seed) in [(true, 216), (true, 227), (true, 504), (false, 106), (false, 183), (false, 413)] {
        let j = job(bar, seed);
        let (met, _) = depth(&j);
        assert!(met > HIT, "{seed}: {met} mm of metal");
        if !held(&j) {
            missed.push((bar, seed));
        }
    }
    assert!(missed.is_empty(), "hits that pass: {missed:?}");
}

/// Real hits that only the tip planes of the earlier cuts hold (`Rest::tips_before`): the samples of a
/// leaning rapid do not see the flank of the tool. Without that hold 46 of 274 hits on a block pass, and
/// 6 of 277 on a bar.
#[test]
fn a_hit_that_only_the_tip_planes_hold_is_held() {
    let mut missed = Vec::new();
    for (bar, seed) in [(false, 18), (false, 115), (false, 120), (false, 524), (false, 570), (false, 573), (true, 367)] {
        let j = job(bar, seed);
        let (met, _) = depth(&j);
        assert!(met > HIT, "{seed}: {met} mm of metal");
        if !held(&j) {
            missed.push((bar, seed));
        }
    }
    assert!(missed.is_empty(), "hits that pass: {missed:?}");
}

/// One line for each job: seed, held or not, the depth that is met, the depth that is not reached.
#[test]
fn a_larger_set_is_written_when_asked() {
    use std::io::Write;
    let Ok(ask) = std::env::var("LEANING_BAR") else { return };
    let ask: Vec<&str> = ask.splitn(4, ':').collect();
    let (first, count): (u64, u64) = (ask[0].parse().expect("the first seed"), ask[1].parse().expect("a count"));
    let mut out = std::fs::File::create(ask[2]).expect("the file");
    for seed in first..first + count {
        let j = job(ask[3] == "bar", seed);
        let (met, bound) = depth(&j);
        writeln!(out, "{seed} {} {met:.4} {bound:.4} {:?} {:?}", u8::from(held(&j)), j.rapid, j.axis).expect("a line");
    }
}

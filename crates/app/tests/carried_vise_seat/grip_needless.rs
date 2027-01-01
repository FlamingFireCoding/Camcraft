//! #9489, pre-read 8281021248: right jobs that got a needless word on a small grip. Each row
//! of it goes through the real check: a cut block on its corners in a vise, a round bar that
//! lies on a wide plate or block, and round bars of a model that are small or lie.
//! Provenance: our own fixtures; the numbers are those of the pre-read.

use super::super::own_stock::own;
use super::grip_material::{mesh_from, polar_prism};
use super::grip_sources::{lying, model_stock, round_ring, turned};
use super::*;
use camcraft_app::geometry::quat_from_axis_angle;

/// The height of each stock in a vise here, mm.
const TALL: f64 = 29.0;

/// `mesh` in a vise that closes on it; `cut`: the setup before faced it with a cutter of this
/// diameter. `None`: the program refuses the job.
fn in_a_vise(mesh: &Mesh, cut: Option<f64>) -> Option<World> {
    let (world, mut h) = if cut.is_some() { bare(None, Some(AlignPreset::FlipX), RAW) } else { own(false) };
    h.execute(&world, ImportModel::from_mesh("billet", mesh.clone()));
    if cut.is_some() {
        activate(&world, &mut h, "Setup1");
    }
    h.execute(&world, SetStock::new(&world, model_stock(), Location::default()).ok()?);
    if let Some(d) = cut {
        let mut tool = catalog().into_iter().find(|(n, _)| *n == TOOL).map(|(_, t)| t)?;
        (tool.diameter, tool.shank_d) = (d, tool.shank_d.min(d));
        h.execute(&world, AddTool::new(&world, "Cutter", tool).ok()?);
        let mut p = face(TALL - 0.4);
        if let OpParams::Face { stepover, .. } = &mut p {
            *stepover = 0.6 * d;
        }
        h.execute(&world, CreateOperation::new(&world, "Top", "Cutter", SrcRef::Stock, p).ok()?);
        h.execute(&world, GenerateOperation::new(&world, "Top").ok()?);
        activate(&world, &mut h, "Setup2");
    }
    let p = vise::size("125 mm")?.half_open();
    h.execute(&world, InsertVise::new(&world, &p, cut.map(|_| "Setup2"), VisePlacement::FitStock).ok()?);
    Some(world)
}

/// What the seat check says of a small grip, in words.
fn small(world: &World) -> Vec<String> {
    seat_check::findings(world).into_iter().map(|f| f.what).filter(|w| w.contains("to hold the part")).collect()
}

/// Collects the rows with a needless word.
fn needless(out: &mut Vec<String>, case: &str, world: Option<World>) {
    let world = world.unwrap_or_else(|| panic!("{case}: refused"));
    let said = small(&world);
    println!("ROW {case}: {said:?}");
    if !said.is_empty() {
        out.push(format!("{case}: {said:?}"));
    }
}

fn on_corners(w: f64, h: f64, deg: f64) -> Mesh {
    turned(&cube(Point3::new(-0.5 * w, -0.5 * h, 0.0), Point3::new(0.5 * w, 0.5 * h, TALL)), deg, 0.0)
}

#[test]
fn a_cut_block_on_its_corners_is_no_small_grip_with_any_cutter() {
    // By hand: each corner of 90 degrees is at least 0.04 mm wide 0.02 mm behind its tip, and it
    // touches in a line. (w, h, degrees, cutter.)
    let rows = [(30.0, 16.0, 40.0, 1.0), (28.0, 16.0, 45.0, 2.0), (42.0, 26.0, 35.0, 3.0), (32.0, 20.0, 45.0, 4.0), (48.0, 36.0, 45.0, 6.0), (50.0, 16.0, 25.0, 10.0)];
    let mut wrong = Vec::new();
    for (w, h, deg, cutter) in rows {
        needless(&mut wrong, &format!("1A {w} x {h} at {deg}, cutter {cutter}"), in_a_vise(&on_corners(w, h, deg), Some(cutter)));
    }
    assert!(wrong.is_empty(), "{} wrong: {wrong:#?}", wrong.len());
}

/// A 12 x 12 in plate with its middle at X 0, Y 0 and its top at Z 0.
fn on_a_plate(j: &mut (World, History)) {
    let params = plate::preset("12 x 12 in").expect("preset").params();
    j.1.execute(&j.0, InsertPlate::new(&j.0, &params, None, PlatePlacement::At(at(-152.4, -152.4, 0.0))).expect("plate"));
}

/// A square block of `side` with its middle at X 0, Y 0 and its top at Z 0.
fn on_a_block(j: &mut (World, History), side: f64) {
    let a = Accessory::Block { length: side, width: side, height: 20.0 };
    j.1.execute(&j.0, InsertAccessory::new(&j.0, &a, None, AccessoryPlacement::At(at(0.0, 0.0, -20.0))).expect("block"));
}

/// A round bar of `d` that lies along X from `x0` over `long`, its lowest line at Z 0.
fn lay_bar(j: &mut (World, History), d: f64, x0: f64, long: f64) {
    let to = Location { pos: Point3::new(x0, 0.0, 0.5 * d), rot: quat_from_axis_angle(1, std::f64::consts::FRAC_PI_2) };
    j.1.execute(&j.0, SetStock::new(&j.0, StockShape::Cylinder { diameter: d, height: long }, to).expect("stock"));
}

/// `ring` as a bar that lies along X from `x0` over `long`, `up` over Z 0.
fn lay_model(j: &mut (World, History), ring: &[(f64, f64)], x0: f64, long: f64, up: f64) {
    let to = |q: Point3| Point3::new(x0 + (q.x + 30.0) / 60.0 * long, q.y, q.z + up);
    let mesh = lying(ring);
    mesh_from(j, "billet", Mesh::from_facets(mesh.facets.iter().map(|t| Triangle::new(to(t.a), to(t.b), to(t.c))).collect::<Vec<_>>()));
}

#[test]
fn a_round_bar_that_lies_on_a_wide_top_is_no_small_grip() {
    // By hand: each bar has more than 1.0 mm of its length on the top, and touches in a line.
    let mut wrong = Vec::new();
    for (x0, long) in [(1.0, 15.0), (145.0, 60.0)] {
        let mut j = own(false);
        lay_bar(&mut j, 10.0, x0, long);
        on_a_plate(&mut j);
        needless(&mut wrong, &format!("1B plate, bar 10 mm, {long} long from X {x0}"), Some(j.0));
    }
    for turn in [0.0, 0.5] {
        let mut j = own(false);
        lay_model(&mut j, &round_ring(25.0, 48, turn), 1.0, 15.0, 0.0);
        on_a_plate(&mut j);
        needless(&mut wrong, &format!("1B plate, model 25 mm of 48 facets turned {turn}, 15 long from X 1"), Some(j.0));
    }
    let mut j = own(false);
    lay_bar(&mut j, 10.0, 18.9, 60.0);
    on_a_block(&mut j, 40.0);
    needless(&mut wrong, "1B block of 40 mm, bar 10 mm from X 18.9", Some(j.0));
    assert!(wrong.is_empty(), "{} wrong: {wrong:#?}", wrong.len());
}

#[test]
fn a_small_round_model_in_a_vise_is_no_small_grip() {
    // 0.5: a flat is at each jaw. (d, facets, cutter; no cutter: the setup's own stock.)
    let rows = [(2.0, 12, None), (2.0, 16, None), (2.2, 12, Some(16.0)), (2.2, 16, Some(16.0)), (2.2, 24, Some(16.0)), (3.0, 12, Some(16.0)), (3.0, 12, Some(10.0))];
    let mut wrong = Vec::new();
    for (d, n, cutter) in rows {
        needless(&mut wrong, &format!("1C vise, model {d} mm of {n} facets, cutter {cutter:?}"), in_a_vise(&polar_prism(&round_ring(d, n, 0.5), 0.0, TALL), cutter));
    }
    assert!(wrong.is_empty(), "{} wrong: {wrong:#?}", wrong.len());
}

#[test]
fn a_round_model_that_lies_a_part_of_a_film_over_a_block_is_no_small_grip() {
    let mut wrong = Vec::new();
    for (d, n) in [(20.0, 64), (40.0, 90), (10.0, 48)] {
        for turn in [0.52, 0.48] {
            let mut j = own(false);
            lay_model(&mut j, &round_ring(d, n, turn), -30.0, 60.0, 0.019);
            on_a_block(&mut j, 20.0);
            needless(&mut wrong, &format!("1C block, model {d} mm of {n} facets turned {turn}, 0.019 over it"), Some(j.0));
        }
    }
    assert!(wrong.is_empty(), "{} wrong: {wrong:#?}", wrong.len());
}

#[test]
fn a_short_bar_is_no_small_grip_at_any_place_of_a_wide_top() {
    // Review 6583535179, BLOCKER: all 15 mm of the bar are on the top. It lay between two places.
    let mut wrong = Vec::new();
    for k in -7..=7 {
        let x0 = 2.0 * f64::from(k);
        let mut j = own(false);
        lay_bar(&mut j, 10.0, x0, 15.0);
        on_a_block(&mut j, 300.0);
        needless(&mut wrong, &format!("bar 10 mm, 15 long from X {x0}, top of 300"), Some(j.0));
    }
    // It reaches over the edge of a block of 80 mm by 2 mm only, and by 13 mm.
    for x0 in [38.0, 27.0, -53.0, -42.0] {
        let mut j = own(false);
        lay_bar(&mut j, 10.0, x0, 15.0);
        on_a_block(&mut j, 80.0);
        needless(&mut wrong, &format!("bar 10 mm, 15 long from X {x0}, top of 80"), Some(j.0));
    }
    assert!(wrong.is_empty(), "{} wrong: {wrong:#?}", wrong.len());
}

/// A prism of one closed surface from `outline`, whose corners go round its middle 0, `mid`.
fn of_outline(outline: &[(f64, f64)], mid: f64) -> Mesh {
    let mut ring: Vec<(f64, f64)> = outline.iter().map(|&(x, y)| ((y - mid).atan2(x).to_degrees().rem_euclid(360.0), x.hypot(y - mid))).collect();
    ring.sort_by(|a, b| a.0.total_cmp(&b.0));
    turned(&polar_prism(&ring, 0.0, TALL), 0.0, mid)
}

/// A bar of 30 x 40 mm with a rib at its front, `tall`, for each of `ribs` (from, to along X):
/// one closed surface, whose facets meet at shared corners. Its caps are strips, and no sliver.
fn ribbed(ribs: &[(f64, f64)], tall: f64) -> Mesh {
    let p = |(x, y): (f64, f64), z: f64| Point3::new(x, y, z);
    let mut front = vec![(-15.0, -20.0)];
    for &(lo, hi) in ribs {
        front.extend([(lo, -20.0), (lo, -20.0 - tall), (hi, -20.0 - tall), (hi, -20.0)]);
    }
    front.push((15.0, -20.0));
    let mut t = Vec::new();
    let mut quad = |a: Point3, b: Point3, c: Point3, d: Point3| t.extend([Triangle::new(a, b, c), Triangle::new(a, c, d)]);
    for w in front.windows(2) {
        quad(p(w[0], 0.0), p(w[1], 0.0), p(w[1], TALL), p(w[0], TALL));
        if w[1].0 > w[0].0 {
            // The caps over this step, the back, and the rib's own part of the caps.
            let (a, b, c, d) = ((w[0].0, -20.0), (w[1].0, -20.0), (w[1].0, 20.0), (w[0].0, 20.0));
            quad(p(d, 0.0), p(c, 0.0), p(b, 0.0), p(a, 0.0));
            quad(p(a, TALL), p(b, TALL), p(c, TALL), p(d, TALL));
            quad(p(c, 0.0), p(d, 0.0), p(d, TALL), p(c, TALL));
            if w[0].1 < -20.0 {
                quad(p(a, 0.0), p(b, 0.0), p(w[1], 0.0), p(w[0], 0.0));
                quad(p(w[0], TALL), p(w[1], TALL), p(b, TALL), p(a, TALL));
            }
        }
    }
    quad(p((15.0, -20.0), 0.0), p((15.0, 20.0), 0.0), p((15.0, 20.0), TALL), p((15.0, -20.0), TALL));
    quad(p((-15.0, 20.0), 0.0), p((-15.0, -20.0), 0.0), p((-15.0, -20.0), TALL), p((-15.0, 20.0), TALL));
    Mesh::from_facets(t)
}

/// `mesh` in a vise that closes on it, and both turned by `deg` about Z.
fn in_a_turned_vise(mesh: &Mesh, deg: f64) -> World {
    let ys = || mesh.facets.iter().flat_map(|t| [t.a.y, t.b.y, t.c.y]);
    let wide = ys().fold(f64::NEG_INFINITY, f64::max) - ys().fold(f64::INFINITY, f64::min);
    let p = vise::size("125 mm").expect("125 mm").half_open().with_opening(wide);
    let in_it = |deg: f64, to: VisePlacement| {
        let (world, mut h) = own(false);
        h.execute(&world, ImportModel::from_mesh("billet", turned(mesh, deg, 0.0)));
        h.execute(&world, SetStock::new(&world, model_stock(), Location::default()).expect("stock"));
        h.execute(&world, InsertVise::new(&world, &p, None, to).expect("vise"));
        world
    };
    let fit = pose(&in_it(0.0, VisePlacement::FitStock), super::super::own_stock::VISE);
    let (sin, cos) = deg.to_radians().sin_cos();
    let pos = Point3::new(fit.x * cos - fit.y * sin, fit.x * sin + fit.y * cos, fit.z);
    in_it(deg, VisePlacement::At(Location { pos, rot: quat_from_axis_angle(2, deg.to_radians()) }))
}

#[test]
fn a_thin_rib_of_one_body_is_no_scrap_at_any_turn() {
    // Review 6583535179: the rows of the finding. Ribs of 0.38 mm, 12 of them: 4.56 mm of steel
    // contact. Two lands of 0.798 and 0.45 mm: 1.248 mm. Each is over the limit of 1.0 mm. The
    // wider land is joined to the body in the columns at a turn, and the other one is not.
    let twelve: Vec<(f64, f64)> = (0..12).map(|k| -12.0 + 2.1 * f64::from(k)).map(|x| (x, x + 0.38)).collect();
    let (mut wrong, mut small_ones) = (Vec::new(), Vec::new());
    for deg in [0.0, 11.4, 30.0, 45.0, 73.0, 210.4] {
        for tall in [2.0, 6.0] {
            // No other word too: where no rib is read, the jaw is held as "off the stock".
            for (case, ribs) in [("12 ribs of 0.38", &twelve[..]), ("two lands", &[(-4.0, -3.202), (5.0, 5.45)])] {
                let all = seat_check::findings(&in_a_turned_vise(&ribbed(ribs, tall), deg));
                // The word of `main` on a tall comb that its columns read as many pieces stays.
                let of_main = ribs.len() == 12 && tall > 2.0 && deg != 0.0;
                if !all.iter().all(|f| of_main && f.level == Level::Unchecked && f.what.contains("its seat cannot be judged")) {
                    wrong.push(format!("{case}, {tall} tall, turned {deg}: {all:?}"));
                }
            }
            // Two of 0.3 mm are a small grip of 0.6 mm at each turn.
            let said = seat_check::findings(&in_a_turned_vise(&ribbed(&[(-4.0, -3.7), (5.0, 5.3)], tall), deg));
            if said.len() != 1 || said[0].level != Level::Unchecked || !said[0].what.contains("only 0.600 mm") {
                small_ones.push(format!("two ribs of 0.3, {tall} tall, turned {deg}: {said:?}"));
            }
        }
    }
    assert!(wrong.is_empty() && small_ones.is_empty(), "{wrong:#?} {small_ones:#?}");
}

#[test]
fn of_two_small_feet_of_one_top_the_best_one_counts() {
    // Review 6583535179, NIT. A pair of parallels is one top with two feet, 18.9 mm apart. By
    // hand: a stock of 20 mm has 0.55 mm on each of them in the middle, so 0.4 and 0.7 mm here.
    for dy in [0.15, -0.15] {
        let mut j = own(false);
        mesh_from(&mut j, "billet", cube(Point3::new(-20.0, -10.0, 0.0), Point3::new(20.0, 10.0, TALL)));
        let pair = Accessory::Parallels { height: 20.0, thickness: 3.0, length: 100.0, spacing: 18.9 };
        j.1.execute(&j.0, InsertAccessory::new(&j.0, &pair, None, AccessoryPlacement::At(at(0.0, dy, -20.0))).expect("pair"));
        let said = small(&j.0);
        assert!(said.len() == 1 && said[0].contains("only 0.700 mm"), "{dy}: {:?}", seat_check::findings(&j.0));
    }
}

/// An arc of `n` facets round `mid` with the radius `r`, from `from` to `to` degrees.
fn arc(mid: (f64, f64), r: f64, n: u32, from: f64, to: f64) -> Vec<(f64, f64)> {
    (0..=n).map(|k| (from + (to - from) * f64::from(k) / f64::from(n)).to_radians().sin_cos()).map(|(s, c)| (mid.0 + r * c, mid.1 + r * s)).collect()
}

/// `leg`, whose front is at Y 0, at the front jaw, a wide bar at the other jaw, and a web of 0.9 mm.
fn legged(leg: &Mesh, deep: f64) -> Mesh {
    let p = Point3::new;
    let mut all = turned(leg, 0.0, -26.86).facets.to_vec();
    all.extend(cube(p(-0.45, -26.86 + 0.5 * deep, 0.0), p(0.45, 21.0, TALL)).facets.iter().copied());
    all.extend(cube(p(-25.0, 20.0, 0.0), p(25.0, 26.86, TALL)).facets.iter().copied());
    Mesh::from_facets(all)
}

/// The limits that the decision file names, in numbers: needless words on a block on a rounded
/// corner and on a bar on a sharp edge, and legs with a rounded corner that have no word.
#[test]
#[ignore = "heavy lane:1,300 jobs at the named limits"]
fn named_limits() {
    let mut d = Dice(88);
    let (mut corners, mut edges, mut lost) = (0, [0; 2], [0; 2]);
    for _ in 0..500 {
        let (w, h, r, n, deg) = (d.mm(12.0, 60.0), d.mm(10.0, 50.0), d.mm(1.0, 4.9), d.of(&[3, 4, 5, 6, 8, 12]), d.mm(10.0, 80.0));
        let (x, y) = (0.5 * w - r, 0.5 * h - r);
        let all: Vec<_> = [(x, y, 0.0), (-x, y, 90.0), (-x, -y, 180.0), (x, -y, 270.0)].iter().flat_map(|&(x, y, a)| arc((x, y), r, n, a, a + 90.0)).collect();
        let Some(world) = in_a_vise(&turned(&of_outline(&all, 0.0), deg, 0.0), None) else { continue };
        let said = small(&world);
        if !said.is_empty() {
            corners += 1;
            println!("LIMIT corner {w:.2} x {h:.2} r {r:.2} of {n} at {deg:.1}: {said:?}");
        }
    }
    for k in 0..200 {
        // The edge at the front jaw, and the side opposite to it at the other one.
        let (edge, tall) = (if k % 2 == 0 { d.mm(30.0, 74.0) } else { d.mm(76.0, 120.0) }, d.mm(10.0, 30.0));
        let half = tall * (0.5 * edge).to_radians().tan();
        let Some(world) = in_a_vise(&of_outline(&[(0.0, 0.0), (half, tall), (-half, tall)], 0.6 * tall), None) else { continue };
        edges[k % 2] += usize::from(!small(&world).is_empty());
    }
    for k in 0..600 {
        // A flat that goes round to each side of the leg, or into a large arc at one side.
        let (flat, one) = (d.mm(0.1, 0.95), k % 2 == 1);
        let r = if one { d.mm(3.0, 20.0) } else { d.mm(0.3, 2.0) };
        let half = 0.5 * flat;
        let mut all = arc((half, r), r, 24, 270.0, if one { 300.0 } else { 359.0 });
        let (x1, y1) = all[all.len() - 1];
        if one {
            all.extend([(x1, y1 + 4.0), (-half, y1 + 4.0), (-half, 0.0)]);
        } else {
            all.extend([(x1, y1 + 4.0), (-x1, y1 + 4.0)]);
            all.extend(arc((-half, r), r, 24, 181.0, 270.0));
        }
        let Some(world) = in_a_vise(&legged(&of_outline(&all, 0.5 * y1 + 1.0), y1 + 4.0), None) else { continue };
        let all = seat_check::findings(&world);
        lost[k % 2] += usize::from(all.is_empty());
        assert!(all.iter().all(|f| f.level == Level::Unchecked), "{k}: the leg is judged: {all:?}");
        if k < 24 {
            println!("LIMIT leg, flat {flat:.3} r {r:.2}, one side {one}: {:?}", all.iter().map(|f| f.what.clone()).collect::<Vec<_>>());
        }
    }
    println!("LIMITS words: rounded corners {corners} of 500, edges under 75 degrees {} of 100, over 75 {} of 100; silent legs: {} of 300 rounded, {} of 300 with a large arc", edges[0], edges[1], lost[0], lost[1]);
    assert_eq!(edges[1], 0, "an edge of over 75 degrees");
}

/// A sum that repeats: the jobs of a seed are the same on each machine.
struct Dice(u64);

impl Dice {
    fn roll(&mut self, n: u64) -> u64 {
        self.0 = self.0.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        (self.0 >> 33) % n
    }

    fn mm(&mut self, low: f64, high: f64) -> f64 {
        low + (high - low) * self.roll(100_001) as f64 / 100_000.0
    }

    fn of<T: Copy>(&mut self, all: &[T]) -> T {
        all[self.roll(all.len() as u64) as usize]
    }
}

/// Usual sizes of bar stock, mm and inch.
const BARS: [f64; 22] =
    [3.0, 4.0, 5.0, 6.0, 8.0, 10.0, 12.0, 16.0, 20.0, 25.0, 30.0, 40.0, 50.0, 60.0, 6.35, 9.525, 12.7, 15.875, 19.05, 25.4, 38.1, 50.8];

/// One usual job: its kind, its numbers, and the world; `None`: refused. By hand, each stock has
/// over 1.0 mm of itself at each jaw or on the top, or touches there in a line: no word is right.
fn usual(d: &mut Dice) -> (&'static str, String, Option<World>) {
    let cut = (d.roll(2) == 0).then(|| d.of(&[3.0, 4.0, 6.0, 8.0, 10.0, 12.0, 16.0]));
    let size = d.of(&BARS);
    match d.roll(8) {
        0 | 1 => {
            let (w, h) = (d.mm(12.0, 70.0), d.mm(8.0, 50.0));
            let deg = if d.roll(2) == 0 { 0.0 } else { d.mm(1.0, 89.0) };
            let kind = match (deg == 0.0, cut.is_some()) {
                (true, _) => "vise, block",
                (_, false) => "vise, own block on its corners",
                _ => "vise, cut block on its corners",
            };
            (kind, format!("{w:.3} x {h:.3} at {deg:.3}, cutter {cut:?}"), in_a_vise(&on_corners(w, h, deg), cut))
        }
        2 | 3 => {
            let n = d.of(&[24, 32, 36, 48, 60, 64, 72, 90, 120, 180, 360]);
            let turn = d.mm(0.0, 1.0);
            let kind = if cut.is_some() { "vise, cut round" } else { "vise, own round" };
            (kind, format!("{size} of {n} turned {turn:.3}, cutter {cut:?}"), in_a_vise(&polar_prism(&round_ring(size, n, turn), 0.0, TALL), cut))
        }
        roll => {
            let mut j = own(false);
            let plate = roll < 6;
            let half = if plate { 152.4 } else { d.of(&[10.0, 20.0, 25.0, 40.0]) };
            // Where the stock begins: at least 2 mm of it is over the top.
            let long = d.mm(15.0, 200.0);
            let x0 = d.mm((-half - long + 2.0).max(-half - 0.5 * long), half - 2.0);
            let (what, lies) = match d.roll(4) {
                0 => {
                    let (w, h) = (d.mm(8.0, 60.0), d.mm(6.0, 40.0));
                    let p = Point3::new;
                    mesh_from(&mut j, "billet", cube(p(x0, -0.5 * w, 0.0), p(x0 + long, 0.5 * w, h)));
                    (format!("block {w:.3} x {h:.3}"), false)
                }
                1 | 2 => {
                    lay_bar(&mut j, size, x0, long);
                    (format!("bar {size}"), true)
                }
                _ => {
                    let (n, turn) = (d.of(&[24, 36, 48, 64, 90, 180]), d.mm(0.0, 1.0));
                    lay_model(&mut j, &round_ring(size, n, turn), x0, long, 0.0);
                    (format!("model {size} of {n} turned {turn:.3}"), true)
                }
            };
            if plate { on_a_plate(&mut j) } else { on_a_block(&mut j, 2.0 * half) }
            let kind = match (plate, lies) {
                (true, true) => "plate, lying bar",
                (true, false) => "plate, block",
                (false, true) => "block, lying bar",
                (false, false) => "block, block",
            };
            (kind, format!("{what}, {long:.3} long from X {x0:.3}, top of {}", 2.0 * half), Some(j.0))
        }
    }
}

fn usual_jobs(seed: u64, count: usize) {
    let mut d = Dice(seed);
    let mut kinds = std::collections::BTreeMap::<&str, [usize; 3]>::new();
    for k in 0..count {
        let (kind, numbers, world) = usual(&mut d);
        let at = kinds.entry(kind).or_default();
        at[0] += 1;
        let Some(world) = world else {
            at[1] += 1;
            continue;
        };
        let said = small(&world);
        if !said.is_empty() {
            at[2] += 1;
            println!("WRONG {seed}/{k} {kind}: {numbers}: {said:?}");
        }
    }
    for (kind, [all, refused, wrong]) in &kinds {
        println!("KIND {seed} | {kind} | {all} | {refused} | {wrong}");
    }
    let wrong: usize = kinds.values().map(|k| k[2]).sum();
    assert_eq!(wrong, 0, "needless words in {count} usual jobs");
}

/// The three classes alone, at the sizes that the usual jobs seldom have.
fn hard(d: &mut Dice) -> (&'static str, String, Option<World>) {
    let facets = [12, 13, 16, 20, 24, 36, 48, 64, 90, 180, 360];
    match d.roll(4) {
        0 => {
            let (w, h, deg, cutter) = (d.mm(14.0, 50.0), d.mm(10.0, 36.0), d.mm(15.0, 75.0), d.of(&[1.0, 2.0, 3.0, 4.0, 6.0, 10.0, 16.0]));
            ("1A", format!("{w:.3} x {h:.3} at {deg:.3}, cutter {cutter}"), in_a_vise(&on_corners(w, h, deg), Some(cutter)))
        }
        1 => {
            let (size, n, turn) = (d.mm(2.0, 4.0), d.of(&facets), d.of(&[0.0, 0.5, 0.48, 0.52, 0.2]));
            let cut = (d.roll(2) == 0).then(|| d.of(&[3.0, 6.0, 10.0, 16.0]));
            ("1C vise", format!("{size:.3} of {n} turned {turn}, cutter {cut:?}"), in_a_vise(&polar_prism(&round_ring(size, n, turn), 0.0, TALL), cut))
        }
        roll => {
            let (size, n, turn, up) = (d.mm(3.0, 60.0), d.of(&facets), d.mm(0.0, 1.0), d.mm(0.0, 0.0195));
            let (long, half) = (d.mm(3.0, 40.0), if roll == 2 { 152.4 } else { 20.0 });
            let x0 = d.mm(-half - long + 1.1, half - 1.1);
            let mut j = own(false);
            lay_model(&mut j, &round_ring(size, n, turn), x0, long, up);
            if roll == 2 { on_a_plate(&mut j) } else { on_a_block(&mut j, 40.0) }
            ("1B and 1C, lying", format!("{size:.3} of {n} turned {turn:.3}, {up:.4} over it, {long:.3} long from X {x0:.3}, top of {}", 2.0 * half), Some(j.0))
        }
    }
}

#[test]
#[ignore = "heavy lane:1,000 hard jobs"]
fn hard_jobs() {
    let mut d = Dice(55);
    let mut kinds = std::collections::BTreeMap::<&str, [usize; 3]>::new();
    for k in 0..1000 {
        let (kind, numbers, world) = hard(&mut d);
        let at = kinds.entry(kind).or_default();
        at[0] += 1;
        let Some(world) = world else {
            at[1] += 1;
            continue;
        };
        let said = small(&world);
        if !said.is_empty() {
            at[2] += 1;
            println!("WRONG hard/{k} {kind}: {numbers}: {said:?}");
        }
    }
    for (kind, [all, refused, wrong]) in &kinds {
        println!("KIND hard | {kind} | {all} | {refused} | {wrong}");
    }
    assert_eq!(kinds.values().map(|k| k[2]).sum::<usize>(), 0, "needless words");
}

/// Real small grips: each has one word with its own length, the numbers of the job.
#[test]
#[ignore = "heavy lane:1,000 small grips"]
fn small_grips_keep_their_word() {
    let p = Point3::new;
    let (mut d, mut wrong, mut refused) = (Dice(66), 0, 0);
    for k in 0..1000 {
        let (wide, x) = (d.mm(0.3, 0.97), d.mm(-20.0, 20.0));
        let (numbers, world) = if d.roll(2) == 0 {
            // A leg at one jaw, with a wide body close behind it or none. 3 mm: a cell of 0.1875.
            let cut = (d.roll(2) == 0).then_some(3.0);
            let back = d.of(&[0.05, 0.3, 2.0, 40.0]);
            let mut all = cube(p(-25.0, 20.0, 0.0), p(25.0, 26.86, TALL)).facets.to_vec();
            all.extend(cube(p(x, -26.86, 0.0), p(x + wide, 21.0, TALL)).facets.iter().copied());
            if back < 40.0 {
                all.extend(cube(p(-24.0, -26.86 + back, 0.0), p(24.0, 21.0, TALL)).facets.iter().copied());
            }
            let mesh = turned(&Mesh::from_facets(all), if d.roll(2) == 0 { 0.0 } else { 180.0 }, 0.0);
            (format!("leg {wide:.3} at {x:.3}, body {back} behind, cutter {cut:?}"), in_a_vise(&mesh, cut))
        } else {
            // A rib under a wide body, on the plate or on a block; `over`: its end on the top.
            let (long, high) = (d.mm(1.5, 30.0), d.of(&[0.06, 0.3, 3.0]));
            let plate = d.roll(2) == 0;
            let mut j = own(false);
            let x = if plate { x * 7.0 } else { 0.4 * x };
            let rib = if d.roll(2) == 0 { (p(x, -0.5 * long, 0.0), p(x + wide, 0.5 * long, high + 1.0)) } else { (p(x, 0.0, 0.0), p(x + long, wide, high + 1.0)) };
            let all = [rib, (p(x - 9.0, -12.0, high), p(x + 31.0, 12.0, high + 6.0))].iter().flat_map(|(a, b)| cube(*a, *b).facets.to_vec()).collect::<Vec<_>>();
            mesh_from(&mut j, "billet", Mesh::from_facets(all));
            if plate { on_a_plate(&mut j) } else { on_a_block(&mut j, 40.0) }
            (format!("rib {wide:.3} x {long:.3} at {x:.3}, body {high} over, plate {plate}"), Some(j.0))
        };
        let Some(world) = world else {
            refused += 1;
            continue;
        };
        let said = small(&world);
        let length = |w: &String| w.split("only ").nth(1).and_then(|w| w.split(' ').next()).and_then(|n| n.parse::<f64>().ok());
        if said.len() != 1 || length(&said[0]).is_none_or(|n| (n - wide).abs() > 0.0021) {
            wrong += 1;
            println!("LOST {k}: {numbers}: {said:?} of {:?}", seat_check::findings(&world).iter().map(|f| f.what.clone()).collect::<Vec<_>>());
        }
    }
    println!("SMALL 1000 jobs, {refused} refused, {wrong} wrong");
    assert_eq!(wrong, 0);
}

/// Legs with a bevel at each side, and thin round legs: how many have no word. At head
/// 2911440001 these were 52 and 0, and the repair of the needless words takes no word away.
#[test]
#[ignore = "heavy lane:800 bevelled and round legs"]
fn bevelled_and_round_legs() {
    let p = Point3::new;
    let mut d = Dice(77);
    let mut silent = [0; 2];
    for k in 0..800 {
        let round = k % 4 == 0;
        let (ring, body, from, numbers) = if round {
            let (size, n) = (d.mm(0.3, 0.95), d.of(&[12, 24, 64]));
            let turn = d.of(&[0.0, 0.5, 0.2]);
            (round_ring(size, n, turn), 0.9 * size, 0.6 * size, format!("round {size:.3} of {n} turned {turn}"))
        } else {
            let (flat, lean, go) = (d.mm(0.63, 0.93), d.mm(5.0, 80.0), d.mm(0.1, 0.8));
            let deep = go * lean.to_radians().tan();
            let (half, mid) = (0.5 * flat + go, deep + 0.3);
            let corners = [(0.5 * flat, 0.0), (half, deep), (half, deep + 0.6), (-half, deep + 0.6), (-half, deep), (-0.5 * flat, 0.0)];
            let mut ring: Vec<(f64, f64)> = corners.iter().map(|&(x, y): &(f64, f64)| ((y - mid).atan2(x).to_degrees().rem_euclid(360.0), x.hypot(y - mid))).collect();
            ring.sort_by(|a, b| a.0.total_cmp(&b.0));
            (ring, 2.0 * half - 0.02, deep + 0.3, format!("flat {flat:.3} bevels {lean:.1} over {go:.3}"))
        };
        // Its lowest point is at the front jaw.
        let leg = polar_prism(&ring, 0.0, TALL);
        let low = leg.facets.iter().flat_map(|t| [t.a, t.b, t.c]).map(|q| q.y).fold(f64::INFINITY, f64::min);
        let mut all = turned(&leg, 0.0, -26.86 - low).facets.to_vec();
        all.extend(cube(p(-0.5 * body, -26.86 + from, 0.0), p(0.5 * body, 21.0, TALL)).facets.iter().copied());
        all.extend(cube(p(-25.0, 20.0, 0.0), p(25.0, 26.86, TALL)).facets.iter().copied());
        let Some(world) = in_a_vise(&Mesh::from_facets(all), None) else { continue };
        if seat_check::findings(&world).is_empty() {
            silent[usize::from(round)] += 1;
            println!("SILENT {k}: {numbers}");
        }
    }
    println!("LEGS silent: {} of 600 bevelled, {} of 200 round", silent[0], silent[1]);
    assert!(silent[0] <= 52 && silent[1] == 0, "{silent:?}");
}

#[test]
#[ignore = "heavy lane:500 of the 2,000 usual jobs"]
fn usual_jobs_1() {
    usual_jobs(11, 500);
}

#[test]
#[ignore = "heavy lane:500 of the 2,000 usual jobs"]
fn usual_jobs_2() {
    usual_jobs(22, 500);
}

#[test]
#[ignore = "heavy lane:500 of the 2,000 usual jobs"]
fn usual_jobs_3() {
    usual_jobs(33, 500);
}

#[test]
#[ignore = "heavy lane:500 of the 2,000 usual jobs"]
fn usual_jobs_4() {
    usual_jobs(44, 500);
}

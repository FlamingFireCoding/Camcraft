//! #9505: how long the seat check takes on large meshes. Ignored: run it alone with
//! `--ignored --nocapture --test-threads=1`. It prints the time and the findings of each
//! job, so that two builds can be compared job by job: a change for speed changes no
//! finding.
//! Provenance: our own fixtures; the classes are those of the reviews of #9489.

use std::time::Instant;

use super::super::own_stock::{Job, own};
use super::super::own_moved::put;
use super::grip_sources::{model_stock, turned};
use super::*;
use camcraft_app::geometry::quat_from_axis_angle;

/// A closed prism over `ring` (counter-clockwise, all of it seen from `(0, 0)`) from `z0`
/// to `z1` with about `facets` facets: each edge of the ring in the same number of parts,
/// of uneven length, and the corners between two levels at uneven heights.
fn dense(ring: &[(f64, f64)], z0: f64, z1: f64, facets: usize) -> Mesh {
    let mut seed = 0x9505_u64;
    let mut roll = move || {
        seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        (seed >> 11) as f64 / (1u64 << 53) as f64 - 0.5
    };
    let parts = (400 / ring.len()).min(facets / (8 * ring.len())).max(1);
    let mut around = Vec::new();
    for (k, &a) in ring.iter().enumerate() {
        let b = ring[(k + 1) % ring.len()];
        for i in 0..parts {
            let t = (i as f64 + if i == 0 { 0.0 } else { 0.7 * roll() }) / parts as f64;
            around.push((a.0 + t * (b.0 - a.0), a.1 + t * (b.1 - a.1)));
        }
    }
    let n = around.len();
    let levels = (facets / (2 * n)).max(1);
    let high = (z1 - z0) / levels as f64;
    let rows: Vec<Vec<Point3>> = (0..=levels)
        .map(|l| {
            around
                .iter()
                .map(|p| {
                    let uneven = if l == 0 || l == levels { 0.0 } else { 0.7 * roll() };
                    Point3::new(p.0, p.1, z0 + (l as f64 + uneven) * high)
                })
                .collect()
        })
        .collect();
    let mut all = Vec::new();
    for pair in rows.windows(2) {
        for k in 0..n {
            let j = (k + 1) % n;
            all.extend([Triangle::new(pair[0][k], pair[0][j], pair[1][j]), Triangle::new(pair[0][k], pair[1][j], pair[1][k])]);
        }
    }
    let (low, top) = (Point3::new(0.0, 0.0, z0), Point3::new(0.0, 0.0, z1));
    for k in 0..n {
        let j = (k + 1) % n;
        all.extend([Triangle::new(low, rows[0][j], rows[0][k]), Triangle::new(top, rows[levels][k], rows[levels][j])]);
    }
    Mesh::from_facets(all)
}

/// A bar of 30 x 40 mm with a rib of `wide` x `tall` in the middle of its front.
fn ribbed(wide: f64, tall: f64) -> Vec<(f64, f64)> {
    let w = 0.5 * wide;
    vec![(-15.0, -20.0), (-w, -20.0), (-w, -20.0 - tall), (w, -20.0 - tall), (w, -20.0), (15.0, -20.0), (15.0, 20.0), (-15.0, 20.0)]
}

fn round(r: f64, n: u32) -> Vec<(f64, f64)> {
    (0..n)
        .map(|k| {
            let (sin, cos) = (std::f64::consts::TAU * f64::from(k) / f64::from(n)).sin_cos();
            (r * cos, r * sin)
        })
        .collect()
}

fn billet(j: &mut Job, mesh: Mesh) {
    j.1.execute(&j.0, ImportModel::from_mesh("billet", mesh));
    j.1.execute(&j.0, SetStock::new(&j.0, model_stock(), Location::default()).expect("stock"));
}

fn fresh() -> Job {
    (new_world(), History::default())
}

/// `mesh` in a vise that is closed on all of it, turned by `deg`.
fn in_a_vise(mesh: &Mesh, deg: f64) -> Job {
    let ys = || mesh.facets.iter().flat_map(|t| [t.a.y, t.b.y, t.c.y]);
    let (front, back) = (ys().fold(f64::INFINITY, f64::min), ys().fold(f64::NEG_INFINITY, f64::max));
    let mut j = fresh();
    let part = cube(Point3::new(-3.0, -3.0, 4.0), Point3::new(3.0, 3.0, 25.0));
    j.1.execute(&j.0, ImportModel::from_mesh("part", turned(&part, deg, 0.0)));
    billet(&mut j, turned(mesh, deg, 0.0));
    let p = vise::size("125 mm").expect("125 mm").half_open().with_opening(back - front);
    let (sin, cos) = deg.to_radians().sin_cos();
    let to = Location { pos: Point3::new(-back * sin, back * cos, 0.0), rot: quat_from_axis_angle(2, deg.to_radians()) };
    j.1.execute(&j.0, InsertVise::new(&j.0, &p, None, VisePlacement::At(to)).expect("vise"));
    j
}

/// A round bar of 38 mm with its foot at `foot`, in a chuck at 0.
fn in_a_chuck(facets: usize, foot: f64) -> Job {
    let mut j = fresh();
    billet(&mut j, dense(&round(19.0, 90), foot, foot + 40.0, facets));
    let Some(Accessory::ThreeJawChuck(c)) = Accessory::default_of("three_jaw_chuck") else { panic!("chuck") };
    let a = Accessory::ThreeJawChuck(c.gripping(38.0));
    put(&mut j, &a, at(0.0, 0.0, 0.0));
    j
}

/// A bar over `ring`, laid along X on the top of a 1-2-3 block.
fn on_a_block(ring: &[(f64, f64)], facets: usize) -> Job {
    let up = dense(ring, -30.0, 30.0, facets);
    let low = up.facets.iter().flat_map(|t| [t.a, t.b, t.c]).map(|q| q.y).fold(f64::INFINITY, f64::min);
    let to = |q: Point3| Point3::new(q.z, q.x, q.y - low);
    let mut j = own(false);
    billet(&mut j, Mesh::from_facets(up.facets.iter().map(|t| Triangle::new(to(t.a), to(t.b), to(t.c))).collect::<Vec<_>>()));
    put(&mut j, &Accessory::Block { length: 76.2, width: 50.8, height: 25.4 }, at(0.0, 0.0, -25.4));
    j
}

/// `mesh`, turned by `deg`, on the top of a steel block of 120 x 20 mm at Z 0.
fn on_a_narrow_block(mesh: &Mesh, deg: f64) -> Job {
    let mut j = own(false);
    billet(&mut j, turned(mesh, deg, 0.0));
    put(&mut j, &Accessory::Block { length: 120.0, width: 20.0, height: 20.0 }, at(0.0, 0.0, -20.0));
    j
}

/// Six ribs of 0.6 x 28.1 mm, 0.76 mm apart and 0.3 mm high, under a wide block.
fn comb() -> Mesh {
    let p = Point3::new;
    let mut all = cube(p(-14.05, -8.0, 0.25), p(14.05, 8.0, 10.0)).facets.to_vec();
    for k in 0..6 {
        let y = -3.7 + 1.36 * f64::from(k);
        all.extend(cube(p(-14.05, y, 0.0), p(14.05, y + 0.6, 0.3)).facets.iter().copied());
    }
    Mesh::from_facets(all)
}

/// A bar of 8.07 mm with 90 facets, 30.4 mm long, that lies along X.
fn lying_bar() -> Mesh {
    let up = dense(&round(4.035, 90), -15.2, 15.2, 180);
    let low = up.facets.iter().flat_map(|t| [t.a, t.b, t.c]).map(|q| q.y).fold(f64::INFINITY, f64::min);
    let to = |q: Point3| Point3::new(q.z, q.x, q.y - low);
    Mesh::from_facets(up.facets.iter().map(|t| Triangle::new(to(t.a), to(t.b), to(t.c))).collect::<Vec<_>>())
}

fn timed(name: &str, j: Job) {
    let start = Instant::now();
    let found = seat_check::findings(&j.0);
    let seconds = start.elapsed().as_secs_f64();
    println!("TIME {name}: {seconds:.2} s");
    let said: Vec<String> = found.iter().map(|f| format!("{:?}|{}|{}|{}", f.level, f.kind, f.fixture, f.what)).collect();
    println!("SAID {name}: {said:?}");
}

#[test]
#[ignore = "times large meshes; run it alone"]
fn the_time_of_the_seat_check_on_large_meshes() {
    let tall = 29.0;
    for facets in [2_000, 8_000, 20_000, 200_000] {
        timed(&format!("vise rib 0.8, {facets}"), in_a_vise(&dense(&ribbed(0.8, 3.0), 0.0, tall, facets), 0.0));
    }
    timed("vise stem 0.5, 200000", in_a_vise(&dense(&ribbed(0.5, 10.0), 0.0, tall, 200_000), 0.0));
    timed("vise land 5, 200000", in_a_vise(&dense(&ribbed(5.0, 3.0), 0.0, tall, 200_000), 0.0));
    timed("vise round, 200000", in_a_vise(&dense(&round(19.0, 90), 0.0, tall, 200_000), 0.0));
    timed("vise rib turned 30, 20000", in_a_vise(&dense(&ribbed(0.8, 3.0), 0.0, tall, 20_000), 30.0));
    timed("chuck bar full, 200000", in_a_chuck(200_000, 0.0));
    timed("chuck bar 0.5 in, 200000", in_a_chuck(200_000, 29.5));
    timed("block round, 2000", on_a_block(&round(10.0, 48), 2_000));
    timed("block round, 200000", on_a_block(&round(10.0, 48), 200_000));
    // The two slow jobs of the random comparison of #10527 (seeds 9303 and 20084).
    timed("block comb turned 23.6", on_a_narrow_block(&comb(), 23.6));
    timed("block lying bar turned 47", on_a_narrow_block(&lying_bar(), 47.0));
    timed("block bar, 200000", on_a_block(&[(-15.0, -5.0), (15.0, -5.0), (15.0, 5.0), (-15.0, 5.0)], 200_000));
}

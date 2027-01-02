//! #9505: the grip is read at the face of the steel. The height of the stock in the
//! jaws, the flat of a bevelled or rounded leg, a collar in a chuck, and a thin
//! contact across a top whose two shadows are wide. Each row has a silent twin.
//! Provenance: our own fixtures; the rows are those of the issue.

use super::super::own_moved::put as put_own;
use super::super::own_stock::{Job, VISE, own, stock};
use super::grip_material::{mesh_from, mesh_stock, placed_block, polar_prism};
use super::grip_sources::{model_stock, turned};
use super::*;
use camcraft_app::vise_grip;

/// One warning on `fixture` with `words`, and no hold.
fn one(j: &Job, fixture: &str, words: &str, case: &str) {
    let all = seat_check::findings(&j.0);
    let said = of(&j.0, Level::Unchecked);
    assert!(said.len() == 1 && said[0].fixture == fixture && said[0].what.contains(words), "{case}: {words}: {all:?}");
    assert!(of(&j.0, Level::Hold).is_empty(), "{case}: {all:?}");
}

fn silent(j: &Job, case: &str) {
    let all = seat_check::findings(&j.0);
    assert!(all.is_empty(), "{case}: {all:?}");
}

/// The block in the 125 mm vise on a pair, `high` of its height between the jaws.
fn high_on_a_pair(high: f64) -> Job {
    let p = vise::size("125 mm").expect("125 mm").half_open().with_opening(53.72);
    let reach = vise_grip::jaw_reach(&p);
    let mut j = own(false);
    let floor = high - reach;
    j.1.execute(&j.0, InsertVise::new(&j.0, &p, None, VisePlacement::At(at(0.0, 26.86, floor))).expect("vise"));
    let pair = Accessory::Parallels { height: -floor, thickness: 3.175, length: 152.4, spacing: 40.0 };
    put_own(&mut j, &pair, at(0.0, 0.0, floor));
    j
}

#[test]
fn the_jaws_hold_a_sliver_of_the_height() {
    for high in [0.05, 0.5] {
        one(&high_on_a_pair(high), VISE, &format!("only {high:.3} mm"), &format!("{high} of the height"));
    }
    silent(&high_on_a_pair(10.0), "10 mm of the height");
}

/// A wide bar at the back jaw, and at the front one a leg of 1.6 mm whose tip goes
/// back as `side` says: the distance back at `past` mm beside the flat of `flat` mm.
fn tipped(flat: f64, side: &[(f64, f64)]) -> Job {
    let p = Point3::new;
    let front = -26.86;
    let half = 0.5 * flat;
    let mut ring: Vec<(f64, f64)> = side.iter().map(|&(past, back)| (half + past, front + back)).collect();
    ring.insert(0, (half, front));
    let left: Vec<(f64, f64)> = ring.iter().rev().map(|&(x, y)| (-x, y)).collect();
    ring.extend(left);
    let mut all = cube(p(-25.0, 20.0, 0.0), p(25.0, 26.86, 29.0)).facets.to_vec();
    all.extend(extruded(&ring).facets.iter().copied());
    let deep = ring.iter().map(|q| q.1).fold(front, f64::max);
    let wide = ring.iter().map(|q| q.0).fold(0.0, f64::max);
    all.extend(cube(p(-0.8 * wide, deep - 0.05, 0.0), p(0.8 * wide, 21.0, 29.0)).facets.iter().copied());
    let mut j = own(false);
    let v = vise::size("125 mm").expect("125 mm").half_open().with_opening(53.72);
    mesh_from(&mut j, "leg", Mesh::from_facets(all));
    j.1.execute(&j.0, InsertVise::new(&j.0, &v, None, VisePlacement::At(at(0.0, 26.86, 0.0))).expect("vise"));
    j
}

/// One warning on the vise, with a length from `low` to `high`.
fn between(j: &Job, low: f64, high: f64, case: &str) {
    let all = seat_check::findings(&j.0);
    let said = all.first().map_or("", |f| &f.what);
    let length: f64 = said.split_whitespace().nth(1).and_then(|w| w.parse().ok()).unwrap_or(-1.0);
    assert!(all.len() == 1 && all[0].fixture == VISE && all[0].level == Level::Unchecked && length >= low && length <= high, "{case}: {low} to {high}: {all:?}");
}

#[test]
fn a_bevel_says_a_length_near_its_flat() {
    // Where the film of main has a word, that word stays: it is longer by the bevels.
    for (flat, lean) in [(0.1, 30.0_f64), (0.3, 10.0), (0.7, 5.0)] {
        let side = [(0.8, 0.8 * lean.to_radians().tan())];
        let film = flat + 0.04 / lean.to_radians().tan();
        between(&tipped(flat, &side), flat - 0.001, film.min(1.0) + 0.001, &format!("{flat} at {lean}"));
    }
    silent(&tipped(1.1, &[(0.8, 0.8 * 10.0_f64.to_radians().tan())]), "a flat of 1.1 mm");
}

/// A corner of `r` mm after the flat, and a short side.
fn rounded(r: f64) -> Vec<(f64, f64)> {
    let mut side: Vec<(f64, f64)> = (1..=12).map(|k| (7.5 * f64::from(k)).to_radians().sin_cos()).map(|(s, c)| (r * s, r * (1.0 - c))).collect();
    side.push((r, r + 0.3));
    side
}

#[test]
fn a_rounded_leg_has_a_word() {
    for (flat, r) in [(0.3, 0.5), (0.6, 0.75), (0.9, 0.3)] {
        between(&tipped(flat, &rounded(r)), flat - 0.11, 1.0, &format!("{flat} with {r}"));
    }
    silent(&tipped(1.2, &rounded(0.5)), "a flat of 1.2 mm");
}

#[test]
fn a_flat_a_little_over_1_mm_with_round_corners_is_silent() {
    // The random comparison of #10527: such a flat was said as 0.97 to 0.995 mm.
    for flat in [1.02, 1.05] {
        silent(&tipped(flat, &rounded(0.14)), &format!("a flat of {flat} mm"));
    }
    between(&tipped(0.99, &rounded(0.14)), 0.85, 1.0, "a flat of 0.99 mm");
}

/// A leg whose front goes through `front` (x, and how far back of the jaw), with flanks
/// of 45 degrees from its ends to a wide body.
fn fronted(front: &[(f64, f64)]) -> Job {
    let p = Point3::new;
    let at = -26.86;
    let mut all = cube(p(-25.0, 20.0, 0.0), p(25.0, 26.86, 29.0)).facets.to_vec();
    let (first, last) = (front[0], front[front.len() - 1]);
    let mut line = vec![(first.0 - (1.4 - first.1), 1.4)];
    line.extend_from_slice(front);
    line.push((last.0 + (1.4 - last.1), 1.4));
    for w in line.windows(2).filter(|w| w[1].0 - w[0].0 > 1e-9) {
        let ring = [(w[0].0, at + w[0].1), (w[1].0, at + w[1].1), (w[1].0, at + 1.6), (w[0].0, at + 1.6)];
        all.extend(extruded(&ring).facets.iter().copied());
    }
    all.extend(cube(p(-4.0, at + 1.5, 0.0), p(4.0, 21.0, 29.0)).facets.iter().copied());
    let mut j = own(false);
    let v = vise::size("125 mm").expect("125 mm").half_open().with_opening(53.72);
    mesh_from(&mut j, "leg", Mesh::from_facets(all));
    j.1.execute(&j.0, InsertVise::new(&j.0, &v, None, VisePlacement::At(at_the_back())).expect("vise"));
    j
}

fn at_the_back() -> Location {
    at(0.0, 26.86, 0.0)
}

// The four classes of the early read of #9505: main says each, and it stays.

#[test]
fn a_flat_that_is_a_hair_out_of_true_keeps_its_word() {
    let tilted = [(-0.25, 0.0), (0.25, 0.000_44)];
    between(&fronted(&tilted), 0.5, 0.56, "A1, tilted 0.05 degrees");
}

#[test]
fn a_flat_with_a_proud_lip_keeps_its_word() {
    let lip = [(-0.25, 0.0), (-0.23, 0.0), (-0.23, 0.001), (0.25, 0.001)];
    between(&fronted(&lip), 0.5, 0.56, "A2, a proud lip");
}

#[test]
fn a_hollow_flat_keeps_its_word() {
    let hollow: Vec<(f64, f64)> = (0..=10).map(|k| f64::from(k) / 5.0 - 1.0).map(|t| (0.25 * t, 0.001 * (1.0 - t * t))).collect();
    between(&fronted(&hollow), 0.5, 0.56, "A3, a hollow flat");
}

#[test]
fn a_flat_with_an_edge_break_keeps_its_word() {
    let (dx, dy) = (0.0026 / 10.0_f64.to_radians().tan(), 0.0026);
    let broken = [(-0.1 - dx, dy), (-0.1, 0.0), (0.1, 0.0), (0.1 + dx, dy)];
    between(&fronted(&broken), 0.2, 0.3, "A4, an edge break");
}

/// The body of revolution of the closed outline `profile` of (radius, height), which
/// goes round with its stock on the left; 90 sides.
fn turned_ring(profile: &[(f64, f64)]) -> Vec<Triangle> {
    let round: Vec<(f64, f64)> = (0..90).map(|k| (std::f64::consts::TAU * f64::from(k) / 90.0).sin_cos()).map(|(s, c)| (c, s)).collect();
    swept_ring(profile, &round)
}

/// [`turned_ring`] with the corners `sides`, once round to the left: each radius of the
/// outline is that many of them.
fn swept_ring(profile: &[(f64, f64)], sides: &[(f64, f64)]) -> Vec<Triangle> {
    let n = sides.len();
    let at = |p: (f64, f64), k: usize| {
        let (x, y) = sides[k % n];
        Point3::new(p.0 * x, p.0 * y, p.1)
    };
    let mut all = Vec::new();
    for (i, &p) in profile.iter().enumerate() {
        let q = profile[(i + 1) % profile.len()];
        for k in 0..n {
            let (a, b, c, d) = (at(p, k), at(p, k + 1), at(q, k + 1), at(q, k));
            // On the axis an edge of the outline is one point: its triangle is left out.
            if p.0 > 0.0 {
                all.push(Triangle::new(a, b, c));
            }
            if q.0 > 0.0 {
                all.push(Triangle::new(a, c, d));
            }
        }
    }
    all
}

#[test]
fn a_thin_sleeve_in_a_chuck_keeps_its_word() {
    // B1 of the early read: a wall of 0.02 mm, a lip of 0.2 mm on a sleeve of 0.7 mm.
    let mut j = own(false);
    // A floor under the jaws joins the wall to one piece.
    let all = turned_ring(&[(0.0, 78.0), (18.99, 78.0), (18.99, 80.0), (19.0, 80.0), (19.0, 80.2), (18.98, 80.2), (18.98, 78.8), (0.0, 78.8)]);
    j.1.execute(&j.0, ImportModel::from_mesh("billet", Mesh::from_facets(all)));
    j.1.execute(&j.0, SetStock::new(&j.0, model_stock(), Location::default()).expect("stock"));
    let Some(Accessory::ThreeJawChuck(c)) = Accessory::default_of("three_jaw_chuck") else { panic!("chuck") };
    let a = Accessory::ThreeJawChuck(c.gripping(38.0));
    let cmd = InsertAccessory::new(&j.0, &a, None, AccessoryPlacement::At(at(0.0, 0.0, 79.5))).expect("chuck");
    let name = cmd.name().to_owned();
    j.1.execute(&j.0, cmd);
    let all = seat_check::findings(&j.0);
    assert!(all.iter().any(|f| f.fixture == name && f.level == Level::Unchecked && f.what.contains("too small")), "{all:?}");
}

#[test]
fn a_thin_square_sleeve_in_a_four_jaw_chuck_says_its_length() {
    // B1a of the delta read: flat walls over all of each jaw, and a lip of 0.2 mm.
    let mut j = own(false);
    let profile = [(0.0, 78.0), (18.99, 78.0), (18.99, 80.0), (19.0, 80.0), (19.0, 80.2), (18.98, 80.2), (18.98, 78.8), (0.0, 78.8)];
    let all = swept_ring(&profile, &[(1.0, 1.0), (-1.0, 1.0), (-1.0, -1.0), (1.0, -1.0)]);
    j.1.execute(&j.0, ImportModel::from_mesh("billet", Mesh::from_facets(all)));
    j.1.execute(&j.0, SetStock::new(&j.0, model_stock(), Location::default()).expect("stock"));
    let Some(Accessory::FourJawChuck(c)) = Accessory::default_of("four_jaw_chuck") else { panic!("chuck") };
    let a = Accessory::FourJawChuck(c.gripping(38.0));
    let cmd = InsertAccessory::new(&j.0, &a, None, AccessoryPlacement::At(at(0.0, 0.0, 79.5))).expect("chuck");
    let name = cmd.name().to_owned();
    j.1.execute(&j.0, cmd);
    let all = seat_check::findings(&j.0);
    assert!(all.iter().any(|f| f.fixture == name && f.level == Level::Unchecked && f.what.contains("only 0.700 mm")), "{all:?}");
}

/// A bar of 38 mm in a chuck: a collar of 0.5 mm at the end of the jaws, and the
/// shank before it `less` mm thinner.
fn collar(less: f64) -> (Job, String) {
    let mut j = own(false);
    let bands = [(19.0 - less, 70.0, 89.0), (19.0, 89.0, 89.5)];
    let mut all = Vec::new();
    for (r, z0, z1) in bands {
        let ring: Vec<(f64, f64)> = (0..90).map(|k| (4.0 * f64::from(k), r)).collect();
        all.extend(polar_prism(&ring, z0, z1).facets.iter().copied());
    }
    j.1.execute(&j.0, ImportModel::from_mesh("billet", Mesh::from_facets(all)));
    j.1.execute(&j.0, SetStock::new(&j.0, model_stock(), Location::default()).expect("stock"));
    let Some(Accessory::ThreeJawChuck(c)) = Accessory::default_of("three_jaw_chuck") else { panic!("chuck") };
    let a = Accessory::ThreeJawChuck(c.gripping(38.0));
    let cmd = InsertAccessory::new(&j.0, &a, None, AccessoryPlacement::At(at(0.0, 0.0, 79.5))).expect("chuck");
    let name = cmd.name().to_owned();
    j.1.execute(&j.0, cmd);
    (j, name)
}

#[test]
fn a_chuck_counts_no_shank_behind_the_face() {
    for less in [0.05, 0.15] {
        let (j, name) = collar(less);
        one(&j, &name, "only 0.500 mm", &format!("a shank {less} thinner"));
    }
    silent(&collar(0.0).0, "one diameter");
}

#[test]
fn a_tube_corner_says_the_wall() {
    let p = Point3::new;
    for (wall, words) in [(0.5, Some("only 0.500 mm")), (3.0, None)] {
        let mut j = own(false);
        mesh_stock(&mut j, "tube", &[
            (p(30.0 - wall, -24.0, 0.0), p(30.0, 24.0, 29.0)),
            (p(-30.0, -24.0, 0.0), p(-30.0 + wall, 24.0, 29.0)),
            (p(-30.0, 24.0 - wall, 0.0), p(30.0, 24.0, 29.0)),
            (p(-30.0, -24.0, 0.0), p(30.0, -24.0 + wall, 29.0)),
        ]);
        let name = placed_block(&mut j, at(20.0, 14.0, -20.0));
        match words {
            Some(w) => one(&j, &name, w, "the corner of a tube"),
            None => silent(&j, "a thick tube"),
        }
    }
}

#[test]
fn a_corner_of_two_walls_under_a_round_of_1_mm_says_the_wall() {
    // The corner is more than 1.0 mm across to all sides, and no round of 1.0 mm fits in it.
    let p = Point3::new;
    for (wall, words) in [(0.75, "only 0.750 mm"), (0.8, "only 0.800 mm")] {
        let mut j = own(false);
        mesh_stock(&mut j, "tube", &[
            (p(30.0 - wall, -24.0, 0.0), p(30.0, 24.0, 29.0)),
            (p(-30.0, -24.0, 0.0), p(-30.0 + wall, 24.0, 29.0)),
            (p(-30.0, 24.0 - wall, 0.0), p(30.0, 24.0, 29.0)),
            (p(-30.0, -24.0, 0.0), p(30.0, -24.0 + wall, 29.0)),
        ]);
        let name = placed_block(&mut j, at(20.0, 14.0, -20.0));
        one(&j, &name, words, "the corner of a tube");
    }
}

#[test]
fn a_square_post_of_1_05_mm_is_silent() {
    let p = Point3::new;
    let mut j = own(false);
    mesh_stock(&mut j, "post", &[(p(-0.525, -0.525, 0.0), p(0.525, 0.525, 29.0))]);
    placed_block(&mut j, at(0.0, 0.0, -20.0));
    silent(&j, "a square post of 1.05 mm");
}

#[test]
fn a_bar_at_45_degrees_says_its_width() {
    let p = Point3::new;
    for (wide, words) in [(0.8, Some("only 0.800 mm")), (3.0, None)] {
        let mut j = own(false);
        let bar = cube(p(-30.0, -0.5 * wide, 0.0), p(30.0, 0.5 * wide, 29.0));
        mesh_from(&mut j, "bar", turned(&bar, 45.0, 0.0));
        let name = placed_block(&mut j, at(-10.0, -10.0, -20.0));
        match words {
            Some(w) => one(&j, &name, w, "a bar at 45 degrees"),
            None => silent(&j, "a wide bar"),
        }
    }
}

#[test]
fn a_round_stock_upright_in_the_jaws_is_silent_at_any_height() {
    let mut j = own(false);
    stock(&mut j, StockShape::Cylinder { diameter: 20.0, height: 29.0 }, 0.0);
    super::super::own_stock::hold(&mut j, false);
    silent(&j, "a round of 20 mm");
}

/// A closed prism of the height 29 mm over the convex `ring`.
pub(super) fn extruded(ring: &[(f64, f64)]) -> Mesh {
    let n = ring.len();
    let turn: f64 = (0..n).map(|k| ring[k].0 * ring[(k + 1) % n].1 - ring[(k + 1) % n].0 * ring[k].1).sum();
    let mut ring = ring.to_vec();
    if turn < 0.0 {
        ring.reverse();
    }
    let at = |k: usize, z: f64| Point3::new(ring[k % n].0, ring[k % n].1, z);
    let mut all = Vec::new();
    for k in 0..n {
        all.push(Triangle::new(at(k, 0.0), at(k + 1, 0.0), at(k + 1, 29.0)));
        all.push(Triangle::new(at(k, 0.0), at(k + 1, 29.0), at(k, 29.0)));
    }
    for k in 1..n - 1 {
        all.push(Triangle::new(at(0, 0.0), at(k + 1, 0.0), at(k, 0.0)));
        all.push(Triangle::new(at(0, 29.0), at(k, 29.0), at(k + 1, 29.0)));
    }
    Mesh::from_facets(all)
}

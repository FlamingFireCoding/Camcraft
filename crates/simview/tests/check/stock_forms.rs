//! A stock of any form: a round bar along X or Y and a closed mesh are read plane by plane,
//! so that material that stands over air is seen; a box stays judged as before.
//!
//! Gate map: covers camcraft-simview src/check/job/stock.rs, src/check/stock.rs and
//! src/play_seed.rs.
//!
//! Provenance: our own programs and meshes; the STL layout is the public binary one.

use camcraft_sim::play::FieldPlay;
use camcraft_simview::check::args::{parse, Args, Parsed, StockForm};
use camcraft_simview::play_seed::{seed, PlaySeed};

use super::{check, text, tmp};

/// A 6 mm tool: its disc is 3 mm in radius.
const TOOL: &str = "T1=6:flute=30:holder=40x50:center-cut";
/// A bar of 40 mm diameter and 60 mm length along X, on the Y0 Z0 line.
const ROUND_X: &str = "-30,-20,-20,30,20,20,round-x";

/// A rapid along X at `y`, `z`, which reaches that height beside the stock (line 8).
fn rapid(y: f64, z: f64) -> String {
    format!("%\nG21\nG90 G17 G54\nT1 M6\nS8000 M3\nG0 X-50. Y{y}. Z50.\nG0 Z{z}.\nG0 X50.\nG0 Z50.\nM30\n%\n")
}

fn run(name: &str, stock: &str, nc: &str) -> (Option<i32>, String) {
    let nc = tmp(name, nc);
    let o = check(&[&nc, "--dialect", "fanuc", "--stock", stock, "--tools", TOOL, "--start", "-50,0,100"]);
    (o.status.code(), text(&o))
}

/// The binary STL of the closed surface of the cells of a grid in Y and Z, run from
/// X-30 to X30, where `solid(y, z)` says which cells are material. `drop` leaves facets out.
fn stl(name: &str, ys: &[f64], zs: &[f64], solid: impl Fn(usize, usize) -> bool, drop: usize) -> String {
    let at = |i: isize, j: isize| i >= 0 && j >= 0 && (i as usize) < ys.len() - 1 && (j as usize) < zs.len() - 1 && solid(i as usize, j as usize);
    let mut quads: Vec<[[f64; 3]; 4]> = Vec::new();
    for i in 0..ys.len() as isize - 1 {
        for j in 0..zs.len() as isize - 1 {
            if !at(i, j) {
                continue;
            }
            let (y0, y1, z0, z1) = (ys[i as usize], ys[i as usize + 1], zs[j as usize], zs[j as usize + 1]);
            for x in [-30.0, 30.0] {
                quads.push([[x, y0, z0], [x, y1, z0], [x, y1, z1], [x, y0, z1]]);
            }
            let side = |y: f64| [[-30.0, y, z0], [30.0, y, z0], [30.0, y, z1], [-30.0, y, z1]];
            let flat = |z: f64| [[-30.0, y0, z], [30.0, y0, z], [30.0, y1, z], [-30.0, y1, z]];
            for (open, quad) in [(!at(i - 1, j), side(y0)), (!at(i + 1, j), side(y1)), (!at(i, j - 1), flat(z0)), (!at(i, j + 1), flat(z1))] {
                if open {
                    quads.push(quad);
                }
            }
        }
    }
    let mut tris: Vec<[[f64; 3]; 3]> = quads.iter().flat_map(|q| [[q[0], q[1], q[2]], [q[0], q[2], q[3]]]).collect();
    tris.truncate(tris.len() - drop);
    let mut out = vec![b'b'; 80];
    out.extend_from_slice(&u32::try_from(tris.len()).expect("few").to_le_bytes());
    for t in &tris {
        out.extend_from_slice(&[0; 12]);
        for x in t.iter().flatten() {
            out.extend_from_slice(&(*x as f32).to_le_bytes());
        }
        out.extend_from_slice(&[0, 0]);
    }
    let path = std::env::temp_dir().join(format!("cc-simview-{}-{name}.stl", std::process::id()));
    std::fs::write(&path, out).expect("stl");
    path.to_string_lossy().into_owned()
}

/// A C across Y and Z: a foot from Y-20 to 20 under Z-15, a back at Y-20..-10 and an arm
/// over the foot up to Y10, over Z0 to Z10. The box is Y-20..20, Z-20..10.
pub(super) fn overhang(name: &str, drop: usize) -> String {
    let cell = |i: usize, j: usize| j == 0 || i == 0 || (j == 2 && i == 1);
    stl(name, &[-20.0, -10.0, 10.0, 20.0], &[-20.0, -15.0, 0.0, 10.0], cell, drop)
}

#[test]
fn a_rapid_through_the_bulge_of_a_lying_cylinder_is_found_over_air() {
    // At Y22 Z-15 the bar is 13 mm wide each way, so the plane of the tip is air; at Z0 it
    // reaches Y20, and the flute stands through it.
    let (code, out) = run("bulge.nc", ROUND_X, &rapid(22.0, -15.0));
    assert_eq!(code, Some(2), "{out}");
    assert!(out.contains("FAIL        stock: line 8: the rapid runs T1 through material"), "{out}");
    assert!(out.contains("stock: cylinder along X in X-30.000..30.000 Y-20.000..20.000"), "{out}");
    // The same along Y.
    let nc = "%\nG21\nG90 G17 G54\nT1 M6\nS8000 M3\nG0 X22. Y-50. Z50.\nG0 Z-15.\nG0 Y50.\nM30\n%\n";
    let (code, out) = run("bulge-y.nc", "-20,-30,-20,20,30,20,round-y", nc);
    assert!(code == Some(2) && out.contains("FAIL        stock: line 8"), "{out}");
}

#[test]
fn a_rapid_in_the_corner_of_the_box_beside_the_round_is_no_finding() {
    let (_, out) = run("corner.nc", ROUND_X, &rapid(19.0, 19.0));
    assert!(out.contains("PASS        stock: ") && !out.contains("FAIL        stock"), "{out}");
    // The same move goes through the square bar.
    let (code, out) = run("corner-box.nc", "-30,-20,-20,30,20,20", &rapid(19.0, 19.0));
    assert!(code == Some(2) && out.contains("FAIL        stock: line 8"), "{out}");
    assert!(!out.contains("stock: box"), "a box report has no new note: {out}");
}

#[test]
fn a_mesh_with_an_overhang_is_judged_under_it_and_beside_it() {
    let mesh = overhang("overhang", 0);
    // Over the foot, under the arm: the plane of the tip is air, the arm is above.
    let (code, out) = run("under.nc", &mesh, &rapid(0.0, -10.0));
    assert_eq!(code, Some(2), "{out}");
    assert!(out.contains("FAIL        stock: line 8: the rapid runs T1 through material"), "{out}");
    assert!(out.contains(&format!("stock: mesh {mesh} in X-30.000..30.000 Y-20.000..20.000 Z-20.000..10.000")), "{out}");
    // Beyond the arm and over the foot.
    let (_, out) = run("beside.nc", &mesh, &rapid(16.0, 0.0));
    assert!(out.contains("PASS        stock: ") && !out.contains("FAIL        stock"), "{out}");
}

#[test]
fn a_straight_plunge_into_a_lying_cylinder_or_a_mesh_is_not_judged() {
    let nc = "%\nG21\nG90 G17 G94 G54\nT1 M6\nS8000 M3\nG0 X0. Y0. Z40.\nG1 Z15. F300.\nG0 Z40.\nM30\n%\n";
    let mesh = overhang("plunge", 0);
    for (name, stock) in [("plunge-x.nc", ROUND_X), ("plunge-mesh.nc", mesh.as_str())] {
        let (code, out) = run(name, stock, nc);
        assert_eq!(code, Some(3), "{out}");
        assert!(out.contains("NOT JUDGED  entry: lines 7-7: a plunge into a stock that is not a box or an upright cylinder"), "{out}");
        assert!(!out.contains("PASS        entry"), "{out}");
    }
    // A steep feed that is not straight down is named too.
    let steep = nc.replace("G1 Z15. F300.", "G1 X2. Z15. F300.");
    let (_, out) = run("steep-x.nc", ROUND_X, &steep);
    assert!(out.contains("NOT JUDGED  entry: lines 7-7: ") && !out.contains("PASS        entry"), "{out}");
    // The upright cylinder is still read from above.
    let (_, out) = run("plunge-z.nc", "-20,-20,-20,20,20,20,round-z", nc);
    assert!(!out.contains("not a box or an upright cylinder"), "{out}");
}

#[test]
fn a_turn_of_a_round_bar_clears_what_a_square_bar_hits() {
    // The tool stands at Z12 over a bar of 10 mm radius while it turns by 90 degrees.
    let nc = |z: f64| format!("%\nG21\nG90 G17 G94 G54\nT1 M6\nS8000 M3\nG0 X0. Y0. Z40.\nG0 Z{z}.\nG0 A90.\nG0 Z40.\nM30\n%\n");
    let turned = |name: &str, stock: &str, z: f64| {
        let nc = tmp(name, &nc(z));
        text(&check(&[&nc, "--dialect", "fanuc", "--stock", stock, "--tools", TOOL, "--start", "0,0,100", "--continuous-a", "+X"]))
    };
    let out = turned("turn-clear.nc", "-30,-10,-10,30,10,10,round-x", 12.0);
    assert!(out.contains("PASS        stock: ") && !out.contains("FAIL        stock"), "{out}");
    let out = turned("turn-box.nc", "-30,-10,-10,30,10,10", 12.0);
    assert!(out.contains("FAIL        stock: line 8"), "{out}");
    let out = turned("turn-hit.nc", "-30,-10,-10,30,10,10,round-x", 8.0);
    assert!(out.contains("FAIL        stock: line 7"), "{out}");
}

#[test]
fn an_open_mesh_and_a_missing_one_are_not_judged_or_refused_by_name() {
    let open = overhang("open", 1);
    let (code, out) = run("open.nc", &open, &rapid(16.0, 0.0));
    assert_eq!(code, Some(3), "{out}");
    assert!(out.contains("NOT JUDGED  stock: the stock mesh does not build: ") && out.contains("not watertight"), "{out}");
    assert!(!out.contains("PASS        stock") && !out.contains("PASS        holder law"), "{out}");
    let (code, out) = run("missing.nc", "no-such.stl", &rapid(16.0, 0.0));
    assert!(code == Some(1) && out.contains("--stock no-such.stl: "), "{out}");
}

#[test]
fn the_seventh_word_of_stock_is_refused_where_it_does_not_fit() {
    let cases = [
        ("-30,-20,-20,30,20,20,round-w", "the seventh word is round-x, round-y or round-z"),
        ("-30,-20,-20,30,20,21,round-x", "--stock round-x: the box must be square across its axis, and it is 40 mm in Y and 41 mm in Z"),
        ("-30,-20,-20,30,20,20,round-y", "--stock round-y: the box must be square across its axis"),
        ("-30,-20,-20,30,20,20,round-z", "--stock round-z: the box must be square across its axis"),
        ("-30,-20,-20,30,20,20,round-x,1", "--stock needs 6 finite numbers"),
        ("30,-20,-20,-30,20,20,round-x", "x0 < x1"),
    ];
    for (stock, why) in cases {
        let (code, out) = run("words.nc", stock, &rapid(16.0, 0.0));
        assert!(code == Some(1) && out.contains(why), "{stock}: {out}");
    }
}

fn args(nc: &str, stock: &str) -> Args {
    let raw: Vec<String> = [nc, "--dialect", "fanuc", "--stock", stock, "--tools", TOOL, "--start", "-50,0,100"].iter().map(|s| (*s).to_owned()).collect();
    let Ok(Parsed::Run(a)) = parse(&raw) else { panic!("the arguments parse: {raw:?}") };
    *a
}

/// The bounding box of the facets of a seed.
fn bounds(s: &PlaySeed) -> [f64; 6] {
    let mut b = [f64::MAX, f64::MAX, f64::MAX, f64::MIN, f64::MIN, f64::MIN];
    for p in s.inputs.stock_facets.iter().flat_map(|t| [t.a, t.b, t.c]) {
        for (k, v) in [p.x, p.y, p.z].into_iter().enumerate() {
            (b[k], b[k + 3]) = (b[k].min(v), b[k + 3].max(v));
        }
    }
    b
}

#[test]
fn the_play_seed_plays_each_form_of_stock_in_its_box() {
    let nc = tmp("seed-forms.nc", &rapid(16.0, 0.0));
    let mesh = overhang("seed", 0);
    let cases = [
        (ROUND_X.to_owned(), StockForm::Round(0), [-30.0, -20.0, -20.0, 30.0, 20.0, 20.0]),
        ("-20,-30,-20,20,30,20,round-y".to_owned(), StockForm::Round(1), [-20.0, -30.0, -20.0, 20.0, 30.0, 20.0]),
        ("-20,-20,-30,20,20,0,round-z".to_owned(), StockForm::Round(2), [-20.0, -20.0, -30.0, 20.0, 20.0, 0.0]),
        (mesh.clone(), StockForm::Mesh(mesh.clone()), [-30.0, -20.0, -20.0, 30.0, 20.0, 10.0]),
    ];
    for (stock, form, want) in cases {
        let a = args(&nc, &stock);
        assert_eq!(a.form, form);
        let started = std::time::Instant::now();
        let s = seed(&a).expect("the form seeds");
        // The polygon around a circle is at most 0.01 mm over its box.
        let got = bounds(&s);
        assert!(got.iter().zip(want).all(|(g, w)| (g - w).abs() < 0.01), "{stock}: {got:?}");
        assert!(s.inputs.stock_facets.len() > 12, "{stock}");
        let mut play = FieldPlay::from_seed(s.inputs.clone()).expect("the seed builds a field");
        assert_eq!(play.seek(s.lines.len()), Ok(true));
        println!("seed of {stock}: {:?} at cell {}", started.elapsed(), s.inputs.cell);
    }
    // An open mesh has no field to play, and its reason says so.
    let open = overhang("seed-open", 1);
    let s = seed(&args(&nc, &open)).expect("the seed places the program");
    let why = FieldPlay::from_seed(s.inputs.clone()).map(|_| ()).expect_err("no field");
    assert!(format!("{why:?}").contains("watertight"), "{why:?}");
}

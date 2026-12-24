//! #8172: the undersize skin of a picked source is read off the picks
//! themselves, before the Boundary area law. A Contour on A's top face
//! whose Boundary includes more than the pick (the part silhouette, or B's
//! face) also rides B's outline; at an undersize that ride cuts B, never
//! picked, and the gouge check (granting the undersize to every wall) does
//! not see it (nor, for B a neighbour model judged at 0, say it by
//! name). Main refused every negative stock on a model source; here
//! Generate refuses it by name, and at 0 the same operation posts with B
//! whole.
//!
//! Gate map (#8172): covers camcraft_app::operation (contour_sketch_open,
//! contour_limit, generate) and camcraft_motion::machining2d
//! (contour_undersize_reach).
//!
//! Provenance: our own two-block fixture (a reviewer's probe rows); a
//! negative wall allowance of published CAM practice. No vendor material
//! consulted.

use camcraft_app::commands::{EditOperationParams, SetStock};
use camcraft_app::operation::{AreaControls, BoundaryMode, BoundaryShape, ExtraBoundary};
use camcraft_app::stock::StockShape;

use super::wall_stock_deep::world_of;
use super::*;

/// B's top: lower than A's, so the face picks tell them apart.
const HB: f64 = 6.0;

/// Two disjoint blocks: A x [-20, 0] to Z 10 and B x [g, g + 20] to Z
/// [`HB`], along Y [-20, 20]; `which` picks them (A, B or both).
fn blocks(g: f64, which: std::ops::Range<usize>) -> Vec<Triangle> {
    let mut f = Vec::new();
    for (x0, x1, h) in [(-20.0, 0.0, 10.0), (g, g + 20.0, HB)][which].iter().copied() {
        let o = rect(x0, -20.0, x1, 20.0);
        walls(&o, 0.0, h, true, &mut f);
        cap(&o, None, 0.0, false, &mut f);
        cap(&o, None, h, true, &mut f);
    }
    f
}

/// How deep any move's tool (radius `r`, its column from the tip up) goes
/// into B below its top.
fn b_cut(t: &Toolpath, r: f64, g: f64) -> f64 {
    let mut worst: f64 = 0.0;
    for m in &t.moves {
        for (a, b) in m.segments3(0.002) {
            for k in 0..=50 {
                let s = f64::from(k) / 50.0;
                let (x, y, z) = (a.x + (b.x - a.x) * s, a.y + (b.y - a.y) * s, a.z + (b.z - a.z) * s);
                if z >= HB - 1e-6 {
                    continue;
                }
                let dx = (g - x).max(x - (g + 20.0)).max(0.0);
                let dy = (-20.0 - y).max(y - 20.0).max(0.0);
                worst = worst.max(r - dx.hypot(dy));
            }
        }
    }
    worst
}

/// (tool, radius, B's gap, stock to leave): the reviewer's posted rows.
const ROWS: [(&str, f64, f64, f64); 8] = [
    ("EM-0600-4FL", 3.0, 1.5, -0.05),
    ("EM-0600-4FL", 3.0, 9.0, -0.05),
    ("EM-0600-4FL", 3.0, 15.0, -0.05),
    ("BB-1000-R1", 5.0, 1.5, -0.05),
    ("BB-1000-R1", 5.0, 13.0, -0.05),
    ("BB-1000-R1", 5.0, 15.0, -0.05),
    ("BB-1000-R1", 5.0, 1.5, -0.3),
    ("BB-1000-R1", 5.0, 15.0, -0.3),
];

/// "C" on A's top face at `leave`, its Boundary including the part
/// silhouette, B's face, or (`Some(true)`) the face of B as a model of its
/// own, a neighbour part.
fn made(tool: &str, g: f64, leave: f64, b_face: Option<bool>) -> (World, History) {
    let apart = b_face == Some(true);
    let (world, mut h) = world_of(blocks(g, 0..if apart { 1 } else { 2 }), tool);
    if apart {
        h.execute(&world, ImportModel::from_mesh("other", Mesh::from_facets(blocks(g, 1..2))));
    }
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 120.0, dy: 80.0, dz: 12.0 }, Default::default()).expect("stock"));
    let shape = match b_face {
        None => BoundaryShape::Silhouette,
        Some(false) => BoundaryShape::Picks(top_face(&world, HB)),
        Some(true) => BoundaryShape::Picks(other_face(&world)),
    };
    let area = AreaControls { extra: vec![ExtraBoundary { mode: BoundaryMode::Include, shape }], ..Default::default() };
    let mut p = auto();
    if let OpParams::Contour { stock_to_leave, .. } = &mut p {
        *stock_to_leave = leave;
    }
    h.execute(&world, CreateOperation::new(&world, "C", tool, SrcRef::Selection(top_face(&world, 10.0)), p.clone()).expect("create"));
    h.execute(&world, EditOperationParams::with_area(&world, "C", p, area).expect("the Include is taken"));
    (world, h)
}

/// The top face of the model "other".
fn other_face(world: &World) -> Vec<GeoSel> {
    let e = model::find_by_name(world, "other").expect("other");
    let f = model::features_of(world, &e).expect("features");
    let id = f.faces.iter().find(|fa| fa.normal[2] > 0.99).map(|fa| fa.id).expect("an up face");
    vec![GeoSel { entity: "other".into(), feature: FeatureSel::Face(id) }]
}

const SHAPES: [Option<bool>; 3] = [None, Some(false), Some(true)];

#[test]
fn an_undersize_whose_boundary_includes_an_unpicked_wall_is_refused_by_name() {
    for (tool, r, g, leave) in ROWS {
        for b_face in SHAPES {
            let tag = format!("{tool} g {g} leave {leave} include B's face {b_face:?}");
            let (world, mut h) = made(tool, g, leave, b_face);
            match GenerateOperation::new(&world, "C") {
                Err(e) => {
                    let e = e.to_string();
                    assert!(e.contains("undersize wall") && e.contains("beyond the picked wall"), "{tag}: {e}");
                }
                Ok(cmd) => {
                    h.execute(&world, cmd);
                    let e = model::find_by_name(&world, "C").expect("op");
                    let tp = model::toolpath_of(&world, &e).expect("path");
                    let posted = camcraft_app::posting::post_setup_unwritten(&world).is_ok();
                    panic!("{tag}: generated (posts {posted}), B cut {:.4} mm", b_cut(&tp.path, r, g));
                }
            }
        }
    }
}

#[test]
fn at_zero_the_included_boundary_posts_and_leaves_b_whole() {
    for (tool, r, g, _) in ROWS {
        for b_face in SHAPES {
            let tag = format!("{tool} g {g} include B's face {b_face:?}");
            let (world, mut h) = made(tool, g, 0.0, b_face);
            h.execute(&world, GenerateOperation::new(&world, "C").unwrap_or_else(|e| panic!("{tag}: {e}")));
            let e = model::find_by_name(&world, "C").expect("op");
            assert_eq!(camcraft_app::operation::status_of(&world, &e), OpStatus::Ok, "{tag}");
            let tp = model::toolpath_of(&world, &e).expect("path");
            assert_eq!(gouges(&tp.warnings), 0, "{tag}: {:?}", tp.warnings);
            // Riding B's chorded corners at r grazes it within the gouge tolerance.
            assert!(b_cut(&tp.path, r, g) <= 0.01, "{tag}: B cut {} mm", b_cut(&tp.path, r, g));
            camcraft_app::posting::post_setup_unwritten(&world).unwrap_or_else(|e| panic!("{tag}: {e}"));
        }
    }
}

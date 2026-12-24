//! #8172: a Contour that rides an open Boundary over a part reads no
//! picked wall - the ride, its extension and its ends run along whatever
//! part walls lie on the line. An undersize there would cut a wall that
//! was never picked (B beside A on A's north line, 0.05 to 1 mm), which
//! the gouge check, granting the undersize to every wall, does not see.
//! Main's refusal stands for it, by name, at the door and at Generate;
//! at 0 the same rides generate as before.
//!
//! Gate map (#8172): covers camcraft_app::operation (contour_sketch_open,
//! selection, generate) and camcraft_app::commands (edit, create,
//! edit_links, geometry, field_refusal).
//!
//! Provenance: our own two-block fixture (a reviewer's probe rows); a
//! negative wall allowance of published CAM practice. No vendor material
//! consulted.

use camcraft_app::commands::{EditOperationLinks, EditOperationParams, PasteOperation, SetOperationGeometry, SetStock};
use camcraft_app::operation::{AreaControls, ChainSide, OpenBoundary};
use camcraft_app::schema::Operation;
use camcraft_app::stock::StockShape;

use super::wall_stock_deep::world_of;
use super::*;

const WHY: &str = "is not cut along an open Boundary over a part";

/// Two blocks of one part, A x [-20, 0] and B x [g, g + 20], both along
/// Y [-20, 20] and Z [0, 10].
fn blocks(g: f64) -> Vec<Triangle> {
    let mut f = Vec::new();
    for (x0, x1) in [(-20.0, 0.0), (g, g + 20.0)] {
        let o = rect(x0, -20.0, x1, 20.0);
        walls(&o, 0.0, 10.0, true, &mut f);
        cap(&o, None, 0.0, false, &mut f);
        cap(&o, None, 10.0, true, &mut f);
    }
    f
}

/// The open Boundary on A's north rim (y 20), on its Outside, run on by `ext`.
fn north_rim(world: &World, ext: f64) -> AreaControls {
    let e = model::find_by_name(world, "part").expect("part");
    let f = model::features_of(world, &e).expect("features");
    let id = feature::chains(&f)
        .into_iter()
        .find(|c| {
            let p = feature::chain_points(&f, c);
            !c.closed && p.len() >= 2 && p.iter().all(|q| (q[2] - 10.0).abs() < 1e-9 && (q[1] - 20.0).abs() < 1e-9 && q[0] <= 1e-9)
        })
        .map(|c| c.id)
        .expect("A's north rim");
    AreaControls { extension: ext, open: Some(OpenBoundary { picks: pick(FeatureSel::Chain(id)), side: ChainSide::Outside }), ..Default::default() }
}

fn ride(leave: f64) -> OpParams {
    let mut p = auto();
    if let OpParams::Contour { stock_to_leave, top_z, bottom_z, stepdown, .. } = &mut p {
        (*stock_to_leave, *top_z, *bottom_z, *stepdown) = (leave, Height::fixed(10.0), Height::fixed(5.0), 5.0);
    }
    p
}

/// How deep the tool's column (radius R) goes into B below its top.
fn b_cut(t: &Toolpath, g: f64) -> f64 {
    let mut worst: f64 = 0.0;
    for m in &t.moves {
        for (a, b) in m.segments3(0.002) {
            for k in 0..=50 {
                let s = f64::from(k) / 50.0;
                let (x, y, z) = (a.x + (b.x - a.x) * s, a.y + (b.y - a.y) * s, a.z + (b.z - a.z) * s);
                if z >= 10.0 - 1e-6 {
                    continue;
                }
                let dx = (g - x).max(x - (g + 20.0)).max(0.0);
                let dy = (-20.0 - y).max(y - 20.0).max(0.0);
                worst = worst.max(R - dx.hypot(dy));
            }
        }
    }
    worst
}

const ROWS: [(f64, f64); 3] = [(2.0, 3.0), (1.0, 3.0), (2.0, 0.0)];

#[test]
fn an_undersize_along_an_open_boundary_over_a_part_is_refused_at_the_door() {
    for (g, ext) in ROWS {
        for leave in [-0.05, -0.3, -1.0] {
            for whole in [false, true] {
                let tag = format!("g {g} ext {ext} leave {leave} whole {whole}");
                let (world, mut h) = world_of(blocks(g), TOOL);
                let src = if whole { SrcRef::Entity("part".into()) } else { SrcRef::Selection(top_face(&world, 10.0)) };
                // Made at the undersize (no Boundary yet): the Boundary is refused.
                h.execute(&world, CreateOperation::new(&world, "C", TOOL, src.clone(), ride(leave)).unwrap_or_else(|e| panic!("{tag}: {e:?}")));
                let e = EditOperationParams::with_area(&world, "C", ride(leave), north_rim(&world, ext)).err().unwrap_or_else(|| panic!("{tag}: the Boundary is taken"));
                assert!(format!("{e:?}").contains(WHY), "{tag}: {e:?}");
                // Ridden at 0: the undersize is refused, the 0 ride kept.
                h.execute(&world, EditOperationParams::with_area(&world, "C", ride(0.0), north_rim(&world, ext)).unwrap_or_else(|e| panic!("{tag} at 0: {e:?}")));
                let e = EditOperationParams::new(&world, "C", ride(leave)).err().unwrap_or_else(|| panic!("{tag}: the undersize is taken"));
                assert!(format!("{e:?}").contains(WHY), "{tag}: {e:?}");
            }
        }
    }
}

/// An operation "C" past the door: made at 0, then carrying `params` and
/// `area` as a committed file would.
fn carried(world: &World, h: &mut History, src: SrcRef, params: OpParams, area: AreaControls) -> Operation {
    h.execute(world, CreateOperation::new(world, "C", TOOL, src, ride(0.0)).expect("create at 0"));
    let e = model::find_by_name(world, "C").expect("C");
    let mut o = model::operation_of(world, &e).expect("an operation");
    (o.params, o.area) = (params, area);
    o
}

#[test]
fn an_undersize_along_an_open_boundary_is_refused_at_every_door() {
    // A paste, a source switch from the stock (where a negative stock is
    // cut) onto the part, a links retarget and a geometry repick: each
    // carries the undersize onto an open Boundary over the part, and each
    // is refused by the same name.
    for leave in [-0.05, -0.3] {
        let (world, mut h) = world_of(blocks(2.0), TOOL);
        h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 80.0, dy: 80.0, dz: 12.0 }, Default::default()).expect("stock"));
        let face = || SrcRef::Selection(top_face(&world, 10.0));
        let o = carried(&world, &mut h, face(), ride(leave), north_rim(&world, 3.0));
        let e = PasteOperation::new(&world, "P", o, Vec::new()).err().unwrap_or_else(|| panic!("{leave}: the paste is taken"));
        assert!(format!("{e:?}").contains(WHY), "paste {leave}: {e:?}");
        let (world, mut h) = world_of(blocks(2.0), TOOL);
        h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 80.0, dy: 80.0, dz: 12.0 }, Default::default()).expect("stock"));
        let face = || SrcRef::Selection(top_face(&world, 10.0));
        h.execute(&world, CreateOperation::new(&world, "C", TOOL, SrcRef::Stock, ride(leave)).expect("the stock takes it"));
        h.execute(&world, EditOperationParams::with_area(&world, "C", ride(leave), north_rim(&world, 3.0)).expect("on the stock"));
        let e = EditOperationParams::with_source(&world, "C", ride(leave), face()).err().unwrap_or_else(|| panic!("{leave}: the source switch is taken"));
        assert!(format!("{e:?}").contains(WHY), "with_source {leave}: {e:?}");
        for src in [SrcRef::Entity("part".into()), face()] {
            let e = EditOperationLinks::new(&world, "C", None, Some(src.clone())).err().unwrap_or_else(|| panic!("{leave}: links to {src:?} taken"));
            assert!(format!("{e:?}").contains(WHY), "links {leave} {src:?}: {e:?}");
        }
        let e = SetOperationGeometry::new(&world, "C", top_face(&world, 10.0)).err().unwrap_or_else(|| panic!("{leave}: the geometry is taken"));
        assert!(format!("{e:?}").contains(WHY), "geometry {leave}: {e:?}");
    }
}

#[test]
fn an_undersize_along_an_open_boundary_over_a_part_is_refused_at_generate() {
    // A committed file that carries it, past the door: Generate refuses it
    // by the same name; at 0 the ride generates and leaves B whole.
    for (g, ext) in ROWS {
        for leave in [0.0, -0.05, -0.3, -1.0] {
            for whole in [false, true] {
                let tag = format!("g {g} ext {ext} leave {leave} whole {whole}");
                let (world, _h) = world_of(blocks(g), TOOL);
                let src = if whole { SrcRef::Entity("part".into()) } else { SrcRef::Selection(top_face(&world, 10.0)) };
                let o = Operation {
                    tool: TOOL.into(),
                    src,
                    params: ride(leave),
                    stamp: None,
                    setup: None,
                    area: north_rim(&world, ext),
                    coolant: Default::default(),
                    after: Default::default(),
                    suppressed: false,
                    spindle_rpm: None,
                };
                match camcraft_app::operation::generate(&world, &o, "") {
                    Err(e) => assert!(leave < 0.0 && e.to_string().contains(WHY), "{tag}: {e}"),
                    Ok((t, w)) => {
                        assert!(leave >= 0.0, "{tag}: generates, B cut {:.4} mm", b_cut(&t, g));
                        assert_eq!(gouges(&w), 0, "{tag}: {w:?}");
                        assert!(b_cut(&t, g) <= 0.003, "{tag}: B cut {} mm", b_cut(&t, g));
                    }
                }
            }
        }
    }
}

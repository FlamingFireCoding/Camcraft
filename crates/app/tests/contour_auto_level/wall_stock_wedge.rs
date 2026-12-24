//! #8172 round 7: the Reach law judged a cut by its area, so the tip of a
//! sharp wall that was not picked (a wedge of the same part, its apex
//! pointing at the pick) could be entered 0.012 to 0.05 mm and post with
//! 0 warnings; main refused the same operation at the door. The law now
//! reads the depth: material beyond the picked wall's skin that stands
//! nearer the axis than the tool radius less the 0.002 mm graze is
//! refused by name, however little area it has.
//!
//! Gate map (#8172): covers camcraft_app::operation (contour_sketch_open,
//! generate) and camcraft_motion::machining2d (contour_undersize_reach,
//! contour_run_side).
//!
//! Provenance: our own block-and-wedge fixture (the review's wedge rows);
//! a negative wall allowance of published CAM practice. No vendor
//! material consulted.

use camcraft_app::commands::SetStock;
use camcraft_app::stock::StockShape;

use super::wall_stock_deep::world_of;
use super::*;

/// A x [-20, 0] to Z 10, and a wedge of the same part to Z 8, its apex at
/// `x = 2r - u - d` pointing at A's east wall (full angle `full` deg):
/// the tool riding A at `r - u` enters the apex `d` deep.
fn wedged(r: f64, u: f64, full: f64, d: f64) -> Vec<Triangle> {
    let mut f = Vec::new();
    plate(&rect(-20.0, -20.0, 0.0, 20.0), None, 0.0, 10.0, &mut f);
    let (xa, w) = (2.0 * r - u - d, 10.0 * (full * 0.5).to_radians().tan());
    plate(&[(xa, 0.0), (xa + 10.0, -w), (xa + 10.0, w)], None, 0.0, 8.0, &mut f);
    f
}

/// A's east edge at Z 10 (its open chains).
fn east(w: &World) -> Vec<GeoSel> {
    let e = model::find_by_name(w, "part").expect("part");
    let f = model::features_of(w, &e).expect("features");
    let v: Vec<GeoSel> = feature::chains(&f)
        .into_iter()
        .filter(|c| !c.closed && feature::chain_points(&f, c).iter().all(|q| q[0].abs() < 1e-9 && (q[2] - 10.0).abs() < 1e-9))
        .map(|c| GeoSel { entity: "part".into(), feature: FeatureSel::Chain(c.id) })
        .collect();
    assert!(!v.is_empty(), "the east edge");
    v
}

fn a_top(w: &World) -> Vec<GeoSel> {
    top_face(w, 10.0)
}

/// "C" on `src` at `leave`, generated: the refusal, or whether it posts.
fn generated(part: Vec<Triangle>, tool: &str, leave: f64, src: fn(&World) -> Vec<GeoSel>) -> Result<bool, String> {
    let (world, mut h) = world_of(part, tool);
    h.execute(&world, SetStock::new(&world, StockShape::Box { dx: 120.0, dy: 80.0, dz: 12.0 }, Default::default()).expect("stock"));
    let mut p = auto();
    if let OpParams::Contour { stock_to_leave, stepdown, .. } = &mut p {
        (*stock_to_leave, *stepdown) = (leave, 2.5);
    }
    h.execute(&world, CreateOperation::new(&world, "C", tool, SrcRef::Selection(src(&world)), p).expect("the door takes it"));
    h.execute(&world, GenerateOperation::new(&world, "C").map_err(|e| e.to_string())?);
    let e = model::find_by_name(&world, "C").expect("op");
    assert_eq!(camcraft_app::operation::status_of(&world, &e), OpStatus::Ok);
    Ok(camcraft_app::posting::post_setup_unwritten(&world).is_ok())
}

#[test]
fn an_undersize_that_enters_the_tip_of_a_sharp_wall_not_picked_is_refused_by_name() {
    // The review's posted rows (0 warnings on the previous head): BB-1000-R1
    // on A's top face at 20 deg / 0.02 mm and 4 deg / 0.05 mm; EM-0600-4FL
    // on A's east edge, the same two wedges.
    let rows: [(&str, f64, Picks, f64, f64); 5] = [
        ("BB-1000-R1", 5.0, a_top, 20.0, 0.02),
        ("BB-1000-R1", 5.0, a_top, 4.0, 0.05),
        ("BB-1000-R1", 5.0, east, 4.0, 0.012),
        ("EM-0600-4FL", 3.0, east, 20.0, 0.02),
        ("EM-0600-4FL", 3.0, east, 4.0, 0.05),
    ];
    for (tool, r, src, full, d) in rows {
        let tag = format!("{tool} {full} deg d {d}");
        match generated(wedged(r, 0.3, full, d), tool, -0.3, src) {
            Err(e) => assert!(e.contains("undersize wall") && e.contains("beyond the picked wall"), "{tag}: {e}"),
            Ok(posts) => panic!("{tag}: generated (posts {posts}) with the wedge's tip entered {d} mm"),
        }
    }
}

#[test]
fn an_undersize_whose_tool_stops_short_of_the_wedge_cuts_the_pick_and_posts() {
    // The same wedges 0.5 mm beyond the tool's reach: the pick is cut and
    // the bull nose posts. (A flat end mill on A's top face is held by
    // the post's stock check, not by #8172.)
    for (src, full) in [(a_top as Picks, 20.0), (east as Picks, 4.0)] {
        let posts = generated(wedged(5.0, 0.3, full, -0.5), "BB-1000-R1", -0.3, src).unwrap_or_else(|e| panic!("{full} deg: {e}"));
        assert!(posts, "{full} deg: the clear pick posts");
    }
}

/// A source pick: the selection to contour.
type Picks = fn(&World) -> Vec<GeoSel>;

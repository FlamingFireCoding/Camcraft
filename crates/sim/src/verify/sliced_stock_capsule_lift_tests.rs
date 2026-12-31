//! #9658 with #9590: the peak that a ball or a bull nose leaves between two
//! passes is metal for the read past the sliced outline too, and a rapid back
//! through the slot of its own cutter still posts.
//! Provenance: our own synthetic fixture, the turned block of [`super`].

use super::*;

/// The plane of the passes. The block is solid here from this height up past the tool.
const Z: f64 = -10.0;

/// A cutter of 6 mm with the height of the peak that its two passes leave at
/// `beside` mm to each side: 3 - sqrt(9 - 4), and 1 - sqrt(1 - 0.6^2).
fn round_ends() -> [(&'static str, Cutter, f64, f64); 2] {
    let flat = Cutter::flat(&tool_geom(6.0));
    [
        ("ball", Cutter { corner_r: 3.0, ..flat }, 2.0, 3.0 - 5.0_f64.sqrt()),
        ("bull nose", Cutter { corner_r: 1.0, ..flat }, 2.6, 0.2),
    ]
}

fn rect(x: f64, y0: f64, y1: f64) -> Region {
    let p = vec![Point2::new(-x, y0), Point2::new(x, y0), Point2::new(x, y1), Point2::new(-x, y1)];
    Region::new(vec![Loop::new(p).expect("loop")]).expect("region")
}

/// The passes of these jobs past the outline, and in it.
fn outlines() -> [(&'static str, Region); 2] {
    [("past the outline", rect(10.0, -25.0, -15.0)), ("in the outline", rect(20.0, -12.0, 12.0))]
}

fn feed(x0: f64, x1: f64, y: f64, z: f64) -> Move {
    Move::new(MoveKind::Feed, Point3::new(x0, y, z), Point3::new(x1, y, z), Some(500.0))
}

fn rapid(y: f64, z: f64) -> Move {
    Move::new(MoveKind::Rapid, Point3::new(-6.0, y, z), Point3::new(6.0, y, z), None)
}

/// Whether the hold of #9590 alone names the last move of `moves`.
fn hold(moves: Vec<Move>, outline: &Region, cutter: Cutter) -> bool {
    let block = leaning_turned_cube();
    let (_, top) = corner_and_top(&block);
    let tool = tool_geom(6.0);
    let cx = VerifyContext {
        region: outline,
        stock: Some(outline),
        stock_facets: Some(&block),
        tool: &tool,
        cutter: Some(cutter),
        mode: Mode::Area,
        stock_top_z: top,
        clearance_z: 100.0,
        gouge_tol: 0.01,
        z_tol: 1e-6,
        ..VerifyContext::default()
    };
    let last = moves.len() - 1;
    let m = moves[last];
    let path = Toolpath { moves, ..Toolpath::default() };
    let rest = crate::verify::rest::Rest::new(&path, &cx, 0.01, &[]);
    let stock = SlicedStock::of(&cx).expect("the block has no exact outline");
    let (a, b) = (Point2::new(m.from.x, m.from.y), Point2::new(m.to.x, m.to.y));
    stock.uncut_in_capsule(&rest, rest.cutter(), a, b, (m.from.z, f64::INFINITY, 2.99), last)
}

/// The peak stands on the line of the rapid, or to its left or its right.
/// 0.03 mm under the peak is held, 0.03 mm over it is clear.
#[test]
fn a_peak_of_a_round_end_is_held_on_each_side_of_the_rapid_and_clear_over_it() {
    let past = &outlines()[0].1;
    for (name, cutter, beside, peak) in round_ends() {
        for side in [-1.0, -0.35, 0.0, 0.35, 1.0] {
            let passes = |low: f64| vec![feed(-12.0, 12.0, side - beside, Z), feed(-12.0, 12.0, side + beside, Z), rapid(0.0, low)];
            // The rapid touches the peak with its tip at this height.
            let touch = Z + peak - cutter.lift_at(f64::abs(side));
            assert!(hold(passes(touch - 0.03), past, cutter), "{name}: 0.03 mm in the peak at Y{side}");
            assert!(!hold(passes(touch + 0.03), past, cutter), "{name}: 0.03 mm over the peak at Y{side}");
        }
    }
}

/// The peak goes between the samples of the march, so the two capsule reads
/// alone name it: one in the outline, one past it.
#[test]
fn a_peak_between_the_samples_blocks_the_post_on_both_sides_of_the_outline() {
    let block = leaning_turned_cube();
    let (_, top) = corner_and_top(&block);
    for (place, outline) in &outlines() {
        for (name, cutter, beside, peak) in round_ends() {
            for side in [-0.35, 0.35] {
                let job = |low: f64| vec![feed(-12.0, 12.0, side - beside, Z), feed(-12.0, 12.0, side + beside, Z), rapid(0.0, low)];
                let said = |low: f64| judged(job(low), &block, outline, top, 6.0, Some(cutter));
                let touch = Z + peak - cutter.lift_at(f64::abs(side));
                assert_eq!(said(touch - 0.03), vec![Warning::RapidInStock { at: 2 }], "{name} {place}: in the peak at Y{side}");
                assert_eq!(said(Z + peak + 0.05), vec![], "{name} {place}: over the peak at Y{side}");
            }
        }
    }
}

/// Right programs: back through its own slot at the depth of the cut and over it,
/// with the slot cut in one move and in three.
#[test]
fn a_rapid_back_through_the_slot_of_a_round_end_posts() {
    let block = leaning_turned_cube();
    let (_, top) = corner_and_top(&block);
    let slots = [vec![feed(-9.0, 9.0, 0.0, Z)], vec![feed(-9.0, -2.0, 0.0, Z), feed(-2.0, 3.0, 0.0, Z), feed(3.0, 9.0, 0.0, Z)]];
    let [past, inside] = outlines();
    // The rim of the slot alone is in this one.
    let edge = ("over the edge of the outline", rect(20.0, 2.8, 12.0));
    for (place, outline) in &[past, inside, edge] {
        for (name, cutter, _, _) in round_ends() {
            for (slot, up) in slots.iter().flat_map(|s| [0.0, 0.2, 1.0].map(|up| (s, up))) {
                let mut moves = slot.clone();
                moves.push(rapid(0.0, Z + up));
                assert_eq!(judged(moves, &block, outline, top, 6.0, Some(cutter)), vec![], "{name} {place}, {} cuts, {up} mm up", slot.len());
            }
        }
    }
}

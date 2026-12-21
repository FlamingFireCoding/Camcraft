//! Which open sketch chains may cross in one 2D Contour (#5811, #7858):
//! drawn centre-lines may, a chain cut on its Left or Right side may not.
//! Every case runs the app's own route, from the command to the post.
//!
//! Gate map: covers app::operation (contour_sketch_open,
//! generate), motion::machining2d (contour_open_cross), app::posting, sim::verify (crossing).
//! Provenance: synthetic LINE entities; no vendor material.

use super::review_direction::{Line2, entity_lines, four_mm_tool, placed_world, replace_drawing};
use super::*;
use camcraft_app::posting;
use camcraft_app::verify::Warning;

/// The plus of #5811: two drawn lines that cross at (10, -20).
const PLUS: [Line2; 2] = [((-5.0, -20.0), (25.0, -20.0)), ((10.0, -35.0), (10.0, -5.0))];
/// Two lines end to end, 10 mm apart. Cut on their Left with an 8 mm arc
/// lead, the way out of the first crosses the way in of the second, clear of
/// both drawn walls, so no wall check reads it.
const END_TO_END: [Line2; 2] = [((-5.0, 10.0), (15.0, 10.0)), ((25.0, 10.0), (45.0, 10.0))];

/// Generate "Cut" over `lines`; the chains that start in `sided` are cut on
/// their Left. Returns the crossed move pairs and the post's answer.
fn cut(tag: &str, lines: &[Line2], sided: &[Line2], lead: Lead) -> (Vec<[usize; 2]>, Result<(), String>) {
    let (dir, world, mut history, _) = placed_world(tag, &[(0.0, 0.0), (40.0, 0.0)]);
    four_mm_tool(&world, &mut history);
    replace_drawing(&world, &entity_lines(lines));
    let (_, profile) = sketch::find(&world, "edge").expect("profile");
    let chains: Vec<_> = profile.data.chains().all().map(|chain| chain.id()).collect();
    let is_sided = |chain: ChainId| {
        let shown = operation::chains_of(&world, &operation_for("edge", chain, TOOL, stock_contour_params()));
        sided.iter().any(|(a, b)| [a, b].iter().all(|q| shown[0].iter().any(|p| (p.x - q.0).hypot(p.y - q.1) < 1e-6)))
    };
    let rows: Vec<_> = chains.iter().filter(|chain| is_sided(**chain))
        .map(|chain| ChainOverride { entity: "edge".into(), chain: *chain, side: Some(ChainSide::Left), reverse: false })
        .collect();
    assert_eq!(rows.len(), sided.len(), "each sided line is found");
    let mut params = stock_contour_params();
    if let OpParams::Contour { chain_overrides, lead: l, .. } = &mut params {
        *chain_overrides = rows;
        *l = lead;
    }
    let src = SrcRef::Selection(chains.iter()
        .map(|chain| GeoSel { entity: "edge".into(), feature: FeatureSel::SketchChain(*chain) }).collect());
    run(&world, &mut history, CreateOperation::new(&world, "Cut", TOOL, src, params), "create");
    run(&world, &mut history, GenerateOperation::new(&world, "Cut"), "generate");
    let entity = model::find_by_name(&world, "Cut").expect("operation");
    let cached = model::toolpath_of(&world, &entity).expect("a toolpath");
    let crossed = cached.warnings.iter()
        .filter_map(|w| if let Warning::Crossing { moves } = w { Some(*moves) } else { None }).collect();
    let post = posting::post_setup_unwritten(&world).map(|_| ()).map_err(|e| e.to_string());
    std::fs::remove_dir_all(dir).expect("remove fixture");
    (crossed, post)
}

fn posts(what: &str, (crossed, post): (Vec<[usize; 2]>, Result<(), String>)) {
    assert!(crossed.is_empty(), "{what}: drawn centre-lines may cross: {crossed:?}");
    assert!(post.is_ok(), "{what}: {post:?}");
}

fn held(what: &str, (crossed, post): (Vec<[usize; 2]>, Result<(), String>)) {
    assert!(!crossed.is_empty(), "{what}: the crossing is not reported, the post says {post:?}");
    let why = post.expect_err("a crossing holds the post");
    assert!(why.contains("cross in XY"), "{what}: {why}");
}

#[test]
fn crossing_centre_lines_post() {
    posts("a plus", cut("cross-plus", &PLUS, &[], Lead::None));
}

#[test]
fn crossing_sided_chains_are_held() {
    held("two sided chains", cut("cross-sided", &END_TO_END, &END_TO_END, Lead::Arc { radius: 8.0 }));
}

/// The same two sided chains with leads that stay apart post.
#[test]
fn sided_chains_that_do_not_cross_post() {
    posts("two sided chains, short leads", cut("cross-sided-apart", &END_TO_END, &END_TO_END, Lead::Arc { radius: 2.0 }));
}

/// A sided chain elsewhere in the operation does not take the plus away.
#[test]
fn crossing_centre_lines_post_beside_a_sided_chain() {
    let lines = [PLUS[0], PLUS[1], END_TO_END[0]];
    posts("a plus beside a sided chain", cut("cross-mixed-plus", &lines, &END_TO_END[..1], Lead::None));
}

/// A centre-line elsewhere in the operation does not hide the sided crossing.
#[test]
fn crossing_sided_chains_are_held_beside_centre_lines() {
    let lines = [PLUS[0], END_TO_END[0], END_TO_END[1]];
    held("two sided chains beside a centre-line", cut("cross-mixed-sided", &lines, &END_TO_END, Lead::Arc { radius: 8.0 }));
}

/// A closed ring in the operation keeps the law for every pass.
#[test]
fn crossing_centre_lines_are_held_beside_a_closed_ring() {
    let c = [(-5.0, 10.0), (15.0, 10.0), (15.0, 30.0), (-5.0, 30.0)];
    let lines = [PLUS[0], PLUS[1], (c[0], c[1]), (c[1], c[2]), (c[2], c[3]), (c[3], c[0])];
    held("a plus beside a ring", cut("cross-ring", &lines, &[], Lead::None));
}

/// The way in of a sided chain that runs over a centre-line's cut is no part
/// of the drawing either.
#[test]
fn a_sided_lead_across_a_centre_line_is_held() {
    let lines = [((10.0, 16.0), (40.0, 16.0)), END_TO_END[0]];
    held("a sided lead over a centre-line", cut("cross-mixed-lead", &lines, &END_TO_END[..1], Lead::Arc { radius: 8.0 }));
}

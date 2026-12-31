//! The scoped salt of #7370: with a Ramp or a Helix entry, the level read of
//! the 2D Contour, 2D Offset, 2D Adaptive and Circular arms can look over the
//! sweep of the plan, not over its box (`top_stock::reads_along`). Where
//! stock stood only at a corner of the box, the level at Top goes. The read
//! runs only when an operation that cuts (or a carry) is ahead, so only
//! those caches read Stale once. A second salt does the same for a Contour
//! on a drawing, an open boundary or a picked edge chain
//! (`docs/decisions/7370-sketch-and-open-levels.md`). Every other op keeps
//! its stamp.
//! Provenance: our own staleness design (`stamp`, the #3704 law); no vendor
//! material.

use std::hash::Hasher;

use flecs_ecs::prelude::World;

use super::{AreaControls, FeatureSel, OpParams, SrcRef};
use crate::machining3d::Entry3D;
use crate::tools::ToolKind;

/// Whether this op can read its levels along the plan: a Ramp or a Helix
/// entry of such a kind. It holds each setting of `top_stock::reads_along`.
pub(in crate::operation) fn applies(params: &OpParams) -> bool {
    matches!(params, OpParams::Contour { entry, .. } | OpParams::Offset2D { entry, .. } | OpParams::Adaptive2D { entry, .. } | OpParams::Circular { entry, .. }
        if matches!(entry, Entry3D::Ramp | Entry3D::Helix))
}

/// Write the #7370 salt into `h` where [`applies`] holds and an operation
/// that cuts, or a carry, is ahead of `name` (`rest::prior_digest`).
pub(in crate::operation) fn write(world: &World, name: &str, setup: Option<&str>, src: &SrcRef, params: &OpParams, h: &mut std::hash::DefaultHasher) {
    let listed = applies(params);
    let area = crate::model::find_by_name(world, name)
        .and_then(|e| crate::model::operation_of(world, &e))
        .map(|op| op.area)
        .unwrap_or_default();
    let more = new_source(&area, src, params);
    if !(listed || more) || crate::rest::prior_digest(world, name, setup).is_none() {
        return;
    }
    if listed {
        h.write(b"level-read-over-the-sweep-7370");
    }
    if more {
        h.write(b"level-read-sketch-and-open-7370");
    }
}

/// The second salt: a Contour on a sketch contour, an open boundary or a
/// picked edge chain (an open run is one) with the settings of
/// `top_stock::new_source_settings`. The depth of the plan and the tool kind
/// are not known here, so it covers more than the read does.
fn new_source(area: &AreaControls, src: &SrcRef, params: &OpParams) -> bool {
    let chains = matches!(src, SrcRef::Selection(picks) if picks.iter().any(|p| matches!(p.feature,
        FeatureSel::SketchChain(_) | FeatureSel::SketchLayer(_) | FeatureSel::Chain(_))));
    (area.only_open() || (chains && area.is_default()))
        && crate::operation::top_stock::new_source_settings(params, true, ToolKind::EndMill)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::machining2d::Side;
    use crate::operation::{OpType, seed_params};

    #[test]
    fn the_salt_moves_the_digest_of_the_arms_that_read_over_the_plan_only() {
        for kind in [OpType::Contour, OpType::Offset2D, OpType::Adaptive2D, OpType::Circular] {
            for (chosen, stale) in [(Entry3D::Ramp, true), (Entry3D::Helix, true), (Entry3D::Plunge, false), (Entry3D::Arc, false)] {
                assert_eq!(applies(&with_entry(kind, chosen)), stale, "{kind:?} {chosen:?}");
            }
        }
        for kind in [OpType::Pocket, OpType::Face] {
            assert!(!applies(&seed_params(kind.ordinal())), "{kind:?} keeps its stamp");
        }
    }

    fn with_entry(kind: OpType, chosen: Entry3D) -> OpParams {
        let mut p = seed_params(kind.ordinal());
        if let OpParams::Contour { entry, .. } | OpParams::Offset2D { entry, .. } | OpParams::Adaptive2D { entry, .. } | OpParams::Circular { entry, .. } = &mut p {
            *entry = chosen;
        }
        p
    }

    /// The salt is written only for a Contour with a cut ahead of it.
    #[test]
    fn the_salt_needs_a_cut_ahead() {
        use crate::commands::{AddTool, CreateOperation, GenerateOperation, History, ImportModel, SetStock};
        use crate::geometry::{Point3, cube};
        use crate::operation::{Height, SrcRef};
        let world = crate::world::new_world();
        let mut history = History::default();
        history.execute(&world, ImportModel::from_mesh("part", cube(Point3::new(-30.0, -30.0, 0.0), Point3::new(30.0, 30.0, 36.0))));
        let stock = crate::stock::StockShape::Box { dx: 100.0, dy: 100.0, dz: 47.0 };
        history.execute(&world, SetStock::new(&world, stock, crate::schema::Location::default()).expect("stock"));
        let tool = crate::tools::catalog().into_iter().find(|(n, _)| *n == "EM-0600-4FL").map(|(_, t)| t).expect("tool");
        history.execute(&world, AddTool::new(&world, "T", tool).expect("tool"));
        let face = OpParams::Face {
            floor_stock: 0.0, holes: Default::default(), blend_turns: false, blend_radius: None, tilt: None,
            stepover: 4.0, clearance_z: Height::fixed(60.0), cut_z: Height::fixed(36.5), top_z: None, stepdown: None,
            feed: 1200.0, plunge_feed: 300.0, climb: true, picks: Default::default(),
        };
        let contour = with_entry(OpType::Contour, Entry3D::Ramp);
        for (name, params) in [("F", face), ("C", contour.clone())] {
            history.execute(&world, CreateOperation::new(&world, name, "T", SrcRef::Entity("part".into()), params).expect("create"));
        }
        let digest = |name: &str| {
            let mut h = std::hash::DefaultHasher::new();
            write(&world, name, None, &SrcRef::Entity("part".into()), &contour, &mut h);
            h.finish()
        };
        let empty = std::hash::DefaultHasher::new().finish();
        assert_eq!(digest("C"), empty, "nothing ahead is cut yet: no salt");
        history.execute(&world, GenerateOperation::new(&world, "F").expect("generate"));
        assert_ne!(digest("C"), empty, "the Face ahead cuts: the salt is written");
        let of = |src: &SrcRef| {
            let mut h = std::hash::DefaultHasher::new();
            write(&world, "C", None, src, &contour, &mut h);
            h.finish()
        };
        let drawing = SrcRef::Selection(vec![crate::operation::GeoSel { entity: "drawn".into(), feature: FeatureSel::SketchLayer("cut".into()) }]);
        assert_ne!(of(&drawing), of(&SrcRef::Entity("part".into())), "a drawing has the second salt too");
        assert_eq!(digest(""), empty, "no name, no predecessors: no salt");
    }

    #[test]
    fn the_stamp_writes_the_salt() {
        let src = std::fs::read_to_string(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/operation/stamp.rs")).expect("stamp.rs");
        assert!(src.contains("stamp_7370::write(world, op_name, setup, src, params, &mut h)"), "stamp_full must call the scoped salt");
    }

    /// The second salt goes to the Contour of a drawing, an open boundary or
    /// a picked edge chain, and to no other source or setting.
    #[test]
    fn the_second_salt_is_for_drawings_open_boundaries_and_chains() {
        use crate::geometry::sketch_chains::ChainId;
        let pick = |feature| SrcRef::Selection(vec![crate::operation::GeoSel { entity: "drawn".into(), feature }]);
        let layer = pick(FeatureSel::SketchLayer("cut".into()));
        let chain = pick(FeatureSel::SketchChain(ChainId(1)));
        let edge = pick(FeatureSel::Chain(1));
        let face = pick(FeatureSel::Face(1));
        let contour = seed_params(OpType::Contour.ordinal());
        let set = |side_to: Side, transition| {
            let mut p = contour.clone();
            if let OpParams::Contour { side, links, lead, entry, tolerance, .. } = &mut p {
                (*side, links.transition, *lead, *entry, *tolerance) =
                    (side_to, transition, crate::machining2d::Lead::None, Entry3D::Plunge, 0.01);
                (links.level, links.pass) = (crate::links::Link::Auto, crate::links::Links::PLANAR.pass);
            }
            p
        };
        let plain = set(Side::Outside, None);
        let area = AreaControls::default();
        let other = AreaControls { offset: 1.0, ..Default::default() };
        let open = AreaControls {
            open: Some(crate::operation::OpenBoundary { picks: Vec::new(), side: crate::operation::ChainSide::Inside }),
            ..Default::default()
        };
        assert!(new_source(&open, &face, &plain), "an open boundary, whatever the source");
        assert!(!new_source(&AreaControls { offset: 1.0, ..open }, &face, &plain), "a second area control");
        assert!(!new_source(&other, &layer, &plain), "an area control on a drawing");
        for (name, src) in [("layer", &layer), ("chain", &chain), ("edge", &edge)] {
            assert!(new_source(&area, src, &plain), "{name}");
        }
        assert!(new_source(&area, &layer, &set(Side::Auto, None)));
        assert!(!new_source(&area, &face, &plain), "picked closed rings keep their stamp");
        assert!(!new_source(&area, &SrcRef::Entity("part".into()), &plain), "a whole part");
        assert!(!new_source(&area, &layer, &set(Side::Inside, None)), "a ring cut from inside");
        assert!(!new_source(&area, &layer, &set(Side::Outside, Some(Entry3D::Plunge))), "a setting off the list");
        assert!(!new_source(&area, &layer, &seed_params(OpType::Offset2D.ordinal())), "another kind");
    }
}

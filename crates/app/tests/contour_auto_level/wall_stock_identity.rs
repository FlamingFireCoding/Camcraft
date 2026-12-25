//! #8172 round 10: an undersize on picked walls reads the pick's own wall
//! by IDENTITY. Exempt from the reach check are the facets the picks name
//! (a chain's edges, a face's boundary), and on a model with a face record
//! those reached from them along shared edges within the same face of the
//! same solid. A soup has no record: only the picked facets themselves are
//! the pick's, and every other wall near the pick refuses by name.
//!
//! Gate map (#8172): covers camcraft_app::operation (undersize_identity,
//! contour_sketch_open, job) and camcraft_motion::machining2d
//! (contour_undersize_isolation).
//!
//! Provenance: our own fixtures (a block on a block, a block with split
//! walls); the face records stand in for the STEP and SolidCraft tables.
//! No vendor material consulted.

use std::ops::Range;
use std::sync::Arc;

use camcraft_app::geometry::Point3;
use camcraft_app::geometry::source_faces::{FaceName, SourceFaces};

use super::wall_stock_deep::{cut, params};
use super::*;

/// The closed box over `o` from `z0` to `z1`, its walls split at `split`.
fn block(o: &[P2], z0: f64, z1: f64, split: Option<f64>, f: &mut Vec<Triangle>) {
    match split {
        Some(z) => {
            walls(o, z0, z, true, f);
            walls(o, z, z1, true, f);
        }
        None => walls(o, z0, z1, true, f),
    }
    cap(o, None, z0, false, f);
    cap(o, None, z1, true, f);
}

/// Each plane of each solid one face.
fn record(facets: &[Triangle], solids: &[Range<usize>]) -> Arc<SourceFaces> {
    let mut keys: Vec<(usize, [i64; 4])> = Vec::new();
    let tri_face: Vec<u32> = facets
        .iter()
        .enumerate()
        .map(|(i, t)| {
            let n = t.normal();
            let key = (solids.iter().position(|r| r.contains(&i)).unwrap_or(0), [n.x, n.y, n.z, n.x * t.a.x + n.y * t.a.y + n.z * t.a.z].map(|v| (v * 1e6).round() as i64));
            let k = keys.iter().position(|q| *q == key).unwrap_or_else(|| {
                keys.push(key);
                keys.len() - 1
            });
            u32::try_from(k).expect("face index")
        })
        .collect();
    let names = (0..keys.len()).map(|i| FaceName { name: format!("F{i}"), verified: true, former: None }).collect();
    Arc::new(SourceFaces::from_tri_face(&tri_face, names).expect("a name per face"))
}

/// The part `facets` (its `solids`, and its face record when `faced`).
fn world_of(facets: Vec<Triangle>, solids: Vec<Range<usize>>, faced: bool) -> (World, History) {
    let world = new_world();
    let mut h = History::default();
    let faces = faced.then(|| record(&facets, &solids));
    let mesh = if solids.is_empty() { Mesh::from_facets(facets) } else { Mesh::from_solids(facets, solids).expect("solids") };
    h.execute(&world, ImportModel::from_mesh("part", mesh).with_source_faces(faces));
    let t = catalog().into_iter().find(|(n, _)| *n == TOOL).map(|(_, t)| t).expect("catalog");
    h.execute(&world, AddTool::new(&world, TOOL, t).expect("tool"));
    (world, h)
}

/// A's east edge at x 0, Z 10 (its chains).
fn east(world: &World) -> Vec<GeoSel> {
    let e = model::find_by_name(world, "part").expect("part");
    let f = model::features_of(world, &e).expect("features");
    let v: Vec<GeoSel> = feature::chains(&f)
        .into_iter()
        .filter(|c| !c.closed && feature::chain_points(&f, c).iter().all(|q| q[0].abs() < 1e-9 && (q[2] - 10.0).abs() < 1e-9))
        .map(|c| GeoSel { entity: "part".into(), feature: FeatureSel::Chain(c.id) })
        .collect();
    assert!(!v.is_empty(), "the east edge");
    v
}

/// The picks of `part` at -0.05: by A's top face, then by its east edge.
fn both(part: &dyn Fn() -> (World, History)) -> [Result<(Toolpath, Vec<Warning>), String>; 2] {
    [top_face as fn(&World, f64) -> Vec<GeoSel>, |w, _| east(w)].map(|picks| {
        let (world, mut h) = part();
        let src = SrcRef::Selection(picks(&world, 10.0));
        cut(&world, &mut h, TOOL, src, params(-0.05, 2.5, None))
    })
}

const A: [P2; 4] = [(-20.0, -20.0), (0.0, -20.0), (0.0, 20.0), (-20.0, 20.0)];

/// A (Z 6 to 10) flush on B (Z 0 to 6), the same outline: two solids.
fn stacked() -> Vec<Triangle> {
    let mut f = Vec::new();
    block(&A, 6.0, 10.0, None, &mut f);
    block(&A, 0.0, 6.0, None, &mut f);
    f
}

#[test]
fn a_second_solid_flush_under_the_pick_is_refused_by_name_with_or_without_a_record() {
    let n = stacked().len() / 2;
    for (tag, solids, faced, soup) in [("soup", vec![], false, true), ("two solids, no record", vec![0..n, n..2 * n], false, true), ("two solids, a record", vec![0..n, n..2 * n], true, false)] {
        for (i, r) in both(&|| world_of(stacked(), solids.clone(), faced)).into_iter().enumerate() {
            let e = r.err().unwrap_or_else(|| panic!("{tag} pick {i}: generates"));
            assert!(e.contains("undersize wall") && e.contains("a wall that was not picked"), "{tag} pick {i}: {e}");
            assert_eq!(e.contains("carries no face record"), soup, "{tag} pick {i}: {e}");
        }
    }
}

#[test]
fn one_face_of_one_solid_in_pieces_is_the_picks_own_wall() {
    // One block Z 0 to 10 whose walls are split at Z 6: with its record the
    // lower pieces are the picked faces' own, reached along the shared edge.
    let mut f = Vec::new();
    block(&A, 0.0, 10.0, Some(6.0), &mut f);
    for (i, r) in both(&|| world_of(f.clone(), vec![], true)).into_iter().enumerate() {
        let (t, w) = r.unwrap_or_else(|e| panic!("pick {i}: {e}"));
        assert_eq!(gouges(&w), 0, "pick {i}: {w:?}");
        assert!(levels_below(&t, 6.0), "pick {i}: the wall below Z 6 is cut");
    }
    // The same without the record: the lower pieces were not picked.
    for (i, r) in both(&|| world_of(f.clone(), vec![], false)).into_iter().enumerate() {
        let e = r.err().unwrap_or_else(|| panic!("soup pick {i}: generates"));
        assert!(e.contains("carries no face record"), "soup pick {i}: {e}");
    }
}

fn levels_below(t: &Toolpath, z: f64) -> bool {
    t.moves.iter().any(|m| m.kind == MoveKind::Feed && m.to.z < z - 1e-6)
}

/// The bore wall of [`bored_plate`] as one patch (its strips welded).
fn bore_patch(world: &World) -> Vec<GeoSel> {
    let e = model::find_by_name(world, "part").expect("part");
    let f = model::features_of(world, &e).expect("features");
    let upright = |id: &u64| f.faces.iter().find(|fa| fa.id == *id).is_some_and(|fa| fa.normal[2].abs() < 1e-6 && fa.area < 300.0);
    let p = model::patches(&f).iter().find(|p| p.faces.len() > 8 && p.faces.iter().all(upright)).map(|p| p.id).expect("the bore patch");
    pick(FeatureSel::Patch(p))
}

#[test]
fn a_picked_patch_names_its_facets_only_with_a_record() {
    let part = || bored_plate(4.0);
    for (faced, cuts) in [(true, true), (false, false)] {
        let (world, mut h) = world_of(part(), vec![], faced);
        let src = SrcRef::Selection(bore_patch(&world));
        match (cut(&world, &mut h, TOOL, src, params(-0.05, 2.5, None)), cuts) {
            (Ok((_, w)), true) => assert_eq!(gouges(&w), 0, "{w:?}"),
            (Err(e), false) => assert!(e.contains("carries no face record"), "{e}"),
            (r, _) => panic!("faced {faced}: {:?}", r.map(|_| "generated")),
        }
    }
}

#[test]
fn an_edge_on_a_t_junction_still_names_its_wall() {
    // A block whose top is fanned to a point on its east edge (0, 0, 10), a
    // T-junction: each edge there borders one facet. The east wall's own
    // top edge still names it, and with the record the undersize cuts it.
    let mut f = Vec::new();
    walls(&A, 0.0, 10.0, true, &mut f);
    cap(&A, None, 0.0, false, &mut f);
    let t = |p: P2, q: P2, r: P2| Triangle::new(Point3::new(p.0, p.1, 10.0), Point3::new(q.0, q.1, 10.0), Point3::new(r.0, r.1, 10.0));
    let m = (0.0, 0.0);
    f.extend([t(A[0], A[1], m), t(A[0], m, A[3]), t(m, A[2], A[3])]);
    assert!(f[f.len() - 3..].iter().all(|t| t.normal().z > 0.99));
    let (world, mut h) = world_of(f, vec![], true);
    let src = SrcRef::Selection(east(&world));
    let (_, w) = cut(&world, &mut h, TOOL, src, params(-0.05, 2.5, None)).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(gouges(&w), 0, "{w:?}");
}

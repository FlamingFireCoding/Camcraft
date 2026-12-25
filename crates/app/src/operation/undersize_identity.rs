//! #8172: what a Contour's picks record of the part's facets, for the
//! undersize isolation law (`machining2d::undersize_wall_isolation`): the
//! facets each pick names by its own identity - a chain's edges, a face's
//! boundary edges, a patch's facets - and each facet's solid and source
//! face where the model carries a face record (`pick::source_partition`,
//! the solids of `mesh_solids`). A soup (STL, OBJ, a model whose record is
//! stale or never landed) carries none; a patch names its facets only where
//! all of them carry a record of one solid.
//!
//! Provenance: our own identity rule over the pick records and the face
//! tables this repo lands (#3915, #6594, #917). No vendor material consulted.

use std::collections::HashMap;
use std::sync::Arc;

use flecs_ecs::prelude::{Entity, World};

use crate::geometry::feature::{Features, TopEdge};
use crate::geometry::{Point3, Triangle};
use crate::machining2d::PickIdentity;
use crate::model;

use crate::operation::{FeatureSel, OpParams, SrcRef};

type Face = Option<(u32, u32)>;

/// The identity of `src`'s picks over the material's `total` facets (the
/// selection's models end to end, as `material::material_of` lays them),
/// for a Contour at a negative stock to leave. Empty otherwise, or when the
/// models no longer lay out `total` facets: then nothing is the pick's own.
pub(in crate::operation) fn pick_identity(world: &World, src: &SrcRef, params: &OpParams, total: usize) -> PickIdentity {
    let (SrcRef::Selection(items), OpParams::Contour { stock_to_leave, .. }) = (src, params) else {
        return PickIdentity::default();
    };
    if stock_to_leave.is_nan() || *stock_to_leave >= 0.0 {
        return PickIdentity::default();
    }
    let mut id = PickIdentity { picked: vec![false; total], face: vec![None; total] };
    let mut solids: HashMap<(usize, usize), u32> = HashMap::new();
    let (mut start, mut seen) = (0usize, Vec::<&str>::new());
    for g in items {
        if seen.contains(&g.entity.as_str()) {
            continue;
        }
        seen.push(g.entity.as_str());
        let Some(e) = model::find_by_name(world, &g.entity) else { return PickIdentity::default() };
        let n = if crate::sketch::is_sketch(world, &e) { 0 } else { model::facets_of(world, &e).map_or(0, |f| f.len()) };
        let Some(end) = start.checked_add(n).filter(|&end| end <= total) else { return PickIdentity::default() };
        let faces = faces_of(world, &e, n, seen.len() - 1, &mut solids);
        id.face[start..end].iter_mut().zip(&faces).for_each(|(d, s)| *d = *s);
        let tris = model::facets_of(world, &e).filter(|t| t.len() == n);
        if let (Some(features), Some(tris)) = (model::features_of(world, &e).filter(|f| f.facet_face.len() == n), tris) {
            for p in items.iter().filter(|p| p.entity == g.entity) {
                for k in named(world, &e, (&features, &tris[..]), &p.feature, &faces).into_iter().filter(|&k| k < n) {
                    id.picked[start + k] = true;
                }
            }
        }
        start = end;
    }
    if start == total { id } else { PickIdentity::default() }
}

/// Each facet's (solid, source face) of one model, the `model`-th of the
/// selection; all `None` without a fresh record over its `n` facets.
fn faces_of(world: &World, e: &Entity, n: usize, model: usize, solids: &mut HashMap<(usize, usize), u32>) -> Vec<Face> {
    let Some(part) = crate::pick::source_partition(world, e).filter(|p| p.tiles(n)) else { return vec![None; n] };
    let ranges = crate::mesh_solids::of(world, e);
    (0..n)
        .map(|i| {
            let solid = ranges.iter().position(|r| r.contains(&i)).unwrap_or(0);
            let next = u32::try_from(solids.len()).unwrap_or(u32::MAX);
            let s = *solids.entry((model, solid)).or_insert(next);
            part.face_of(i).map(|f| (s, f))
        })
        .collect()
}

/// The facets on both sides of a feature edge: its own two; or its one
/// facet and the one other facet that holds it along an edge (a T-junction,
/// where a cap is fanned to points on a wall's edge). None past two.
fn two(t: &TopEdge, features: &Features, tris: &[Triangle]) -> Vec<usize> {
    let f = t.facets[0] as usize;
    match t.n_facets {
        2 => vec![f, t.facets[1] as usize],
        1 => {
            let (Some(a), Some(b)) = (features.verts.get(t.a as usize), features.verts.get(t.b as usize)) else { return Vec::new() };
            let (a, b) = (Point3::new(a[0], a[1], a[2]), Point3::new(b[0], b[1], b[2]));
            let edges = |k: usize| [(tris[k].a, tris[k].b), (tris[k].b, tris[k].c), (tris[k].c, tris[k].a)];
            let holds: Vec<usize> = (0..tris.len()).filter(|&k| k != f && edges(k).iter().any(|&(p, q)| on(a, p, q) && on(b, p, q))).take(2).collect();
            if holds.len() == 1 { vec![f, holds[0]] } else { vec![f] }
        }
        _ => Vec::new(),
    }
}

/// Does `x` lie on the segment `p`-`q` (within 1 um)?
fn on(x: Point3, p: Point3, q: Point3) -> bool {
    let (d, w) = (q - p, x - p);
    let l2 = d.dot(d);
    if l2 <= 0.0 {
        return false;
    }
    let t = (w.dot(d) / l2).clamp(0.0, 1.0);
    let off = Point3::new(w.x - d.x * t, w.y - d.y * t, w.z - d.z * t);
    off.dot(off) <= 1e-6 // 1 um, squared
}

/// The facets of one model that the pick `f` names: the facets on both
/// sides of each edge of a chain ([`two`]), the facet across each boundary
/// edge of a face, and a patch's own facets (only where all carry a record of
/// one solid). A vertex or a sketch pick names none.
fn named(world: &World, e: &Entity, (features, tris): (&Arc<Features>, &[Triangle]), f: &FeatureSel, faces: &[Face]) -> Vec<usize> {
    let two = |t: &TopEdge| two(t, features, tris);
    match f {
        FeatureSel::Chain(cid) => crate::pick::resolve_chain_of(world, e, features, *cid)
            .map(|c| c.edges.iter().filter_map(|&i| features.edges.get(i as usize)).flat_map(two).collect())
            .unwrap_or_default(),
        FeatureSel::Face(fid) => {
            let Some(fi) = features.faces.iter().position(|x| x.id == *fid) else { return Vec::new() };
            let inf = |k: usize| features.facet_face.get(k).is_some_and(|&x| x as usize == fi);
            features
                .edges
                .iter()
                .filter(|t| t.facets.iter().take((t.n_facets as usize).min(3)).any(|&k| inf(k as usize)))
                .map(two)
                .filter_map(|ab| match ab[..] {
                    [a, b] if inf(a) != inf(b) => Some(if inf(a) { b } else { a }),
                    _ => None,
                })
                .collect()
        }
        FeatureSel::Patch(pid) => {
            let Some(p) = model::patches(features).iter().find(|p| p.id == *pid).cloned() else { return Vec::new() };
            let of = |k: usize| features.facet_face.get(k).and_then(|&x| features.faces.get(x as usize)).is_some_and(|fa| p.faces.contains(&fa.id));
            let ks: Vec<usize> = (0..features.facet_face.len()).filter(|&k| of(k)).collect();
            let solid = |k: usize| faces.get(k).copied().flatten().map(|f| f.0);
            let one = ks.first().and_then(|&k| solid(k));
            if one.is_some() && ks.iter().all(|&k| solid(k) == one) { ks } else { Vec::new() }
        }
        FeatureSel::Vertex(_) | FeatureSel::SketchChain(_) | FeatureSel::SketchLayer(_) => Vec::new(),
    }
}

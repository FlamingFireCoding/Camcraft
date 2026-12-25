//! #8172: what a Contour's picks record of the part's facets, for the
//! undersize isolation law (`machining2d::undersize_wall_isolation`): the
//! facets each pick names by its own identity - a chain's edges, a face's
//! boundary edges, a patch's facets - and each facet's solid and source
//! face where the model carries a face record (`pick::source_partition`;
//! the solid is a STEP table's face body, else the solids of `mesh_solids`). A soup (STL, OBJ, a model whose record is
//! stale or never landed) carries none; a patch names its facets only where
//! all of them carry a record of one solid.
//!
//! Provenance: our own identity rule over the pick records and the face
//! tables this repo lands (#3915, #6594, #917). No vendor material consulted.

use std::collections::HashMap;
use std::sync::Arc;

use flecs_ecs::prelude::{Entity, World};

use crate::geometry::feature::{Features, TopEdge};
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
        if let Some(features) = model::features_of(world, &e).filter(|f| f.facet_face.len() == n) {
            for p in items.iter().filter(|p| p.entity == g.entity) {
                for k in named(world, &e, &features, &p.feature, &faces).into_iter().filter(|&k| k < n) {
                    id.picked[start + k] = true;
                }
            }
        }
        start = end;
    }
    if start == total { id } else { PickIdentity::default() }
}

/// Each facet's (solid, source face) of one model, the `model`-th of the
/// selection; all `None` without a fresh record over its `n` facets. A STEP
/// table names each face's body, also where the mesh carries no solid
/// ranges (a file with a sheet); a SolidCraft record is read by the solids
/// of `mesh_solids`. A face whose body the table does not hold has none.
fn faces_of(world: &World, e: &Entity, n: usize, model: usize, solids: &mut HashMap<(usize, usize), u32>) -> Vec<Face> {
    let Some(part) = crate::pick::source_partition(world, e).filter(|p| p.tiles(n)) else { return vec![None; n] };
    let table = crate::brep_faces::of(world, e);
    let ranges = crate::mesh_solids::of(world, e);
    (0..n)
        .map(|i| {
            let f = part.face_of(i)?;
            let solid = match &table {
                Some(t) => t.faces.get(f as usize).and_then(|x| usize::try_from(x.body).ok())?,
                None => ranges.iter().position(|r| r.contains(&i)).unwrap_or(0),
            };
            let next = u32::try_from(solids.len()).unwrap_or(u32::MAX);
            Some((*solids.entry((model, solid)).or_insert(next), f))
        })
        .collect()
}

/// The facets on both sides of a feature edge (one at a boundary or a
/// T-junction, where it names its own facet only). None past two.
fn two(t: &TopEdge) -> Vec<usize> {
    match t.n_facets {
        1 => vec![t.facets[0] as usize],
        2 => vec![t.facets[0] as usize, t.facets[1] as usize],
        _ => Vec::new(),
    }
}

/// The facets of one model that the pick `f` names: the facets on both
/// sides of each edge of a chain ([`two`]), the facet across each boundary
/// edge of a face, and a patch's own facets (only where all carry a record of
/// one solid). A vertex or a sketch pick names none.
fn named(world: &World, e: &Entity, features: &Arc<Features>, f: &FeatureSel, faces: &[Face]) -> Vec<usize> {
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

#[cfg(test)]
#[path = "undersize_identity_tests.rs"]
mod tests;

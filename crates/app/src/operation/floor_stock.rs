//! Signed floor allowances. Provenance: P. Smid, CNC Programming Handbook, 3rd ed.

use std::hash::Hasher;

use flecs_ecs::prelude::World;

use crate::cl::TiltedFrame;
use crate::geometry::{Point3, Triangle, quat_rotate_point, transform_point};
use crate::{model, setup};

use super::{Material, OpFrame, OpParams, SrcRef, fold_height};

const NONFINITE: &str = "Floor stock must be finite";
const CUT_NONFINITE: &str = "Floor stock must give a finite cut level";
pub(super) const CUT_AT_TOP: &str = "Floor stock puts the last cut at or above Top Z";

impl OpParams {
    /// Signed axial allowance on the floor, in mm.
    #[must_use]
    pub fn floor_stock(&self) -> Option<f64> {
        match self {
            Self::Face { floor_stock, .. }
            | Self::Contour { floor_stock, .. }
            | Self::Pocket { floor_stock, .. } => Some(*floor_stock),
            _ => None,
        }
    }

    pub(crate) fn floor_stock_refusal(&self) -> Option<String> {
        self.floor_stock().filter(|stock| !stock.is_finite()).map(|_| NONFINITE.into())
    }
}

/// Shift a resolved bottom along the operation's tool axis.
pub(super) fn shift_bottom(params: &OpParams, bottom: f64) -> Option<f64> {
    offset(params, Some(bottom), None).ok().flatten()
}

pub(super) fn offset(params: &OpParams, bottom: Option<f64>, top: Option<f64>) -> Result<Option<f64>, String> {
    let Some(stock) = params.floor_stock().filter(|stock| *stock != 0.0) else {
        return Ok(bottom);
    };
    if !stock.is_finite() {
        return Err(NONFINITE.into());
    }
    let cut = bottom.map(|z| z + stock).filter(|z| z.is_finite()).ok_or_else(|| CUT_NONFINITE.to_owned())?;
    if top.is_some_and(|z| cut >= z) {
        return Err(CUT_AT_TOP.into());
    }
    Ok(Some(cut))
}

/// Refuse an invalid allowance at edit time when the height references resolve.
pub(crate) fn floor_stock_depth_refusal(
    world: &World,
    setup: Option<&str>,
    src: Option<&SrcRef>,
    params: &OpParams,
) -> Option<String> {
    params.floor_stock().filter(|s| *s != 0.0)?;
    if let Some(why) = params.floor_stock_refusal() {
        return Some(why);
    }
    let opframe = OpFrame::new(setup.map(str::to_owned), params.tilt());
    let frame = opframe.checked_frame().ok()?;
    let (top, bottom) = match params {
        OpParams::Face { top_z, cut_z, .. } => (*top_z, *cut_z),
        OpParams::Contour { top_z, bottom_z, .. } | OpParams::Pocket { top_z, bottom_z, .. } => {
            (Some(*top_z), *bottom_z)
        }
        _ => return None,
    };
    let resolve = |height| fold_height(world, setup, src, frame.as_ref(), height);
    let top = match top {
        Some(height) => resolve(height),
        None if !may_carry(world, setup) => {
            let material = src.and_then(|s| opframe.material_of(world, s).ok());
            let stock_bounds = model::stock_world_aabb_for(world, setup).map(|b| (b.min, b.max));
            unstaged_face_top(world, setup, src, material.as_ref(), frame.as_ref(), stock_bounds)
                .map(|z| z + frame.as_ref().map_or(0.0, |f| f.origin.z))
        }
        // The incoming body is a generation-time read of earlier paths.
        None => None,
    };
    offset(params, Some(resolve(bottom)?), top).err()
}

/// The previous setup in program order can supply carried material. A
/// setup with no operations does not participate in the carry chain.
fn may_carry(world: &World, context: Option<&str>) -> bool {
    let order = setup::names(world);
    let rank = setup::rank(&order, context);
    if rank == 0 {
        return false;
    }
    setup::operation_order(world).into_iter().rev().find_map(|(_, entity)| {
        let op = model::operation_of(world, &entity)?;
        let before = setup::rank(&order, op.setup.as_deref());
        (before < rank).then_some(before)
    }).is_some_and(|before| {
        crate::setup_stock::between(world, &order[before], &order[rank])
            == crate::setup_stock::StockSource::FromPrevious
    })
}

/// The material ceiling for the unstaged Face refusal, in cutting-frame
/// coordinates. The separate approach cap still encloses the material.
pub(super) fn unstaged_face_top(
    world: &World,
    setup: Option<&str>,
    src: Option<&SrcRef>,
    material: Option<&Material>,
    frame: Option<&TiltedFrame>,
    stock_bounds: Option<(Point3, Point3)>,
) -> Option<f64> {
    let top = if let Some(frame) = frame.filter(|f| !f.is_upright()) {
        let stock = setup::stock_entity(world, setup);
        let source = match src {
            Some(SrcRef::Entity(name)) => model::find_by_name(world, name),
            _ => None,
        };
        let declared = stock.as_ref().map_or(f64::NEG_INFINITY, |entity| {
            if let Some(top) = cylinder_top(world, entity, frame) {
                top
            } else {
                model::world_facets(world, entity)
                    .map_or(f64::NEG_INFINITY, |facets| facet_top(&facets, frame))
            }
        });
        let source = source.as_ref().and_then(|entity| cylinder_top(world, entity, frame))
            .unwrap_or_else(|| material.map_or(f64::NEG_INFINITY, |m| facet_top(&m.facets, frame)));
        source.max(declared)
    } else {
        let (facets, top) = material.map_or((&[][..], f64::NEG_INFINITY), |m| (m.facets.as_slice(), m.top));
        return super::stock_top_in_frame(facets, top, stock_bounds, frame);
    };
    top.is_finite().then_some(top)
}

fn facet_top(facets: &[Triangle], frame: &TiltedFrame) -> f64 {
    facets.iter().flat_map(|t| [t.a, t.b, t.c])
        .map(|p| frame.z_local(p)).fold(f64::NEG_INFINITY, f64::max)
}

/// The circular cap can stand above every vertex of its inscribed mesh.
fn cylinder_top(world: &World, entity: &flecs_ecs::prelude::Entity, frame: &TiltedFrame) -> Option<f64> {
    let crate::stock::StockShape::Cylinder { diameter, height } = model::stock_def_of(world, entity)? else {
        return None;
    };
    let loc = model::transform_of(world, entity).unwrap_or_default();
    let top = transform_point(Point3::new(0.0, 0.0, height), loc.pos, loc.rot);
    let radial_x = quat_rotate_point(loc.rot, Point3::new(1.0, 0.0, 0.0));
    let radial_y = quat_rotate_point(loc.rot, Point3::new(0.0, 1.0, 0.0));
    let radial = frame.dir_to_local(radial_x).z.hypot(frame.dir_to_local(radial_y).z);
    Some(frame.z_local(top).max(frame.z_local(loc.pos)) + diameter * 0.5 * radial)
}

/// Project the incoming body's occupied columns. Its enclosing box is
/// for collision checks. If the body cannot be read, keep the uncut
/// block as the existing conservative account of what could stand.
pub(super) fn carried_face_top(world: &World, name: &str, setup: Option<&str>, radius: f64, frame: &TiltedFrame) -> Option<f64> {
    let (_, block) = crate::rest::carried_stock_block(world, name, setup).ok()??;
    let (lo, hi) = block;
    let (_, body) = match crate::rest::entered_body(world, name, setup, radius) {
        Ok(body) => body?,
        Err(_) => return super::stock_top_in_frame(&[], f64::NEG_INFINITY, Some(block), Some(frame)),
    };
    let grid = &body.dex;
    let half = grid.cell * 0.5;
    let [ax, ay, az] = frame.axis;
    let mut top = f64::NEG_INFINITY;
    for iy in 0..grid.ny {
        for ix in 0..grid.nx {
            let k = ix + iy * grid.nx;
            if body.empty_at(k) {
                continue;
            }
            let z0 = body.floor_at(k).max(lo.z);
            let z1 = grid.top_at(k).min(hi.z);
            let c = grid.center(ix, iy);
            let (x0, x1) = ((c.x - half).max(lo.x), (c.x + half).min(hi.x));
            let (y0, y1) = ((c.y - half).max(lo.y), (c.y + half).min(hi.y));
            if z0 > z1 || x0 > x1 || y0 > y1 {
                continue;
            }
            let corner = Point3::new(if ax < 0.0 { x0 } else { x1 }, if ay < 0.0 { y0 } else { y1 }, if az < 0.0 { z0 } else { z1 });
            top = top.max(frame.z_local(corner));
        }
    }
    top.is_finite().then_some(top)
}

/// Keep the original stamp bytes for a zero allowance.
pub(super) fn write_stamp(params: &OpParams, h: &mut std::hash::DefaultHasher) {
    if let Some(stock) = params.floor_stock().filter(|stock| *stock != 0.0) {
        h.write(b"floor_stock");
        h.write_u64(stock.to_bits());
    }
}

//! #6076: the Rotary Flow guide picks group into SIDE chains. The
//! maintainer's report: on a shaped part (an oval with an angled end)
//! one end of the band is a CHAIN of segments - the arcs and the
//! straight between them - but each pick entered the kernel as its own
//! guide chain, so the band machines only between adjacent pairs and
//! the wrap is partial. The grouping (the maintainer's decision, the
//! issue thread 2026-12-07): the picks are CONNECTED COMPONENTS by
//! endpoint match - picks that connect end to end join into ONE side,
//! and each further disconnected group is the next side. No explicit
//! side field: the sides emerge from the picks, and the panel reads
//! them Side A, Side B, ... in the grouping order.
//!
//! The endpoint law is the chain machinery's own: a quantized vertex
//! key per coordinate (`boundary_chains::qkey`, the same dust-level
//! match two reads of one CAD vertex agree on), so only picks that
//! truly share a corner join - a ring whose corner lies INSIDE another
//! pick (the meridian-through-ring set, rotary_flow_lap) stays apart,
//! and the kernel's own meet-or-cross law still names that set.
//! Identity guarantee: picks that touch nothing resolve to the same
//! chains in the same order the walk always gave, so today's programs
//! (the single ring pick, the three-ring band set) are unchanged to
//! the byte.
//!
//! Provenance: connected-component chaining of picked runs is the 2D
//! stitcher's own published law in this codebase
//! (`camcraft_geometry::boundary_chains::group_runs`), lifted to world
//! 3D over the resolved drive chains; no vendor material consulted.

use super::*;

/// One full turn, in radians: the azimuth step's period.
const TAU: f64 = std::f64::consts::TAU;

/// The endpoint key: one coordinate quantized to the micron, the
/// corner-lattice dust two reads of one vertex differ by. The 2D
/// chain machinery's own law (`boundary_chains::qkey`), spelled for a
/// world point.
fn pkey(p: &Point3) -> (i64, i64, i64) {
    let q = |v: f64| (v * 1e6).round().clamp(i64::MIN as f64, i64::MAX as f64) as i64;
    (q(p.x), q(p.y), q(p.z))
}

/// The panel's side name for the group at `index` (the grouping
/// order): Side A, Side B, ... past Z it counts.
#[must_use]
pub fn side_label(index: usize) -> String {
    if index < 26 {
        format!("Side {}", (b'A' + index as u8) as char)
    } else {
        format!("Side {}", index + 1)
    }
}

/// The side a pick belongs to, keyed by pick index.
type SideGroups = Vec<Vec<usize>>;

/// The picks' world chains grown into side chains: each connected
/// group joined end to end into ONE ordered polyline, a group whose
/// tail meets its own head closed by the point that closes it. Also
/// the group's pick indices in pick order, so the panel can name the
/// side each pick belongs to through the very walk generation takes.
///
/// Refusals are the Prime Directive's kind: two picks that both join
/// the side at one shared point branch the side there - the join is a
/// guess, never taken, and the message names the two picks.
fn join_sides(
    pts: &[Vec<Point3>],
    labels: &[String],
) -> Result<(Vec<Vec<Point3>>, SideGroups), GenError> {
    let ends = |v: &[Point3]| (v.first().map(pkey), v.last().map(pkey));
    let mut used = vec![false; pts.len()];
    let mut chains: Vec<Vec<Point3>> = Vec::new();
    let mut groups: Vec<Vec<usize>> = Vec::new();
    for start in 0..pts.len() {
        if used[start] {
            continue;
        }
        used[start] = true;
        let mut chain = pts[start].clone();
        let mut picks = vec![start];
        loop {
            let (head, tail) = ends(&chain);
            // Every unused pick that meets one of the growing side's
            // own two ends, split by the end it meets: one pick at
            // each end grows the side from both directions at once -
            // legal, and joined one round apart. Two at ONE end
            // branch the side there: which of them joins is a guess,
            // never taken, and the message names the two.
            let at = |end: &Option<(i64, i64, i64)>| {
                (0..pts.len())
                    .filter(|&i| {
                        !used[i]
                            && pts[i]
                                .first()
                                .map(pkey)
                                .zip(pts[i].last().map(pkey))
                                .is_some_and(|(a, b)| Some(a) == *end || Some(b) == *end)
                    })
                    .collect::<Vec<usize>>()
            };
            let (at_tail, at_head) = (at(&tail), at(&head));
            if at_tail.len() > 1 || at_head.len() > 1 {
                let (two, where_) = if at_tail.len() > 1 {
                    (&at_tail, "tail")
                } else {
                    (&at_head, "head")
                };
                return Err(GenError::Invalid(format!(
                    "Rotary Flow: {} and {} both join the side at its {where_} - the pick \
                     branches there; a side is one run through each corner, so pick the \
                     side's edges as one run or pick the sides apart",
                    labels[two[0]],
                    labels[two[1]],
                )));
            }
            let Some(one) = at_tail.first().or(at_head.first()).copied() else {
                // Nothing left to join. A side whose ends meet is the
                // closed ring the maintainer's end loop is: the join
                // that wraps back onto the start point is closed
                // already, and a dust gap between two reads of the
                // shared corner closes with the head itself - the
                // whole-turn extent then reads exact (#3630's law: the
                // closing span is walked, never dropped).
                if chain.len() > 2 {
                    let head = chain[0];
                    if chain.last() != Some(&head) && ends(&chain).0 == ends(&chain).1 {
                        chain.push(head);
                    }
                }
                chains.push(chain);
                groups.push(picks);
                break;
            };
            used[one] = true;
            picks.push(one);
            let (a, b) = ends(&pts[one]);
            let mut run = pts[one].clone();
            if a == tail {
                chain.extend(run.drain(1..));
            } else if b == tail {
                run.reverse();
                chain.extend(run.drain(1..));
            } else if a == head {
                run.reverse();
                run.extend(chain.drain(1..));
                chain = run;
            } else {
                run.extend(chain.drain(1..));
                chain = run;
            }
        }
    }
    Ok((chains, groups))
}

/// The Rotary Flow guide picks as the SIDE chains the kernel cuts
/// with: the resolved world chains of [`super::selection::drive_chains`],
/// grown into at most one chain per connected group. Every other
/// kind's drive chains keep the one-chain-per-pick shape.
pub(super) fn side_chains(
    world: &World,
    setup: Option<&str>,
    items: &[GeoSel],
    kind: &str,
) -> Result<Vec<Vec<Point3>>, GenError> {
    let pts = super::selection::drive_chains(world, setup, items, kind)?;
    let labels: Vec<String> = items.iter().map(|g| crate::pick::geo_label(world, g)).collect();
    let (chains, _) = join_sides(&pts, &labels)?;
    Ok(chains)
}

/// How far from a whole turn a side's winding may sit and still
/// close (#6076, turns). The closure is the ANGULAR EXTENT, never the
/// endpoints: a closed ring's unwrapped extent is exact to the vertex
/// dust, a helical edge that runs one pitch is exact to the mesh
/// tessellation's float, and an open loop leaves the one facet step
/// its own closing edge would span. A twentieth of a turn (18 deg) is
/// far above every one of those and far below any partial arc a pick
/// could mean - the smallest partial that matters is a quarter turn.
pub(super) const CLOSURE_TOL_TURNS: f64 = 0.05;

/// The closure account of the grouped sides (#6076, the maintainer's
/// second decision): each side is measured by its ANGULAR EXTENT
/// about `ax` - the unwrap's own turns law, the same read the band
/// cut walks (`crate::multiaxis::side_turns`). A side that winds a
/// whole number of turns closes and the band covers the full wrap; a
/// side that does not - the partial arc - refuses the full wrap BY
/// NAME, and the operation falls back to the lap band between the
/// sides as picked, the note naming the fallback. A side the read
/// cannot measure (an off-model or on-axis pick) is left to the
/// kernel's own refusals, which name it at its own vertex.
pub(super) fn closure_notes(chains: &[Vec<Point3>], ax: &crate::multiaxis::axis::Axis) -> Vec<String> {
    let mut out = Vec::new();
    for (si, ch) in chains.iter().enumerate() {
        let Some(t) = crate::multiaxis::side_turns(ch, ax) else {
            continue;
        };
        let n = t.round();
        if n != 0.0 && (t - n).abs() <= CLOSURE_TOL_TURNS {
            continue;
        }
        let side = side_label(si);
        out.push(format!(
            "Rotary Flow: {side} winds {t:.2} turns about the axis - not a whole number of \
             turns, so it does not close for the full wrap; the band falls back to the lap \
             band between the sides as picked"
        ));
    }
    out
}

/// The azimuth step a side chain is walked at (#6076). The flow
/// pass's pose is the radial about the axis, so one emitted move's
/// pose swing is the azimuth span it covers, and the swept-ball guard
/// charges that swing (`r·(1-cos(θ/2))`, rotary_flow_guard) against
/// the push-out's chord budget. A move kept within this step charges
/// at most half the budget - the step is `2·acos(1 - tol/(2r))` over
/// the flow pass's own chord tolerance (`ARC_FIT_TOL`, the same
/// number the kernel chords the band with). The shipped fixtures'
/// lattices run coarser than this and pass the guard; the step bites
/// only the sparse chains a CAD import leaves, a straight wall's two
/// endpoints above all, whose one move would swing a whole flank.
pub(super) fn azimuth_step(r: f64) -> f64 {
    let tol = crate::machining2d::ARC_FIT_TOL;
    if !(r.is_finite() && r > 0.0) {
        return 0.0;
    }
    2.0 * (1.0 - tol / (2.0 * r)).clamp(-1.0, 1.0).acos()
}

/// The side chains walked at the pose-safe azimuth step: between two
/// consecutive points that wind farther apart than the step, the
/// straight run between them is filled with the points at the step.
/// Every consecutive pair of a side chain is a mesh edge of the pick
/// (the feature walk and the joins both ride edges), so the inserts
/// stand on the model the guard proves against. A chain whose points
/// already wind inside the step comes out byte for byte the same.
pub(super) fn densify(chains: &mut [Vec<Point3>], ax: &crate::multiaxis::axis::Axis, r: f64) {
    let step = azimuth_step(r);
    if !(step.is_finite() && step > 1e-9) {
        return;
    }
    // Any right-handed pair about the axis serves: the step counts on
    // azimuth DIFFERENCES, and a difference is invariant under a
    // rotation of the basis about the axis.
    let any = if ax.dir.z.abs() < 0.9 {
        Point3::new(0.0, 0.0, 1.0)
    } else {
        Point3::new(1.0, 0.0, 0.0)
    };
    let c = ax.dir.cross(any);
    let len = c.dot(c).sqrt();
    if !(len.is_finite() && len > 1e-12) {
        return;
    }
    let e1 = Point3::new(c.x / len, c.y / len, c.z / len);
    let e2 = ax.dir.cross(e1);
    let az = |q: &Point3| -> Option<f64> {
        let d = *q - ax.origin;
        let s = d.dot(ax.dir);
        let w = d - Point3::new(ax.dir.x * s, ax.dir.y * s, ax.dir.z * s);
        let rr = w.dot(w);
        (rr > 1e-24).then(|| w.dot(e2).atan2(w.dot(e1)))
    };
    for ch in chains.iter_mut() {
        if ch.len() < 2 {
            continue;
        }
        let mut out: Vec<Point3> = Vec::with_capacity(ch.len() * 2);
        for w in ch.windows(2) {
            let (a, b) = (w[0], w[1]);
            out.push(a);
            // The run's own unwound azimuth span (a segment longer
            // than half a turn is not a lattice read; it is left as
            // it stands, the kernel's own laws own it).
            let (Some(t0), Some(t1)) = (az(&a), az(&b)) else {
                continue;
            };
            let t1u = t1 + TAU * ((t0 - t1) / TAU).round();
            let span = (t1u - t0).abs();
            if !span.is_finite() || span <= step {
                continue;
            }
            let n = (span / step).ceil() as usize;
            for i in 1..n {
                let f = i as f64 / n as f64;
                out.push(Point3::new(
                    a.x + (b.x - a.x) * f,
                    a.y + (b.y - a.y) * f,
                    a.z + (b.z - a.z) * f,
                ));
            }
        }
        out.push(ch[ch.len() - 1]);
        *ch = out;
    }
}

/// Which side each Rotary Flow pick belongs to, as the generation walk
/// groups them: one entry per pick, "Side A", "Side B", ... in the
/// grouping order; `None` for a pick the walk cannot resolve. The
/// chips read this door (the stitcher's own pattern), so a row's side
/// name cannot disagree with the sides the program cuts.
#[must_use]
pub fn rotary_flow_sides(world: &World, items: &[GeoSel]) -> Vec<Option<String>> {
    group_names(world, items, "Rotary Flow", side_label)
}

/// Which guide each Rotary Guided pick joins (#6463), by the same walk
/// the generate arm groups its guides through: "Guide 1", "Guide 2",
/// ... in the grouping order (the kernel's own guide numbers).
#[must_use]
pub fn rotary_guided_guides(world: &World, items: &[GeoSel]) -> Vec<Option<String>> {
    group_names(world, items, "Rotary Guided", |i| format!("Guide {}", i + 1))
}

/// One name per pick for the group the grouping walk put it in.
fn group_names(world: &World, items: &[GeoSel], kind: &str, name: fn(usize) -> String) -> Vec<Option<String>> {
    let setup = crate::setup::active(world);
    let mut out: Vec<Option<String>> = vec![None; items.len()];
    let pts = match super::selection::drive_chains(world, setup.as_deref(), items, kind) {
        Ok(pts) => pts,
        Err(_) => return out,
    };
    let labels: Vec<String> = items.iter().map(|g| crate::pick::geo_label(world, g)).collect();
    if let Ok((_, groups)) = join_sides(&pts, &labels) {
        for (si, g) in groups.iter().enumerate() {
            let label = name(si);
            for &i in g {
                if let Some(slot) = out.get_mut(i) {
                    *slot = Some(label.clone());
                }
            }
        }
    }
    out
}

/// The generation arm's one call on the grouped sides (#6076): the
/// closure account first (the notes a side that does not wind a
/// whole number of turns demands, measured on the chains as
/// resolved), then the pose-safe walk (the chains densified at the
/// azimuth step, in place). generate.rs carries neither the read
/// nor the densify - just this call and [`sides_note`].
pub(super) fn prepare(
    chains: &mut [Vec<Point3>],
    ax: &crate::multiaxis::axis::Axis,
    r: f64,
) -> Vec<String> {
    let notes = closure_notes(chains, ax);
    densify(chains, ax, r);
    notes
}

/// The program's own sides note: the picked chains group into N
/// side(s) - Side A, Side B, ... in the grouping order (the same
/// names the panel's chips read through [`rotary_flow_sides`]).
#[must_use]
pub(super) fn sides_note(n: usize) -> String {
    let sides: Vec<String> = (0..n).map(side_label).collect();
    format!(
        "Rotary Flow: the picked chains group into {n} side{} - {}",
        if n == 1 { "" } else { "s" },
        sides.join(", "),
    )
}

#[cfg(test)]
#[path = "side_chains_tests.rs"]
mod tests;

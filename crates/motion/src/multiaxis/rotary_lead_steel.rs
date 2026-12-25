//! Whether workholding stands within a tangent arc or line lead's reach
//! past an end of the part (#8079): the read `rotary_lead_reach` takes
//! its steel ends from. The window is an upper bound of what the post
//! gate sweeps there (`verify::workholding` over `verify::steel_stack`);
//! a box that stands still while the part turns is read where the gate
//! reads it, in the machine frame ([`fixed_unreached`]).
//!
//! Provenance: our own code (#8079); no vendor material consulted.

use crate::geometry::Point3;

use crate::multiaxis::axis::Axis;

#[cfg(test)]
#[path = "rotary_lead_steel_tests.rs"]
pub(in crate::multiaxis) mod tests;

/// The float allowance of the read, mm.
const EPS: f64 = 1e-6;

/// How the lead's tool stands besides its heights: the widest radius and
/// the top over the tip of the steel stack the post gate sweeps (`None`
/// reads the tool alone), the lateral tool shift, the lead's own size
/// (its centres stand at most that far off its join, along the pass or
/// across it), and the most the tool leans off the radial, degrees.
#[derive(Clone, Copy, Debug, Default)]
pub(in crate::multiaxis) struct Stance {
    pub stack: Option<(f64, f64)>,
    pub shift: f64,
    pub lead: f64,
    pub tilt_deg: f64,
}

/// One box of workholding, WCS: `(min, max, fixed)`.
pub type SteelBox = (Point3, Point3, bool);

/// The workholding a lead stands beside: the ends (low, high) it stands
/// within reach past, and the widest radius and the top over the tip of
/// the stack that could meet it (round 5's pre-read, mkinney's point).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(in crate::multiaxis) struct Near {
    pub ends: (bool, bool),
    pub stack: (f64, f64),
}

impl Near {
    /// How far the whole stack, read as one cylinder of its widest radius
    /// from the tip to its top, stands past its ball centre (radius `r`)
    /// along the unit `d` while the tool's axis is the unit `u`.
    pub(in crate::multiaxis) fn ahead(&self, r: f64, u: [f64; 3], d: Point3) -> f64 {
        let (wide, top) = self.stack;
        let a = u[0] * d.x + u[1] * d.y + u[2] * d.z;
        let s = (1.0 - a * a).max(0.0).sqrt();
        r.max((-r * a).max((top - r) * a) + wide * s)
    }
}

/// #8079 round 3 (B1): whether tagged workholding `steel` stands within
/// a lead's reach past the low and the high model end of `model` - its
/// span along `ax` - for a lead under the hop cylinder `hop`, plunging
/// from no farther out than `clear`, cut with `tool`. Round 4 (B1): the
/// whole steel stack the post gate sweeps - tool, holder and the spindle
/// housing the machine states - stands in for the tool where it is wider
/// or taller. Each box is `(min, max, fixed)`; a fixed one is read also
/// by [`fixed_unreached`] (round 5). The window is [`steel_window`]'s.
pub(in crate::multiaxis) fn steel_near(
    ax: &Axis,
    steel: &[(Point3, Point3, bool)],
    model: (f64, f64),
    (hop, clear): (f64, f64),
    tool: &crate::tools::Tool,
    at: Stance,
) -> Near {
    let stack = stack_dims(tool, at.stack);
    if steel.is_empty() {
        return Near { ends: (false, false), stack };
    }
    let reach = steel_window(hop, clear, tool, at);
    let up = upright_reach((hop, clear), tool, at);
    let past = |end: f64, side: f64| steel.iter().any(|&(lo, hi, fixed)| steel_past(ax, &[(lo, hi)], end, side, reach) && !(fixed && fixed_unreached(ax, (lo, hi), up)));
    Near { ends: (past(model.0, -1.0), past(model.1, 1.0)), stack }
}

/// The stack's widest radius and its top over the tip: the tool's own
/// bands, or `stack` where it is wider or taller.
fn stack_dims(tool: &crate::tools::Tool, stack: Option<(f64, f64)>) -> (f64, f64) {
    let g = tool.geom();
    let (sw, st) = stack.unwrap_or((0.0, 0.0));
    (g.radius.max(g.shank_radius).max(g.holder_radius).max(sw), (g.flute_len + g.shank_len + g.holder_len).max(st))
}

/// The window of [`steel_near`]: `(axial, radial)` mm, an upper bound of
/// all the gate reads of a lead past an end.
///
/// A lead's ball centre reaches past a free end less than half the hop
/// (`0.5 * (hop - rho)`, `rho > 0`), and past any other end not at all.
/// Upright on the radial the stack stands at most its widest radius
/// further along the axis; leaned, its top by the sine of the lean too.
/// Out from the axis a centre stands at most `clear` along the held pose
/// and `|shift| + lead` across it (a pass that turns about the axis
/// carries its tangent lead sideways, round 6), so the stack stands no
/// farther than `hypot(clear + top, wide + |shift| + lead)`; leaned, the
/// two reaches are summed whichever way they point.
pub(in crate::multiaxis) fn steel_window(hop: f64, clear: f64, tool: &crate::tools::Tool, at: Stance) -> (f64, f64) {
    let (wide, top) = stack_dims(tool, at.stack);
    let (out, aside) = (hop.max(clear).max(0.0), at.shift.abs() + at.lead);
    let axial = 0.5 * hop.max(0.0) + wide;
    if at.tilt_deg == 0.0 {
        return (axial, (out + top).hypot(wide + aside));
    }
    (axial + top * lean_sin(at.tilt_deg), out.hypot(aside) + top.hypot(wide))
}

/// The sine of a lean of `deg` degrees; 1 from 90 on.
fn lean_sin(deg: f64) -> f64 {
    crate::det_trig::sin_cos(deg.abs().min(90.0).to_radians()).0
}

/// The gate's posed sweep cuts each move so that the stack's far end
/// travels at most this far per interval, mm (`verify::midpose`'s STEP).
const GATE_STEP: f64 = 0.5;

/// #8079 round 5 (S1): how far under the axis line and how far beside it
/// the gate's machine-frame sweep of the stack can reach, `(down, side)`
/// mm. The gate judges a FIXED box (the machine table, a tailstock) in
/// the machine frame: each posed sample turned about the axis until its
/// pose stands on machine +Z (`verify::posed_steel::upright_turn`). At
/// the join the radial tool so stands over the axis on the spindle side,
/// its ball centre at a height `rho >= 0` and `|shift|` across; every
/// point of the lead stands at most its size `lead` off that, or higher.
/// Every band rises from the tip, a ball radius `r` under the centre, and
/// stands at most `wide` off its own line, so the stack never comes lower
/// than `r + wide + lead` under the axis nor farther than `wide + |shift|
/// + lead` beside it. A tool leaned about the axis alone (Rotary Flow on
/// one rotary) stands its centre up to `sin(lean)` of its height across.
///
/// The gate grows each band's capsule by the interval's travel, at most
/// `GATE_STEP`, and, where the pose turns, by the turn. A lead holds one
/// pose, so it has none; the turn of a full interval, `s = GATE_STEP /
/// top` (`top` the stack's own far end, which the gate cuts by), is
/// counted all the same: `s` times the band's top and its distance from
/// the axis. 0.1 mm more for an arc's bulge; neither kind states a
/// smoothing deviation (#5773).
pub(in crate::multiaxis) fn upright_reach((hop, clear): (f64, f64), tool: &crate::tools::Tool, at: Stance) -> (f64, f64) {
    let (wide, top) = stack_dims(tool, at.stack);
    let r = tool.geom().radius;
    let radial = steel_window(hop, clear, tool, at).1;
    let s = GATE_STEP / at.stack.map_or(top, |k| k.1).max(r);
    let grow = GATE_STEP + top * s + 0.1;
    let g = grow + (radial + wide + grow) * s;
    let leaned = hop.max(clear).max(0.0) * lean_sin(at.tilt_deg);
    (r + wide + at.lead + g, wide + at.shift.abs() + at.lead + leaned + g)
}

/// #8079 round 5 (S1): whether the fixed box `(lo, hi)` stands where the
/// upright stack never reaches it ([`upright_reach`]): its top more than
/// `down` under the axis line, or all of it more than `side` to one side
/// of the axis's vertical plane. Only a horizontal axis states that frame
/// (the gate stands no pose upright about any other, and reads the box
/// as turning); anything that does not read is reached.
pub(in crate::multiaxis) fn fixed_unreached(ax: &Axis, (lo, hi): (Point3, Point3), (down, side): (f64, f64)) -> bool {
    let d = ax.dir;
    let len = d.x.hypot(d.y);
    if !(d.z.abs() <= 1e-6 && len > 0.5) {
        return false;
    }
    // Across the axis, level: `dir x Z`.
    let n = Point3::new(d.y / len, -d.x / len, 0.0);
    let corner = |i: u8| Point3::new(if i & 1 == 0 { lo.x } else { hi.x }, if i & 2 == 0 { lo.y } else { hi.y }, 0.0);
    let (l0, l1) = (0..4u8).map(|i| (corner(i) - ax.origin).dot(n)).fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), v| (a.min(v), b.max(v)));
    let under = lo.z.max(hi.z) - ax.origin.z;
    if ![lo.x, lo.y, lo.z, hi.x, hi.y, hi.z, under, down, side].iter().all(|v| v.is_finite()) {
        return false;
    }
    under < -down || l0 > side || l1 < -side
}

/// #8079 round 3 (B1): whether any of the tagged workholding boxes
/// `steel` (each `(min, max)`, world corners, in the frame of `ax`)
/// stands within a lead's reach past the model end at axial station
/// `end` on the side `side` (-1 the low end, +1 the high end): its
/// axial span meets the `axial` mm past the end, and it comes within
/// `radial` mm of the axis there. Such an end is the chuck's or a
/// fixture's side, so it is read strict (`End::Steel`) even when no
/// stock is stated past it. The box is the fixture's whole world AABB,
/// never smaller than its steel, so the read errs toward "held".
pub(in crate::multiaxis) fn steel_past(ax: &Axis, steel: &[(Point3, Point3)], end: f64, side: f64, (axial, radial): (f64, f64)) -> bool {
    let (w0, w1) = if side < 0.0 { (end - axial, end) } else { (end, end + axial) };
    steel.iter().any(|&(lo, hi)| {
        let corner = |i: u8| Point3::new(if i & 1 == 0 { lo.x } else { hi.x }, if i & 2 == 0 { lo.y } else { hi.y }, if i & 4 == 0 { lo.z } else { hi.z });
        let (b0, b1) = (0..8u8).map(|i| (corner(i) - ax.origin).dot(ax.dir)).fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), v| (a.min(v), b.max(v)));
        let (t0, t1) = (b0.max(w0), b1.min(w1));
        if t0.is_nan() || t1.is_nan() || t0 > t1 + EPS {
            return false;
        }
        // The distance from the axis point at station `t` to the box:
        // convex in `t`, so a golden-section search finds its least.
        let gap = |t: f64| {
            let q = Point3::new(ax.origin.x + ax.dir.x * t, ax.origin.y + ax.dir.y * t, ax.origin.z + ax.dir.z * t);
            let d = |v: f64, a: f64, b: f64| if v < a { a - v } else if v > b { v - b } else { 0.0 };
            let (dx, dy, dz) = (d(q.x, lo.x, hi.x), d(q.y, lo.y, hi.y), d(q.z, lo.z, hi.z));
            (dx * dx + dy * dy + dz * dz).sqrt()
        };
        let (mut a, mut b) = (t0, t1.max(t0));
        let g = 0.5 * (5.0_f64.sqrt() - 1.0);
        for _ in 0..80 {
            let (c, d) = (b - g * (b - a), a + g * (b - a));
            if gap(c) <= gap(d) { b = d } else { a = c }
        }
        gap(0.5 * (a + b)).min(gap(t0)).min(gap(t1.max(t0))) <= radial
    })
}

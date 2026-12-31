//! How high a cutter stands over its tip at a distance from its axis, for a law that asks
//! it many times (#9658). The profile of a taper or of a form mill is split from its drawn
//! outline, and that split takes far longer than the answer. So it is made one time.
//! Provenance: plane geometry of the side view of the tool; our own design.

use super::{Atom, Cutter, Prof, probe_outline};

/// A cutter with its atoms. It is read as the [`Cutter`] that it holds, and
/// [`Self::lift_at`] gives the value of [`Cutter::lift_at`].
#[derive(Clone, Debug)]
pub(in crate::verify) struct Lift {
    cutter: Cutter,
    atoms: Vec<Atom>,
}

impl Lift {
    pub(in crate::verify) fn of(cutter: Cutter) -> Self {
        Self { atoms: cutter.atoms(), cutter }
    }

    /// [`Cutter::lift_at`].
    pub(in crate::verify) fn lift_at(&self, rho: f64) -> f64 {
        rise(&self.cutter, &self.atoms, rho)
    }
}

impl std::ops::Deref for Lift {
    type Target = Cutter;
    fn deref(&self) -> &Cutter {
        &self.cutter
    }
}

/// The one body of the two `lift_at`: `atoms` are those of `cutter`.
pub(super) fn rise(cutter: &Cutter, atoms: &[Atom], rho: f64) -> f64 {
    if !(rho.is_finite() && rho > 0.0) {
        return 0.0;
    }
    if cutter.outline.is_some() {
        return probe_outline::rise_to(atoms, rho).unwrap_or(0.0);
    }
    let Some(a) = atoms.first() else { return 0.0 };
    if let Some((pr, _)) = cutter.read_pilot() {
        return if rho <= pr { 0.0 } else { a.z1 };
    }
    let s = match a.prof {
        Prof::Flat(_) => 0.0,
        Prof::Bull { flat, cr } => {
            let e = rho - flat;
            if e <= 0.0 { 0.0 } else if e >= cr { a.z1 } else { cr - (cr * cr - e * e).max(0.0).sqrt() }
        }
        Prof::Cone { k, .. } => rho / k,
        // A dovetail's bottom is flat; a ball rises as a sphere.
        Prof::Dove { .. } => 0.0,
        Prof::Zone { rc, sc, rad } => {
            let e = rho - rc;
            if e <= 0.0 { 0.0 } else if e >= rad { sc } else { sc - (rad * rad - e * e).max(0.0).sqrt() }
        }
        Prof::Ball(r) => if rho >= r { r } else { r - (r * r - rho * rho).max(0.0).sqrt() },
        Prof::Frus { r0, k } => if k > 0.0 { (rho - r0) / k } else { 0.0 },
    };
    if s.is_finite() { s.clamp(0.0, a.z1.max(0.0)) } else { 0.0 }
}

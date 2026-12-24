//! The machine's stated rotary strokes the one letter walk reads
//! (#5013), split out of `pose` (the 400-line law).
//! Provenance: our own walk law over the machine file's stated travel.

/// The stated stroke of the machine's rotary letters (degrees), in the
/// program letters' own sense: `None` where the machine file states no
/// stroke for that letter. A stroke of `Some((lo, hi))` is the stroke
/// the travel check judges, turned back into program letters (a post
/// whose machine reads its words sign-flipped hands the flipped band
/// in). The walk prefers a branch that fits every stated stroke; a
/// pose with no branch inside keeps its nearest branch and is refused
/// by name by the travel check (#5013).
///
/// `lone_x`: the machine's only rotary turns about X (a 4th-axis table
/// or head). Its check judges a pose by the tool angle about X the
/// letters stand for (`machine::judge`'s `x_rotary_problem`), and the
/// posts that turn it write that angle (`tormach.cps` `toolAngle`,
/// `rotary_a`), so a branch of the `(180 - A, B + 180)` family - whose
/// A letter is no A word such a machine holds - fits the A stroke when
/// its tool angle does. Without it, the walk read that family's A
/// letter against the stroke and could take a near full A swing
/// through B 180 (the tool end over end in the laws' lerp) where the
/// machine turns a few degrees.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct RotaryTravel {
    pub a: Option<(f64, f64)>,
    pub b: Option<(f64, f64)>,
    pub lone_x: bool,
}

impl RotaryTravel {
    /// No stroke stated for any letter: the walk resolves on letter
    /// travel alone, exactly as before the travel law existed.
    #[must_use]
    pub fn unstated() -> Self {
        Self::default()
    }

    /// Whether the letters `q` fit every stated stroke. Unstated is
    /// unbounded; the slack is the check's own 1e-9 so the walk and
    /// the check never disagree about a boundary word.
    #[must_use]
    pub(super) fn in_stroke(&self, q: [f64; 3]) -> bool {
        let fits = |s: Option<(f64, f64)>, v: f64| s.is_none_or(|(lo, hi)| v >= lo - 1e-9 && v <= hi + 1e-9);
        let a = if self.lone_x && (q[1] - 180.0).rem_euclid(360.0).min((180.0 - q[1]).rem_euclid(360.0)) < 1e-6 {
            // The B 180 family on a lone X rotary: its tool angle about
            // X, in (-180, 180], is the word judged.
            let t = 180.0 - q[0];
            let t = t - 360.0 * (t / 360.0).round();
            if t <= -180.0 + 1e-9 { 180.0 } else { t }
        } else {
            q[0]
        };
        fits(self.a, a) && fits(self.b, q[1])
    }
}

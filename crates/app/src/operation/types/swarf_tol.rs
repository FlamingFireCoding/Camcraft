//! The swarf kinds' tolerance door (#4855): the tolerance is the
//! envelope law's finish budget, and the edge's allowance on a rapid out
//! of a cut can reach it, so it has a stated upper bound.
//!
//! Provenance: our own domain model.

/// The largest Swarf and Advanced Swarf tolerance, mm. A finish budget
/// past a millimetre is a roughing allowance, not a finish tolerance;
/// the decision record is `docs/decisions/4855-rapid-flute-allow-bound.md`.
pub const SWARF_TOLERANCE_MAX: f64 = 1.0;

/// The refusal of a swarf tolerance above [`SWARF_TOLERANCE_MAX`], by
/// field and value; `None` at or below it (positivity is `is_sane`'s).
pub(super) fn swarf_tolerance_refusal(tolerance: f64) -> Option<String> {
    (tolerance > SWARF_TOLERANCE_MAX)
        .then(|| format!("tolerance must be at most {SWARF_TOLERANCE_MAX} mm for a swarf operation (got {tolerance})"))
}

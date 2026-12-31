//! The optional A axis of a `camcraft.sim-bundle.v1` directory: `sim_bundle.rotary`, the 4th axis
//! that turns the part. It turns about X through the Y0 Z0 of the job's work offset, as an indexed
//! post states it. The writer and the loader share the type.
//! Provenance: our own JSON entry; ISO 841 for the sense of A (the tool relative to the part).

use serde::Deserialize;
use serde_json::{json, Value};

use super::SimBundleError;

/// The A axis of the machine that the job was made for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BundleRotary {
    /// The machine file states the axis as -X: a positive A turns the other way.
    pub reversed: bool,
    /// The program turns A while the tool moves. Else A only indexes.
    pub continuous: bool,
}

/// Raw `sim_bundle.rotary` entry. Every field is required; they are optional here so that the loader
/// refuses a missing one by name.
#[derive(Clone, Debug, Deserialize)]
pub(crate) struct RawRotary {
    pub axis: Option<String>,
    pub about: Option<String>,
    pub continuous: Option<bool>,
}

impl BundleRotary {
    /// The manifest entry.
    #[must_use]
    pub fn to_json(self) -> Value {
        json!({ "axis": "A", "about": if self.reversed { "-X" } else { "+X" }, "continuous": self.continuous })
    }

    pub(super) fn load(raw: &RawRotary) -> Result<Self, SimBundleError> {
        let bad = |field: &str, reason: &str| SimBundleError::InvalidField { label: format!("rotary.{field}"), reason: reason.to_owned() };
        if raw.axis.as_deref() != Some("A") {
            return Err(bad("axis", "is not \"A\""));
        }
        let reversed = match raw.about.as_deref() {
            Some("+X") => false,
            Some("-X") => true,
            _ => return Err(bad("about", "is not \"+X\" or \"-X\"")),
        };
        Ok(Self { reversed, continuous: raw.continuous.ok_or_else(|| bad("continuous", "is missing"))? })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_entry_reads_back_and_a_bad_one_is_refused_by_field() {
        for (reversed, continuous) in [(false, false), (true, false), (false, true), (true, true)] {
            let r = BundleRotary { reversed, continuous };
            let raw: RawRotary = serde_json::from_value(r.to_json()).expect("reads");
            assert_eq!(BundleRotary::load(&raw).expect("loads"), r);
        }
        for (text, field) in [
            (r#"{"axis":"B","about":"+X","continuous":true}"#, "rotary.axis"),
            (r#"{"axis":"A","about":"+Y","continuous":true}"#, "rotary.about"),
            (r#"{"axis":"A","about":"+X"}"#, "rotary.continuous"),
        ] {
            let raw: RawRotary = serde_json::from_str(text).expect("reads");
            assert!(BundleRotary::load(&raw).expect_err(text).to_string().contains(field), "{text}");
        }
    }
}

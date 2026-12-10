//! The Rotary Guided file mirror (#6462): the op's numbers as plain
//! keys, Rotary Flow's grammar plus the axial window. Additive - no
//! older file names the kind (an older reader refuses the unknown
//! `rotary_guided` arm by name), so absent keys need no migration:
//! blank options stay off the file, and a 0 shift is not written.
//! Provenance: our own file format (`project/mod.rs`); the names are ours.

use super::*;

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct RotaryGuidedDto {
    pub tolerance: f64,
    /// Absent follows the scallop law from the tolerance.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stepover: Option<f64>,
    /// Ball-center radius of the clearance cylinder about the axis.
    pub clearance_z: HeightDto,
    /// Ball-center radius of the pass-link cylinder; absent links at
    /// clearance.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub retract_z: Option<HeightDto>,
    pub feed: f64,
    pub plunge_feed: f64,
    pub climb: bool,
    /// Absent is 0, the unshifted program.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lateral_shift: Option<f64>,
    /// `[from, to]` along the axis from the work offset origin; absent
    /// machines the model's whole axial extent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub axial_window: Option<[f64; 2]>,
    pub lead_deg: f64,
    pub lag_deg: f64,
    pub max_tilt_deg: f64,
    /// The op's own stated rotation axis; absent follows the machine,
    /// else the fit (the twins' law).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stated_axis: Option<[f64; 3]>,
}

impl RotaryGuidedDto {
    pub(super) fn to_params(&self) -> OpParams {
        OpParams::RotaryGuided {
            tolerance: self.tolerance,
            stepover: self.stepover,
            clearance_z: self.clearance_z.into(),
            retract_z: self.retract_z.map(Into::into),
            feed: self.feed,
            plunge_feed: self.plunge_feed,
            climb: self.climb,
            lateral_shift: self.lateral_shift.unwrap_or(0.0),
            axial_window: self.axial_window,
            lead_deg: self.lead_deg,
            lag_deg: self.lag_deg,
            max_tilt_deg: self.max_tilt_deg,
            stated_axis: self.stated_axis,
        }
    }
}

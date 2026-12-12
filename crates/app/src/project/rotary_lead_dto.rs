//! The file mirror of the rotary pass lead (#6762). Additive, no
//! version step: the key is written only when a lead is on, and an
//! absent key (every older file) reads as the lead off - the plunge
//! and lift every Rotary Flow program rode before.
//! Provenance: our own file format (`project/mod.rs`); the names are
//! the 2D Contour lead's (`LeadDto`).

use serde::{Deserialize, Serialize};

use crate::multiaxis::RotaryLead;

/// A lead that is on; off is the absent key.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum RotaryLeadDto {
    /// The half-circle tangential lead of `radius`, mm.
    Tangential { radius: f64 },
}

impl RotaryLeadDto {
    /// The file key of `lead`: `None` keeps it off the file.
    pub fn from_lead(lead: RotaryLead) -> Option<Self> {
        match lead {
            RotaryLead::None => None,
            RotaryLead::Tangential { radius } => Some(Self::Tangential { radius }),
        }
    }

    /// The lead a file key states; absent is off.
    pub fn lead(key: Option<Self>) -> RotaryLead {
        match key {
            None => RotaryLead::None,
            Some(Self::Tangential { radius }) => RotaryLead::Tangential { radius },
        }
    }
}

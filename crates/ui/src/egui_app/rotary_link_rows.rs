//! The operation page: Rotary Flow's link rows - the link style and the
//! tangential pass lead (#6762) - split out of `multiaxis_page.rs`,
//! which is at the 400-line law. Each row edits the page draft; Apply
//! rides the command history.
//!
//! Provenance: our own UI over the operation parameter model
//! (`OpParams::RotaryFlow`); no vendor material or text.

use camcraft_app::multiaxis::{RotaryLead, RotaryLinkStyle};

use super::fields::*;

/// The radius a freshly chosen tangential lead seeds, mm.
const LEAD_SEED: f64 = 2.0;

/// The Link style combo and the Lead in/out rows of the Passes tab.
pub(super) fn rows(ui: &mut Ui, u: Unit, link_style: &mut RotaryLinkStyle, pass_lead: &mut RotaryLead) {
    let mut link_idx = match link_style {
        RotaryLinkStyle::Lift => 0,
        RotaryLinkStyle::Spiral => 1,
        RotaryLinkStyle::SpiralLap => 2,
    };
    let before_link = link_idx;
    prop_row(ui, "Link style", |ui| {
        combo(ui, "rf_linkstyle", &mut link_idx, &["Lift", "Spiral", "Spiral lap"])
    });
    if link_idx != before_link {
        *link_style = match link_idx {
            1 => RotaryLinkStyle::Spiral,
            2 => RotaryLinkStyle::SpiralLap,
            _ => RotaryLinkStyle::Lift,
        };
    }
    hint(ui, "Lift: every pass retracts onto the link cylinder and steps over, as always. Spiral: the tool stays in the cut - on a full band (both edges closed loops within the stepover) one continuous spiral advances one stepover per revolution, entering on the first edge and leaving on the second; on an open pair one ramp on the band surface advances one stepover per lap, and where the surface cannot certify the crossing, the Lift hop stands. Spiral lap: the lap+link ramp kept selectable, even on a full band. Refused on a machine whose C travel is limited (no link to unwind the C at)");
    let mut lead_idx = usize::from(*pass_lead != RotaryLead::None);
    let before_lead = lead_idx;
    prop_row(ui, "Lead in/out", |ui| combo(ui, "rf_passlead", &mut lead_idx, &["None", "Tangential"]));
    if lead_idx != before_lead {
        *pass_lead = if lead_idx == 1 { RotaryLead::Tangential { radius: LEAD_SEED } } else { RotaryLead::None };
    }
    if let RotaryLead::Tangential { radius } = pass_lead {
        prop_row(ui, "Lead arc radius", |ui| num(ui, u, radius));
    }
    hint(ui, "Tangential: where a Lift hop joins a pass, the tool enters along a half circle in the plane of the pass and the radial, meeting the pass start along it, and leaves along the mirrored one - the pose holds through each lead. A lead that would gouge, or whose 2 x radius does not fit under the link cylinder, is not written: that pass keeps its plunge or lift, and the notes say so. Spiral seams that stay in the cut take no lead");
}

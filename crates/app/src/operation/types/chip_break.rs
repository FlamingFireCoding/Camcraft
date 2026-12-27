//! The Drill operation's chip-break retract at command creation (#9295):
//! `OpParams::Drill::chip_break` holds the Peck cycle's stated numbers
//! ([`crate::cl::ChipBreak`]). None stated is every older document: the
//! hole posts as the control's own chip-break cycle. A stated retract is the
//! hop of the chain, and the hole is posted as plain moves. A value that
//! makes no chain is refused by name when a command is made.
//!
//! Provenance: our own validate-early law (AGENTS.md Prime Directive) over
//! the chip-break peck of the public RS-274 vocabulary (G73).

use crate::drilling::CycleChoice;
use crate::machine::Kind;
use crate::operation::types::params::OpParams;
use crate::units::Unit;

impl OpParams {
    /// The by-name refusal of a Drill operation whose stated chip-break
    /// retract cannot be used, or `None`. The commands ask it. A retract
    /// that is too long for one hole is the generator's refusal, at that
    /// hole: the hole's bottom may be unknown here.
    #[must_use]
    pub fn chip_break_refusal(&self, unit: Unit) -> Option<String> {
        let OpParams::Drill { cycle, cross, chip_break, .. } = self else {
            return None;
        };
        if !chip_break.stated() {
            return None;
        }
        if !matches!(cycle, CycleChoice::Peck | CycleChoice::Auto) {
            return Some("a chip-break retract needs cycle Peck or Auto: clear it before changing the cycle".into());
        }
        if !cross.is_empty() {
            return Some("a chip-break retract is for the mill's Z holes, not for radial (cross) holes: clear it".into());
        }
        chip_break.refusal_in(unit)
    }

    /// The by-name refusal of a stated retract on a lathe: its axial drill
    /// is the turret's, and no lathe post is audited to write the chain of
    /// plain moves. `None` for a mill or when no retract is stated.
    #[must_use]
    pub fn chip_break_machine_refusal(&self, kind: Kind) -> Option<String> {
        let OpParams::Drill { chip_break, cross, .. } = self else {
            return None;
        };
        (chip_break.stated() && kind == Kind::Lathe && cross.is_empty()).then(|| {
            "a chip-break retract is for the mill's Z holes: the setup's machine is a lathe, whose axial drill is not posted as a chain of plain moves - clear it"
                .into()
        })
    }
}

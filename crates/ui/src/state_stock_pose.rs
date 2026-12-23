//! The Stock page's pose (#2576): the draft's turn from its axis choice,
//! the one `SetStock` that Apply lands through, and the plain-English note
//! the page shows before a simulation when the simulation cannot cut the
//! drafted stock. The note asks the simulation's own law
//! (`stock_follow::sim_frame`), so the page and the refusal never differ.
//! Provenance: our own page state over our own stock command.

use camcraft_app::commands::wcs_follow_stock::WcsFollow;
use camcraft_app::commands::{SetStock, from_euler_degrees};
use camcraft_app::geometry::Point3;
use camcraft_app::geometry::stock_axis::stock_axis_rot;
use camcraft_app::schema::Location;
use camcraft_app::stock::StockShape;
use camcraft_app::stock_follow::sim_frame;

use super::{ErrorScope, State, StockUi};

/// The note for a stock the simulation refuses as tilted.
pub const SIM_NOTE_TILTED: &str = "The simulation cannot cut a stock that is tilted off the X, Y and Z axes yet. \
     The viewport shows it, but the simulation stops with a message.";

impl StockUi {
    /// The draft's shape, as Apply sends it.
    #[must_use]
    pub fn draft_shape(&self) -> StockShape {
        match self.shape {
            1 => StockShape::Cylinder { diameter: self.diameter, height: self.height },
            2 => StockShape::FromModel { source: self.source.clone() },
            _ => StockShape::Box { dx: self.dx, dy: self.dy, dz: self.dz },
        }
    }

    /// The draft's turn; `None` when a Custom angle is not a number.
    #[must_use]
    pub fn draft_rot(&self) -> Option<[f64; 4]> {
        stock_axis_rot(self.axis, self.angles_deg)
    }

    /// The note the page shows when the simulation cannot cut the
    /// drafted stock as it is turned; `None` when it can. Since #2758 the
    /// simulation cuts a box or a cylinder laid along X or Y, so only a
    /// stock tilted off the axes (`OBLIQUE_STOCK`) gets the note.
    #[must_use]
    pub fn sim_note(&self) -> Option<&'static str> {
        let rot = self.draft_rot()?;
        let loc = Location { pos: Point3::new(self.x, self.y, self.z), rot };
        sim_frame(&self.draft_shape(), loc).err().map(|_| SIM_NOTE_TILTED)
    }
}

impl State {
    /// `CommandKind::SetStock`: the Stock page's shape at `pos` turned by
    /// `yaw_deg` about Z, through the app's finite-angle law (#6884).
    /// `quat_from_yaw` substitutes the identity for a non-finite angle, so
    /// before this a NaN yaw set the stock unrotated and still said "stock
    /// set" - the silent wrong answer, refused here by name instead.
    pub(super) fn dispatch_set_stock_yaw(&mut self, shape: StockShape, pos: [f64; 3], yaw_deg: f64) {
        match from_euler_degrees([0.0, 0.0, yaw_deg]) {
            Ok(rot) => self.dispatch_set_stock(shape, pos, rot),
            Err(err) => self.refuse(ErrorScope::Setup, format!("stock not set: {err}")),
        }
    }

    /// One undoable `SetStock` for the active setup's stock at `pos`
    /// turned `rot`; a refusal is shown on the Setup scope.
    pub(super) fn dispatch_set_stock(&mut self, shape: StockShape, pos: [f64; 3], rot: [f64; 4]) {
        let location = Location { pos: Point3::new(pos[0], pos[1], pos[2]), rot };
        match SetStock::new(&self.world, shape, location) {
            Ok(command) => {
                let moved = self.moved_origins_text(command.origin_follow(), command.is_cylinder());
                self.history.execute(&self.world, command);
                self.doc_version += 1;
                *self.status = format!("stock set{moved}");
            }
            Err(err) => self.refuse(ErrorScope::Setup, format!("stock not set: {err}")),
        }
    }
}

impl State {
    /// #8281: "; G57 moved with the stock from X.. to X.." for each origin
    /// anchored on a stock point that `follow` moves, and "; G57 stayed:
    /// moved off its point" for each it leaves; the posted word names the
    /// WCS. Empty when none. Read before the command runs (the "from"
    /// point is the origin as it stands). `cylinder`: the new stock is one.
    pub(super) fn moved_origins_text(&self, follow: &WcsFollow, cylinder: bool) -> String {
        let u = self.units();
        let xyz = |p: Point3| {
            let n = |v: f64| camcraft_app::units::len(v, u, 3);
            format!("X{} Y{} Z{}", n(p.x), n(p.y), n(p.z))
        };
        let word = |name: &str| camcraft_app::wcs_stock_anchor::posted_word(&self.world, name);
        let moved = follow.moved().into_iter().map(|(name, to)| {
            let wcs = camcraft_app::model::find_by_name(&self.world, name);
            let was = wcs
                .and_then(|e| camcraft_app::model::transform_of(&self.world, &e))
                .map_or_else(String::new, |l| format!(" from {}", xyz(l.pos)));
            // NIT 9: a corner of a cylinder's bounds lies in the air.
            let corner = wcs.and_then(|e| camcraft_app::wcs_stock_anchor::of_entity(&self.world, &e)).is_some_and(|a| a.cell[0] != 1 && a.cell[1] != 1);
            let bounds = if corner && cylinder { " (the corner of the cylinder's bounds)" } else { "" };
            format!("; {} moved with the stock{was} to {}{bounds}", word(name), xyz(to))
        });
        let stayed = follow.stayed().iter().map(|name| format!("; {} stayed: moved off its point", word(name)));
        moved.chain(stayed).collect()
    }

    /// #8281: "; G54 kept where it is (program Z holds); click a cell to
    /// place it on the new stock" for each origin a face to size held
    /// (its anchor dropped). Empty when none.
    pub(super) fn fixed_origins_text(fixed: &[String]) -> String {
        fixed.iter().map(|w| format!("; {w} kept where it is (program Z holds); click a cell to place it on the new stock")).collect()
    }
}

#[cfg(test)]
#[path = "state_stock_pose_tests.rs"]
mod tests;

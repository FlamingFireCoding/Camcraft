//! An indexed A axis (#5091): the moves of a section cut at an A index, stated in the part frame.
//! Provenance: RS-274 / ISO 841 (A turns about X, right-handed for the tool relative to the part)
//! and the pose convention of `camcraft_cl::cl::pose` (`axis = Rx(A) z`); the rotation about an
//! axis is the textbook one.

use camcraft_cl::cl::{angles_to_axis, Move};
use camcraft_geometry::geometry::Point3;

use crate::block::DecodedBlock;
use crate::interp::Interpreter;
use crate::types::{DistanceMode, GcodeError};

/// The largest A index that a program may state (degrees): a typo, never a real index.
pub(crate) const MAX_INDEX_A: f64 = 1.0e6;

impl Interpreter<'_> {
    /// The law of a lost A (#2224): after a reference return that sent A home, only an absolute A
    /// word alone on its block says where the part stands.
    pub(crate) fn find_a(&mut self, b: &DecodedBlock) -> Result<(), GcodeError> {
        if !self.a_lost {
            return Ok(());
        }
        let moves = b.x.is_some() || b.y.is_some() || b.z.is_some();
        if b.a.is_none() || moves || self.modal.distance == DistanceMode::Incremental {
            let home = self.a_returns.last().map_or(b.line, |(line, _)| *line);
            return Err(GcodeError::InvalidModal {
                line: b.line,
                message: format!("line {home} sent A home with the other axes, and that angle is not known; state A alone on a G90 block before X, Y or Z moves"),
            });
        }
        self.a_lost = false;
        Ok(())
    }
}

/// The point `p` turned by `Rx(turn)` (degrees).
pub(crate) fn turned(p: Point3, turn: f64) -> Point3 {
    let (s, c) = turn.to_radians().sin_cos();
    Point3::new(p.x, p.y * c - p.z * s, p.y * s + p.z * c)
}

/// Turn the machine-frame `moves` of a section cut at A `turn` (degrees, the sense already
/// applied) into the part frame: each point turned by `Rx(turn)`, and the tool direction
/// `Rx(turn) z` as each move's `axis`. Only lines reach here: an arc or a cycle at an index
/// other than 0 is refused by line before it is cut.
pub(crate) fn to_part_frame(moves: &mut [Move], turn: f64) {
    let axis = angles_to_axis([turn, 0.0, 0.0]);
    for m in moves {
        m.from = turned(m.from, turn);
        m.to = turned(m.to, turn);
        m.axis = axis;
    }
}

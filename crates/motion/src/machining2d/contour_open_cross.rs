//! Which open runs of a 2D Contour may cross in one operation (#5811,
//! #7858). A run whose tool centre rides the drawn or picked line itself cuts
//! what the drawing asks for, so two of them may cross and the crossing law
//! (a) stands down. A run cut beside its line holds a wall: a pass that
//! crosses it, its leads too, stays under the law.
//!
//! Provenance: our own reading of the generated path; plane distance only,
//! no vendor material.

use crate::cl::{Move, MoveKind, Toolpath};
use crate::geo2d::{Point2, segment_gap};

use super::contour::ContourParams;
use super::contour_run_side::{SectionAt, open_run_rides_its_line};
use super::face::GenError;

/// The open runs of one operation that cuts no closed ring.
pub struct OpenRuns {
    /// At least one run rides its own line.
    centre_line: bool,
    /// The lines that are cut from beside.
    sided: Vec<Vec<Point2>>,
    /// Cutter radius plus stock to leave plus the path's tolerance.
    reach: f64,
}

impl OpenRuns {
    #[must_use]
    pub fn new(centre_line: bool, sided: Vec<Vec<Point2>>, p: &ContourParams) -> Self {
        Self { centre_line, sided, reach: p.tool_diameter * 0.5 + p.stock_to_leave + p.tolerance }
    }

    /// The picked open runs. `part` is the part's section: only a run with no
    /// part material beside it rides its line. Without it (picks on the
    /// stock) every run is cut from beside. A finish sequence (`bands`) moves
    /// its sided rides out band by band, past `reach`: beside one, nothing
    /// may cross.
    pub fn picked(runs: &[Vec<Point2>], p: &ContourParams, part: Option<&SectionAt>, bands: bool) -> Result<Self, GenError> {
        let mut sided = Vec::new();
        for run in runs {
            let on_line = part.map(|section| open_run_rides_its_line(run, p, section)).transpose()?;
            if on_line != Some(true) {
                sided.push(run.clone());
            }
        }
        Ok(Self::new(sided.len() < runs.len() && !(bands && !sided.is_empty()), sided, p))
    }

    /// Whether law (a) stands down for `path`, read at chord tolerance
    /// `tol`: every crossing in it is one centre-line pass over another. In
    /// doubt the law stays in force.
    #[must_use]
    pub fn may_cross(&self, path: &Toolpath, tol: f64) -> bool {
        if !self.centre_line || self.sided.is_empty() {
            return self.centre_line;
        }
        let crossed = crate::verify::verify_crossed_pairs(path, tol);
        !crossed.is_empty() && crossed.iter().flatten().all(|&i| self.clear_pass(&path.moves, i, tol))
    }

    /// Whether the whole pass of move `i` - the feeds around it up to the
    /// next rapid, so its leads too - stays farther from every sided line
    /// than that line's own ride.
    fn clear_pass(&self, moves: &[Move], i: usize, tol: f64) -> bool {
        let feed = |m: &&Move| m.kind == MoveKind::Feed;
        let (before, after) = moves.split_at(i);
        before.iter().rev().take_while(feed).chain(after.iter().take_while(feed)).all(|m| {
            m.chords(tol).into_iter().all(|(a, b)| {
                let mut walls = self.sided.iter().flat_map(|line| line.windows(2));
                walls.all(|w| segment_gap(a, b, w[0], w[1]) > self.reach + tol)
            })
        })
    }
}

#[cfg(test)]
#[path = "contour_open_cross_tests.rs"]
mod tests;

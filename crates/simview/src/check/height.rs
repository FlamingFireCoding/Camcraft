//! The position that `camcraft-sim check` knows (#7967): which moves of
//! the program feed along Z from or to an X, Y or Z position that the run
//! cannot know. X, Y and Z are each not known before the first move, after
//! a G28, G30 or G53 move in an offset with no `--wcs`, and after a change
//! to or from such an offset. An axis is known again after a linear G0 or
//! G1 line in G90 that states it.
//! Provenance: RS-274/NGC (NISTIR 6556) for the modal words G90/G91, G2/G3,
//! G92 and the canned cycles; the bookkeeping is ours.

use super::program::{code, g_words, has_axis};

/// The modal state of the program text, and whether X, Y and Z are known.
pub struct Heights<'a> {
    source: &'a [&'a str],
    /// The count of source lines that the modal state has read.
    read: usize,
    absolute: bool,
    arc: bool,
    cycle: bool,
    /// A G92 at an unknown axis: no later word of that axis gives its position.
    shifted: [bool; 3],
    /// `[X, Y, Z]` not known before the move.
    unknown: [bool; 3],
    /// `[X, Y, Z]` that a reference move or a change of offset took to a place that this run cannot
    /// know, and that no later word states. The start of the program is not in it.
    lost: [bool; 3],
    /// The end of the last move was such a place.
    after_lost: bool,
}

impl<'a> Heights<'a> {
    /// The state before the first move: X, Y and Z are not known.
    #[must_use]
    pub fn new(source: &'a [&'a str]) -> Self {
        Self { source, read: 0, absolute: false, arc: false, cycle: false, shifted: [false; 3], unknown: [true; 3], lost: [false; 3], after_lost: false }
    }

    /// Read the modal words through NC `line`. `false`: the line is before
    /// one already read (a loop or a subprogram), so its state is not known.
    fn read_to(&mut self, line: usize) -> bool {
        if line < self.read {
            return false;
        }
        for l in self.source.iter().take(line).skip(self.read) {
            let text = code(l);
            for g in g_words(l).into_iter().filter(|g| g.fract() == 0.0) {
                match g as i64 {
                    90 => self.absolute = true,
                    91 => self.absolute = false,
                    0 | 1 => self.arc = false,
                    2 | 3 => self.arc = true,
                    73 | 76 | 81..=89 => self.cycle = true,
                    80 => self.cycle = false,
                    92 => {
                        for (k, ax) in ['X', 'Y', 'Z'].iter().enumerate() {
                            if has_axis(&text, *ax) {
                                self.shifted[k] |= self.unknown[k];
                            }
                        }
                    }
                    _ => {}
                }
            }
        }
        self.read = self.read.max(line);
        true
    }

    /// Whether the next move starts at an X, Y or Z that a reference move or a change of offset lost.
    /// A post can state X and Y on one line after `G53 G0 Z0` and Z on the next one: that next
    /// line still starts from a Z that this run cannot know.
    #[must_use]
    pub fn starts_lost(&self) -> bool {
        self.lost.contains(&true)
    }

    /// Take the next move, on NC `line`. `feed`: it is a linear feed.
    /// `start_lost`: its start is a point that the run cannot know; `lost`:
    /// its end is. Returns whether the move is a feed that can go along Z
    /// while X, Y or Z is not known (including when `lost` itself holds).
    pub fn take(&mut self, line: usize, feed: bool, start_lost: bool, lost: bool) -> bool {
        if start_lost {
            self.unknown = [true; 3];
            // After a reference move only its own axes are lost, and they are noted already.
            if !self.after_lost {
                self.lost = [true; 3];
            }
        }
        self.after_lost = lost;
        let in_order = self.read_to(line);
        let here = self.source.get(line.wrapping_sub(1)).copied().unwrap_or_default();
        let text = code(here);
        let reference = g_words(here).iter().any(|g| [28.0, 30.0, 53.0].contains(g));
        let z_word = has_axis(&text, 'Z');
        let any_unknown = self.unknown.iter().any(|u| *u);
        let blind = (any_unknown || lost) && feed && (!in_order || z_word || self.cycle || reference);
        let words = ['X', 'Y', 'Z'].map(|ax| has_axis(&text, ax));
        if lost {
            self.unknown = [true; 3];
            let all = !words.contains(&true);
            for (gone, word) in self.lost.iter_mut().zip(words) {
                *gone |= all || word;
            }
        } else if !in_order {
            // The modal state is not known, so no word of the line can be read.
            self.lost = [false; 3];
        } else if in_order && self.absolute && !(self.arc || self.cycle || reference) {
            for (k, word) in words.into_iter().enumerate() {
                if word && !self.shifted[k] {
                    (self.unknown[k], self.lost[k]) = (false, false);
                }
            }
        }
        blind
    }
}

#[cfg(test)]
mod tests {
    use super::Heights;

    /// The blind flag of each `(line, feed, start_lost, lost)` move of `text`.
    fn flags(text: &str, moves: &[(usize, bool, bool, bool)]) -> Vec<bool> {
        let source: Vec<&str> = text.lines().collect();
        let mut h = Heights::new(&source);
        moves.iter().map(|&(line, feed, start_lost, lost)| h.take(line, feed, start_lost, lost)).collect()
    }

    #[test]
    fn a_feed_along_z_is_blind_until_a_g90_line_states_x_y_and_z() {
        // The first feed has no known start; the rapid on line 3 states X, Y and Z.
        let text = "G90\nG1 Z5. F300.\nG0 X0. Y0. Z30.\nG1 Z8.\nG91 G28 Z0.\nG90\nG0 X10. Y0.\nG1 X20.\nG1 Z8.\nG1 Z5.\n";
        let moves = [
            (2, true, false, false),
            (3, false, false, false),
            (4, true, false, false),
            (5, false, false, true),
            (7, false, true, false),
            (8, true, false, false),
            (9, true, false, false),
            (10, true, false, false),
        ];
        // Line 8 is a level feed: it states no Z. Line 9 states Z, so line 10 is known.
        assert_eq!(flags(text, &moves), [true, false, false, false, false, false, true, false]);
    }

    #[test]
    fn an_axis_that_a_reference_move_took_is_lost_until_a_word_states_it() {
        let lost = |text: &str, moves: &[(usize, bool, bool)]| {
            let source: Vec<&str> = text.lines().collect();
            let mut h = Heights::new(&source);
            moves.iter().map(|&(line, start_lost, lost)| (h.starts_lost(), h.take(line, false, start_lost, lost)).0).collect::<Vec<_>>()
        };
        // Z is lost on the line after X and Y too, and X and Y were never lost.
        let text = "G90\nG53 G0 Z0.\nG0 X1. Y1.\nG0 X1. Y1. Z5.\nG0 X2.\nG53 G0 Z0.\nG0 Z5.\nG0 X3.\nG30\nG0 Z5.\nG0 X3. Y1.\nG0 X4.\n";
        let moves = [(2, false, true), (3, true, false), (4, false, false), (5, false, false), (6, false, true), (7, true, false), (8, false, false), (9, false, true), (10, true, false), (11, false, false), (12, false, false)];
        assert_eq!(lost(text, &moves), [false, true, true, false, false, true, false, false, true, true, false]);
        // A change of offset loses all three, and an increment finds none.
        assert_eq!(lost("G90\nG0 X1. Y1. Z5.\nG55 G0 X1. Y1.\nG91 G0 Z5.\nG90 G0 Z5.\nG0 X2.\n", &[(2, false, false), (3, true, false), (4, false, false), (5, false, false), (6, false, false)]), [false, false, true, true, false]);
    }

    #[test]
    fn a_missing_x_or_y_and_a_skipped_reference_feed_stay_blind() {
        let no_y = "G90\nG91 G28 X0. Y0. Z0.\nG90\nG0 X10.\nG0 Z30.\nG1 Z8.\n";
        let moves = [(2, false, false, true), (4, false, true, false), (5, false, false, false), (6, true, false, false)];
        assert_eq!(flags(no_y, &moves), [false, false, false, true]);

        let g53 = "G90\nG0 X10. Y0. Z30.\nG53 G1 Z-60. F300.\n";
        assert_eq!(flags(g53, &[(2, false, false, false), (3, true, false, true)]), [false, true]);
    }

    #[test]
    fn a_z_word_in_g91_a_cycle_or_after_a_blind_g92_does_not_give_the_height() {
        assert_eq!(flags("G91\nG0 X0. Y0.\nG1 Z-5.\nG1 Z-5.\n", &[(2, false, false, false), (3, true, false, false), (4, true, false, false)]), [false, true, true]);
        let cycle = "G90\nG0 X0. Y0.\nG81 X0. Y0. Z-5. R2. F100.\nG80\nG1 Z-6.\nG1 Z-7.\n";
        assert_eq!(flags(cycle, &[(2, false, false, false), (3, true, false, false), (5, true, false, false), (6, true, false, false)]), [false, true, true, false]);
        let shifted = "G90\nG0 X0. Y0.\nG92 Z0.\nG1 Z-5.\nG1 Z-6.\n";
        assert_eq!(flags(shifted, &[(2, false, false, false), (4, true, false, false), (5, true, false, false)]), [false, true, true]);
        // A line before one already read: its modal state is not known.
        assert_eq!(flags("G90\nG0 X0. Y0. Z5.\nG1 X1.\n", &[(3, true, false, false), (2, true, false, false)]), [false, true]);
    }
}

//! The cut ahead of the playhead, while the playback worker is idle (the
//! module law of `play_worker`).
//! Provenance: our own; the chunk that follows its time is the worker's.

use std::time::Duration;

use super::{lock, Shared, CHUNK_MAX};
use crate::play::{settle_frac, Clock, FieldPlay};

/// The time target of a chunk that is cut ahead: a new request waits for it.
const AHEAD_TARGET: Duration = Duration::from_millis(8);

/// Whether the picture of `pos` is the one asked for, and it is published.
fn idle(shared: &Shared, pos: (usize, f64), published: Option<(usize, f64)>, total: usize) -> bool {
    let same = |a: (usize, f64), b: (usize, f64)| (a.0, a.1.to_bits()) == (b.0, b.1.to_bits());
    published.is_some_and(|p| same(p, pos))
        && lock(&shared.req).is_some_and(|g| {
            let k = g.target.min(total);
            !g.stop && same((k, settle_frac(k, total, g.frac)), pos)
        })
}

/// Cut ahead while nothing is asked for; `false` when no more is to be cut.
pub(super) fn cut_ahead(shared: &Shared, play: &mut FieldPlay, published: Option<(usize, f64)>, now: Clock) -> bool {
    let mut chunk = 1usize;
    while idle(shared, (play.at(), play.frac()), published, play.total()) {
        let t0 = now();
        if !matches!(play.cut_ahead(chunk), Ok(true)) {
            return false;
        }
        let dt = now().saturating_sub(t0);
        chunk = if dt < AHEAD_TARGET / 2 { chunk.saturating_mul(2).min(CHUNK_MAX) } else if dt > AHEAD_TARGET { (chunk / 2).max(1) } else { chunk };
    }
    true
}

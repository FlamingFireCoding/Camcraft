## #10167 - Bound thread-bore wall grants at entry and anchor manifold floods against radius drift

- **What was decided:**
  - `thread_opening::wall_facets` runs for all valid `ThreadBore` entries (both through bores via `exit` and blind bores via `opening_floor`), rejecting vertical wall seeds whose span starts at or above `top - WALL_BAND` (and requiring any spanning seed to either end at `<= top + WALL_BAND` or reach deep below `top`), rejecting non-cylindrical cone facets (`r_max - r_min > CHORD_CREDIT`) as seeds, and locking manifold flood joins to stay within `CHORD_CREDIT` of the component seed's radius `seed_r`.
  - `SolidIndex::hits_lo` (`wall_other`) skips all vertical walls (`vertical_wall_reach.is_some()`) regardless of `exit.is_some()`, so blind bores follow the same `thread_walls` connectivity gate as through bores.
  - `ThreadBore::wall_on` adds an upper vertical cutoff (`hi > top + WALL_BAND && lo >= top - WALL_BAND`) and `at_top` (mirroring `at_exit`: on-circle vertices of non-vertical entry facets must stay `<= top + WALL_BAND`).
  - `thread_rims::note_thread_break_through_gouges` only rewrites `Warning::Gouge` into `Warning::ThreadBreakThroughGouge` when the cutter portion below `floor_z` hits facets at or below `floor_z + 1e-6`, leaving upper-plate gouges above `entry_z` as plain `Warning::Gouge`.
  - `operation::stamp` salts all internal `OpParams::Thread { external: false, .. }` (`thread-bore-upper-feature-entry-10167`) so blind caches also re-judge once.
- **Why:**
  - Bounding seeds only on `exit` and skipping `wall_other` only for `exit.is_some()` left blind bores unguarded and allowed upper plates above `top` to pass on long-flute or overhanging cuts; checking per-edge step size during flooding would still allow a multi-ring slow cone to creep past `CHORD_CREDIT`, whereas comparing against `seed_r` caps total radial drift across any chain of rings.
- **Considered and dropped:**
  - Checking per-edge radial delta `|r(i) - r(k)| <= CHORD_CREDIT`: rejected because a finely subdivided slow cone drifts across many rings past `CHORD_CREDIT`.
  - Filtering `thread_rims::note_thread_break_through_gouges` by `entry_z` alone: rejected because a cut dipping below `floor_z` can still gouge steel only above `floor_z`; re-running `solid_hits_threaded` on the trimmed below-floor cutter and facets at `<= floor_z` directly identifies the offending steel without touching passing ops.
- **Cost to change later:**
  - Self-contained inside `sim::verify` (`thread_opening`, `thread_bore`, `solid_index`) and `app::operation` (`thread_rims`, `stamp`, `generate`, `kept_rejudge`); updating the `CHORD_CREDIT` drift or break-through predicate is a localized edit plus a new stamp salt.

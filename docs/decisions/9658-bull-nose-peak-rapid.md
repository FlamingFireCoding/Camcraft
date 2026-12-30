## #9658 - Lower each cut column by the cutter profile at its radial offset

**Decided.**
1. `Rest` computes `Cutter::judged(cx.tool, cx.cutter)` once in `Rest::new` and replaces `Rest::clears` with `Rest::clears_at(&self, c: &Cut, q: Point2) -> Option<f64>`, returning `Some(z + self.cutter.lift_at(d.min(r)))`.
2. `Cut` carries endpoint tip heights `(za, zb)` instead of one chord-wide `span`: flat chords and arcs behave identically (`za == zb`), while straight sloped feeds linearly interpolate `Cut::z_at(q)` at the closest point on the chord (`Cut::z_hi_within` bounds the rapid capsule sweep; the height search reads its own list of planes, see "The merge with #9327" below).
3. `#3704` saved-path salt (`crates/app/src/operation/stamp_9658.rs`) invalidates only non-flat cutters (`tip_height() > 0.0 || pilot_band() > 0.0`) whose cuts fall below `stock_top_z` (excluding modes `Undercut | Radial | Rotary | Revolve` and `own_law`). The 7 affected saved stamps in `examples/catalog/{2d/edge-work/edge-work.camproj,multiaxis/five-axis/five-axis.camproj,3d/rough-finish/rough-finish.camproj}` and `LEGACY_AUTOMATIC_STAMP` in `crates/app/tests/deburr_cache_stamp.rs` were renewed.

**Why.** Every rest-column query (`surface_under`, `less_partial`, `surface_steps`, `hidden`, `hidden_span`) and quadtree pruning in `rapids_capsule` assumed each cutting chord cleared its full tool-radius disc down to tip Z. A ball nose or corner-radius bull nose leaves an uncut peak up to `z + cutter.lift_at(dist)`. On Circular jobs with Retract links below that peak (`#9658`), `Verify` reported ok and posted a rapid through solid stock. Collapsing sloped straight feeds to `z0.max(z1)` also caused false `RapidInStock` convictions above already-cleared slope portions; storing `(za, zb)` on `Cut` avoids both defects. Pre-#9658 saved programs generated for non-flat tools below `stock_top_z` could carry stale "ok" verdicts, so `stamp_9658` forces regeneration before posting while leaving flat end mill and open-air caches valid.

**Details.**

- `surface_under` keeps `best = top`, walks `z_min`-ascending chords from `CutIndex::near`, updates `best = best.min(z)` from `clears_at`, and breaks once `c.z_min() >= best` (valid because `lift_at >= 0.0`, even though `z + lift_at` is no longer monotone with `z_min`).
- `surface_steps` collects `(move_idx, z)` from `clears_at`, sorts by `(move_idx asc, z asc)`, and retains only strictly decreasing heights below `stock_top_z` so `Steps::before(upto)` matches `surface_before(q, upto)`.
- `hidden::uncut` (with its `c.z_min() <= top` early exit), `hidden_in_annulus` (`partial` scan), and `hidden_span::hidden_column` read `clears_at` (and `c.z_min()` / `c.z_max()`).
- `cut_read::CutRead` is the one reader of the cut height over a square, for `rapids_capsule` (in the outline) and `sliced_stock_capsule` (past it). See "The merge with #9590 and #9419" below.
- `rapids` reads a sample as `main` does, at the lift of the ring inward. Where a cut lowered the column of that sample and the cutter has a lift in the band, the finding stays only when the cutter is in the stock at the sample, at the middle of the band, or at the first point of the stock, each at its own lift. `plunge_depth` reads `rapids::footprint_bands` at the own radius of each sample.
- App compatibility coverage pins `bull_nose_peak_retract_rapid_is_refused_and_controls_post` (`crates/app/tests/circular_ring_links.rs`), `ball_and_bull_nose_3d_finish_jobs_post_cleanly_at_normal_stepovers` (`crates/app/tests/operations/shaped_waterline.rs`), and `rest_milling_posts_cleanly_for_ball_and_bull_nose_at_normal_stepovers` (`crates/app/tests/remachining/rest_plate_crossing.rs`).

**The merge with #9590 and #9419.** `main` got a second capsule read (#9590, `sliced_stock_capsule.rs`: metal past the sliced outline) and a read of the upright cuts with each cut half a cell smaller (#9769, #9419, `rapid_stack_lean_sure.rs`). Both took a cut as clear down to its tip plane, as #9658 found it in the other laws. They now read the same cut height.

- **One reader with the question as its parameter**, not two pairs of functions. `CutRead::wider` says how much wider than its cutter a cut counts at each height: 0 for the read in the outline, where the point at the middle of a square decides, and one gouge tolerance past the outline, where the smallest square that no single cut covers is refused. The slack of one gouge tolerance was there at the rim already; for a flat end nothing changes.
- **The direction of each value.** A square is dropped when the highest that the cut leaves in it is not over the lowest that the cutter of the rapid stands in it. So the cut is read at its highest tip and at the lift of the farthest point, and the rapid at the lift of the nearest point. A cut that is read too low hides a peak. A cut that is read too high refuses a good rapid.
- **A rapid beside its own cut** within `wider` is proved by the two tips alone: no point is farther from the cut than from the rapid by more than that. Without this a ball is refused in its own slot, because its lift near the rim rises faster than the smallest square can follow.
- **The march of `rapids`** refused a ball or a bull nose in its own slot in three places: past the sliced outline, over an edge of the stock, and in a round stock (upright or on its side). `main` at `6d95cef175` posts these (the new pins, run on it), but it also passes a ball 0.1 mm under its own slot there. The re-read above is for them. It can only take away a finding on a column that a cut lowered; an uncut column keeps the reading of `main`.
- **The neck law (#9716)** proves a slope at its high end only, and a pin of `main` says so. `kerf_left.rs` keeps that with `Cut::z_max`; the finer height on a slope of point 2 is not used there.
- Dropped: an adapter with the tip plane of a cut (lift 0). It compiles and each older pin passes, but a peak past the outline then has no finding.

**The merge with #9327.** `main` finds the height at which the part ends over a point by a new search on the planes of the cuts, and pins it on walls with no lids (`open_mesh.rs`).

- This branch sorts the cuts by the deeper end of a slope, and it read the search on the highest end so far in that order. One plunge from over the part to under it then hid each plane between its ends. On a closed part each cut's own section still held the point. On walls with no lids a rapid through the stock had no finding. The two pins of `main` found this.
- **Now the search has a list of its own** (`Planes`): the higher end of each cut, as `main` reads them. `Rest::open_cuts` leaves out each cut whose tip at the point is not over the highest plane that holds it. The surface, its steps, the neck law and the leaning stack take their cuts from there, so that they have one answer.
- `drop_blocked_hits`, the search that `surface_steps` had for itself, is not necessary with this and is taken out.
- Dropped: to test each cut at its own plane only. Under walls with no lids there is no section, so a cut below the part counts as one that cleared the column.

**Considered and dropped.**

- Lifting `Cut` Z globally by corner radius in `move_cuts`: false positives everywhere inside the flat/center zone, because lift depends on radial distance to each queried column `q`.
- Keeping chord-wide `span = z0.max(z1)` on sloped straight feeds: caused false `RapidInStock` over cleared portions of a slope (`sloped_ball_cut_candidate_rapid_over_cleared_slope_is_clean`).
- Salting all toolpaths globally: unnecessary cache churn on flat end mills and above-stock rapid moves.

**Limits.** `island_holds` slices model islands at the interpolated tip height `z = c.z_at(q)` (and at the higher end of each cut in `island_threshold`). `Clearance` / `Sweep` / `Finish` laws read `Rest::surface_before` or `Rest::surface_steps` and inherit this fix automatically. Reversible within `crates/sim/src/verify/{cut_index,cut_read,island_threshold,rest,hidden,hidden_span,kerf_left,rapid_stack_lean_sure,rapids,rapids_capsule,sliced_stock_capsule,reach_points,sample_batch,reach_reference,wide_reach}.rs` and `crates/app/src/operation/stamp_9658.rs`.

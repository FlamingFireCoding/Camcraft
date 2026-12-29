## #9658 - Lower each cut column by the cutter profile at its radial offset

**Decided.**
1. `Rest` computes `Cutter::judged(cx.tool, cx.cutter)` once in `Rest::new` and replaces `Rest::clears` with `Rest::clears_at(&self, c: &Cut, q: Point2) -> Option<f64>`, returning `Some(z + self.cutter.lift_at(d.min(r)))`.
2. `Cut` carries endpoint tip heights `(za, zb)` instead of one chord-wide `span`: flat chords and arcs behave identically (`za == zb`), while straight sloped feeds linearly interpolate `Cut::z_at(q)` at the closest point on the chord (`Cut::z_hi_within` bounds the rapid capsule sweep, and `prefix_max_z` preserves monotone binary search in `island_threshold`).
3. `#3704` saved-path salt (`crates/app/src/operation/stamp_9658.rs`) invalidates only non-flat cutters (`tip_height() > 0.0 || pilot_band() > 0.0`) whose cuts fall below `stock_top_z` (excluding modes `Undercut | Radial | Rotary | Revolve` and `own_law`). The 7 affected saved stamps in `examples/catalog/{2d/edge-work/edge-work.camproj,multiaxis/five-axis/five-axis.camproj,3d/rough-finish/rough-finish.camproj}` and `LEGACY_AUTOMATIC_STAMP` in `crates/app/tests/deburr_cache_stamp.rs` were renewed.

**Why.** Every rest-column query (`surface_under`, `less_partial`, `surface_steps`, `hidden`, `hidden_span`) and quadtree pruning in `rapids_capsule` assumed each cutting chord cleared its full tool-radius disc down to tip Z. A ball nose or corner-radius bull nose leaves an uncut peak up to `z + cutter.lift_at(dist)`. On Circular jobs with Retract links below that peak (`#9658`), `Verify` reported ok and posted a rapid through solid stock. Collapsing sloped straight feeds to `z0.max(z1)` also caused false `RapidInStock` convictions above already-cleared slope portions; storing `(za, zb)` on `Cut` avoids both defects. Pre-#9658 saved programs generated for non-flat tools below `stock_top_z` could carry stale "ok" verdicts, so `stamp_9658` forces regeneration before posting while leaving flat end mill and open-air caches valid.

**Details.**

- `surface_under` keeps `best = top`, walks `z_min`-ascending chords from `CutIndex::near`, updates `best = best.min(z)` from `clears_at`, and breaks once `c.z_min() >= best` (valid because `lift_at >= 0.0`, even though `z + lift_at` is no longer monotone with `z_min`).
- `surface_steps` collects `(move_idx, z)` from `clears_at`, sorts by `(move_idx asc, z asc)`, and retains only strictly decreasing heights below `stock_top_z` so `Steps::before(upto)` matches `surface_before(q, upto)`.
- `hidden::uncut` (with its `c.z_min() <= top` early exit), `hidden_in_annulus` (`partial` scan), and `hidden_span::hidden_column` read `clears_at` (and `c.z_min()` / `c.z_max()`).
- `rapids_capsule::highest` bounds the cut height over a square of half-diagonal `hd` using `c.z_hi_within(p, hd) + cutter.lift_at((dist(p, chord) + hd).min(tool_r))`; `along_cut` uses `c.z_hi_within(p, (d_seg + hd).min(d) + margin) + cutter.lift_at(...)`. Clamping radial offset to `cx.tool.radius` avoids `probe_outline::rise_to`'s `> radius + 1e-9` fallback to `0.0`.
- `rapids::footprint_bands` provides `(point, rad, inner)` so `rapids` (`band_hit`) and `plunge_depth` match `Rest::clears_at`'s exact-point curve on prior cuts below `stock_top_z` without losing `inner`-ring protection against vertical stock walls (`!in_stock(inner)` or `q_mid` drop).
- App compatibility coverage pins `bull_nose_peak_retract_rapid_is_refused_and_controls_post` (`crates/app/tests/circular_ring_links.rs`), `ball_and_bull_nose_3d_finish_jobs_post_cleanly_at_normal_stepovers` (`crates/app/tests/operations/shaped_waterline.rs`), and `rest_milling_posts_cleanly_for_ball_and_bull_nose_at_normal_stepovers` (`crates/app/tests/remachining/rest_plate_crossing.rs`).

**Considered and dropped.**

- Lifting `Cut` Z globally by corner radius in `move_cuts`: false positives everywhere inside the flat/center zone, because lift depends on radial distance to each queried column `q`.
- Keeping chord-wide `span = z0.max(z1)` on sloped straight feeds: caused false `RapidInStock` over cleared portions of a slope (`sloped_ball_cut_candidate_rapid_over_cleared_slope_is_clean`).
- Salting all toolpaths globally: unnecessary cache churn on flat end mills and above-stock rapid moves.

**Limits.** `island_holds` slices model islands at the interpolated tip height `z = c.z_at(q)` (and at `prefix_max_z` in `island_threshold`). `Clearance` / `Sweep` / `Finish` laws read `Rest::surface_before` or `Rest::surface_steps` and inherit this fix automatically. Reversible within `crates/sim/src/verify/{cut_index,rest,hidden,hidden_span,rapids_capsule,reach_points,sample_batch,reach_reference,wide_reach}.rs` and `crates/app/src/operation/stamp_9658.rs`.

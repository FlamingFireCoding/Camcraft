## #9658 - Lower each cut column by the cutter profile at its radial offset

**Decided.**
1. `Rest` computes `Cutter::judged(cx.tool, cx.cutter)` once in `Rest::new` and replaces `Rest::clears` with `Rest::clears_at(&self, c: &Cut, q: Point2) -> Option<f64>`, returning `Some(z + self.cutter.lift_at(d.min(r)))`.
2. `Cut` carries endpoint tip heights `(za, zb)` instead of one chord-wide `span`: flat chords and arcs behave identically (`za == zb`), while straight sloped feeds linearly interpolate `Cut::z_at(q)` at the closest point on the chord (`Cut::z_hi_within` bounds the rapid capsule sweep; the height search reads its own list of planes, see "The merge with #9327" below).
3. `#3704` saved-path salt (`crates/app/src/operation/stamp_9658.rs`) invalidates each operation whose cuts fall below `stock_top_z`, with each cutter (excluding modes `Undercut | Radial | Rotary | Revolve` and `own_law`). The saved stamps were renewed in 16 catalog projects (`cargo xtask catalog`), in `examples/first-4axis-part.camproj` and `examples/first-router-part.camproj` (each saved stamp was first shown to be the digest without this salt; nothing else in the two files changed), and in the pins of `deburr_cache_stamp.rs`, `contour_auto_level.rs` and `open_chain_side_compat.rs`. Example projects that `main` reads as stale already are left as they are.

**Why.** Every rest-column query (`surface_under`, `less_partial`, `surface_steps`, `hidden`, `hidden_span`) and quadtree pruning in `rapids_capsule` assumed each cutting chord cleared its full tool-radius disc down to tip Z. A ball nose or corner-radius bull nose leaves an uncut peak up to `z + cutter.lift_at(dist)`. On Circular jobs with Retract links below that peak (`#9658`), `Verify` reported ok and posted a rapid through solid stock. Collapsing sloped straight feeds to `z0.max(z1)` also caused false `RapidInStock` convictions above already-cleared slope portions; storing `(za, zb)` on `Cut` avoids both defects. Pre-#9658 saved programs generated for non-flat tools below `stock_top_z` could carry stale "ok" verdicts, so `stamp_9658` forces regeneration before posting while leaving open-air caches valid. A flat end mill was left out at first. It is in now, because the disc of a rapid straight down is read whole (see "The two reviews" below), and that can hold a flat end that had a clean verdict.

**Details.**

- `surface_under` keeps `best = top`, walks `z_min`-ascending chords from `CutIndex::near`, updates `best = best.min(z)` from `clears_at`, and breaks once `c.z_min() >= best` (valid because `lift_at >= 0.0`, even though `z + lift_at` is no longer monotone with `z_min`).
- `surface_steps` collects `(move_idx, z)` from `clears_at`, sorts by `(move_idx asc, z asc)`, and retains only strictly decreasing heights below `stock_top_z` so `Steps::before(upto)` matches `surface_before(q, upto)`.
- `hidden::uncut` (with its `c.z_min() <= top` early exit), `hidden_in_annulus` (`partial` scan), and `hidden_span::hidden_column` read `clears_at` (and `c.z_min()` / `c.z_max()`).
- `cut_read::CutRead` is the one reader of the cut height over a square, for `rapids_capsule` (in the outline) and `sliced_stock_capsule` (past it). See "The merge with #9590 and #9419" below.
- `rapids` reads a sample as `main` does, at the lift of the ring inward. Where a cut lowered the column of that sample and the cutter has a lift in the band, the band is read again at points that each have their own lift. What that can lose, and what stands behind it, is in "The two reviews" below.
- App compatibility coverage pins `bull_nose_peak_retract_rapid_is_refused_and_controls_post` (`crates/app/tests/circular_ring_links.rs`), `ball_and_bull_nose_3d_finish_jobs_post_cleanly_at_normal_stepovers` (`crates/app/tests/operations/shaped_waterline.rs`), and `rest_milling_posts_cleanly_for_ball_and_bull_nose_at_normal_stepovers` (`crates/app/tests/remachining/rest_plate_crossing.rs`).

**The merge with #9590 and #9419.** `main` got a second capsule read (#9590, `sliced_stock_capsule.rs`: metal past the sliced outline) and a read of the upright cuts with each cut half a cell smaller (#9769, #9419, `rapid_stack_lean_sure.rs`). Both took a cut as clear down to its tip plane, as #9658 found it in the other laws. They now read the same cut height.

- **One reader with the question as its parameter**, not two pairs of functions. `CutRead::wider` says how much wider than its cutter a cut counts at each height: 0 for the read in the outline, where the point at the middle of a square decides, and one gouge tolerance past the outline, where the smallest square that no single cut covers is refused. The slack of one gouge tolerance was there at the rim already; for a flat end nothing changes.
- **The direction of each value.** A square is dropped when the highest that the cut leaves in it is not over the lowest that the cutter of the rapid stands in it. So the cut is read at its highest tip and at the lift of the farthest point, and the rapid at the lift of the nearest point. A cut that is read too low hides a peak. A cut that is read too high refuses a good rapid.
- **A rapid beside its own cut** within `wider` is proved by the two tips alone: no point is farther from the cut than from the rapid by more than that. Without this a ball is refused in its own slot, because its lift near the rim rises faster than the smallest square can follow.
- **The march of `rapids`** refused a ball or a bull nose in its own slot in three places: past the sliced outline, over an edge of the stock, and in a round stock (upright or on its side). `main` at `6d95cef175` posts these (the new pins, run on it), but it also passes a ball 0.1 mm under its own slot there. The re-read above is for them. It takes away a finding only on a column that a cut lowered; an uncut column keeps the reading of `main`. On such a column it lost a hold of `main` for a rapid straight down, see "The two reviews" below.
- **The neck law (#9716)** proves a slope at its high end only, and a pin of `main` says so. `kerf_left.rs` keeps that with `Cut::z_max`; the finer height on a slope of point 2 is not used there.
- Dropped: an adapter with the tip plane of a cut (lift 0). It compiles and each older pin passes, but a peak past the outline then has no finding.

**The merge with #9327.** `main` finds the height at which the part ends over a point by a new search on the planes of the cuts, and pins it on walls with no lids (`open_mesh.rs`).

- This branch sorts the cuts by the deeper end of a slope, and it read the search on the highest end so far in that order. One plunge from over the part to under it then hid each plane between its ends. On a closed part each cut's own section still held the point. On walls with no lids a rapid through the stock had no finding. The two pins of `main` found this.
- **Now the search has a list of its own** (`Planes`): the higher end of each cut, as `main` reads them. The surface, its steps, the neck law and the leaning stack take their cuts from `Rest::open_cuts` and ask `Rest::opened`, so that they have one answer.
- `drop_blocked_hits`, the search that `surface_steps` had for itself, is not necessary with this and is taken out.
- Dropped: to test each cut at its own plane only. Under walls with no lids there is no section, so a cut below the part counts as one that cleared the column.

**The merge with #10002.** `main` now reads an upright rapid after a leaning cut in law (d7), but only the metal that law (d) does not see. It takes that border from `Rest::surface_before`, so the border moved with #9658 from the tip plane of a cut to the end of its cutter, in the two laws together. The random test of #10002 had the tip plane in its own metal and failed at one ball job that law (d) names now. It asks the end result for an upright rapid now: with 0.4 mm of any metal in its way, law (d) or law (d7) names it. No code of the law changed.

**The two reviews of `ce881bace6`.** They found that the finer height lost holds of `main`, and held good programs. Two rules now close the two classes.

1. **A hold of `main` is taken back only where a read with no gap says that the way is clear.** The samples of the march have gaps between them. `main` read a slope at its high end and each band at its inner lift, and those two errors hid the gaps in some jobs. With the right heights the gaps showed: a rapid straight down went into a wall of an earlier level, up to 3.45 mm deep, or into the edge of the stock.
   - A rapid straight down now gets the capsule read that a sideways one had. It reads the whole disc.
   - A round stock and a bar have no capsule read, so 32 points of the band are read there, not 3.
   - Where the shape of a cut is not known (a tool that leans, or a tip that the context does not state: `Cut::sure`), a slope stays at its high end as on `main`. The second read of a band is then not used, and not for a rapid that leans.
2. **One height decides for a cut at a point, for the stock and for the part: the height that the cut leaves there** (`Rest::opened`). The part was asked at the tip of the cut. Beside a ball on a slope the part stands over the tip and under the ball, so each true cut was dropped and the stock stayed too high.
   - The section at the highest plane of the path under that height answers, so no new plane is cut. Between two planes the top of the part over the point answers where it is one plain block.
   - Where neither knows, the reading of `main` stays: a slope cleared down to its high end when the part is open there. So a flat end is not held on a long slope over a part.
   - In a capsule read each cut in reach is asked at a point, not the last one alone. "The chords ascend in Z" is true for level cuts only.
- `plunge_depth` (advice, holds no post) reads an uncut band at its inner lift, as `main` does. Where a cut lowered a point of the band, it is read in 8 steps, each point at its own lift, and the deepest counts; between a lowered point and an uncut one a search finds where the uncut stock starts. It named less than the true bite before. One look at the rim alone is not enough: a ball leaves the stock top standing at the rim of a deep cut, and the whole band then counted as uncut. A second level of 2.5 mm was named as 2.97 mm so (`the_shell_switch_sends_the_pocket_to_the_offset_engine`).

**Measured** with `crates/sim/tests/reach_laws/rapid_field.rs`: random jobs of 1 to 5 feeds, some over a finished level, and one rapid, set near the height where it just touches. The field has its own profile of each tool (flat, bull, ball, cone, flat-tip taper, roundover) and takes, at each point of a 0.05 mm grid, the lowest place of each feed and of the rapid. A hit is metal more than 0.05 mm deep. `main` is `3e20eb7b8d`, with the same seeds.

| Jobs | Held by both | Freed, real hit | Freed, no hit | Newly held, real hit | Newly held, no hit | Real hits missed: `main` | here |
|---|---|---|---|---|---|---|---|
| 24000 straight down | 14272 | **0** | 88 | 2344 | 247 | 2344 | 0 |
| 6000 across, level or slanted | 3644 | **0** | 11 | 543 | 91 | 543 | 0 |
| 4800 of both, over a part | 2798 | **0** | 11 | 495 | 86 | 495 | 0 |

"No hit" has the jobs that are clear and those less than 0.05 mm deep. In 4200 more jobs the cuts are of a tool that leans. The field does not measure these; none that `main` holds is freed. The reviewed head freed 44 jobs with a real hit in the same set, 43 of them straight down.

- Dropped: the capsule read only for a dive that starts over the stock. A dive from lower goes through the same metal.
- Dropped: a finer height on a slope (the lowest place in reach, not the nearest). It would free a few more good jobs, but each bound over a square would need it too, and a bound that is too low lets a rapid through metal.

**The reported program and #8946.** `main` now gives a held 2D program out with its links over the clearance plane, when that posts. The reported Circular program is such a one: the plan crosses at Z 7.2, under the peak at Z 8, and is held. Alone it now posts with the links at Z 20 and the same cuts. `bull_nose_peak_retract_rapid_is_refused_and_controls_post` reads the plan in a pattern folder, where no link is lifted, and also pins the lifted program. The control programs must not be lifted, so that a wrong refusal cannot hide behind the lift.

**Considered and dropped.**

- Lifting `Cut` Z globally by corner radius in `move_cuts`: false positives everywhere inside the flat/center zone, because lift depends on radial distance to each queried column `q`.
- Keeping chord-wide `span = z0.max(z1)` on sloped straight feeds: caused false `RapidInStock` over cleared portions of a slope (`sloped_ball_cut_candidate_rapid_over_cleared_slope_is_clean`).
- Salting all toolpaths globally: unnecessary cache churn on operations over the stock.

**Limits.**

- A slope is read at its place nearest to the point. The tool was lower at a place farther down the slope that still reaches the point, so the height errs high. In the random jobs above, 5 rapids with more than 0.05 mm of air (0.24 mm at most) are held that `main` passes.
- A mesh that is not one closed shell has no known top between two planes of the path. There a cut counts as before #9658, so a ball on a slope of such a mesh can be held where it is clear.
- Metal narrower than some hundredths of a millimetre can pass, as in `rapids_capsule` before.

`Clearance` / `Sweep` / `Finish` laws read `Rest::surface_before` or `Rest::surface_steps` and inherit this fix automatically. Reversible within `crates/sim/src/verify/{cut_index,cut_read,island_threshold,rest,hidden,hidden_span,kerf_left,rapid_stack_lean_sure,rapids,rapids_capsule,sliced_stock_capsule,reach_points,sample_batch,reach_reference,wide_reach}.rs` and `crates/app/src/operation/stamp_9658.rs`.

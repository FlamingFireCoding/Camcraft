## #9658 - Lower each cut column by the cutter profile at its radial offset

**Decided.**
1. `Rest` computes `Cutter::judged(cx.tool, cx.cutter)` once in `Rest::new` and replaces `Rest::clears` with `Rest::clears_at(&self, c: &Cut, q: Point2) -> Option<f64>`, returning `Some(z + self.cutter.lift_at(d.min(r)))`.
2. `Cut` carries endpoint tip heights `(za, zb)` instead of one chord-wide `span`: flat chords and arcs behave identically (`za == zb`), while straight sloped feeds linearly interpolate `Cut::z_at(q)` at the closest point on the chord (`Cut::z_within` bounds the rapid capsule sweep; the height search reads its own list of planes, see "The merge with #9327" below).
3. `#3704` saved-path salt (`crates/app/src/operation/stamp_9658.rs`) invalidates each operation whose cuts fall below `stock_top_z`, with each cutter (excluding modes `Radial | Rotary | Revolve` and `own_law`). The saved stamps were renewed in 16 catalog projects (`cargo xtask catalog`), in `examples/first-4axis-part.camproj` and `examples/first-router-part.camproj` (each saved stamp was first shown to be the digest without this salt; nothing else in the two files changed), and in the pins of `deburr_cache_stamp.rs`, `contour_auto_level.rs` and `open_chain_side_compat.rs`. Example projects that `main` reads as stale already are left as they are.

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
   - The capsule read does not see the metal between a round stock and its mesh, so 32 points of the band are read there, not 3. A bar that lies has both: the capsule read up to its true height, and the 32 points (see "The review of `60483476c9`").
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

"No hit" has the jobs that are clear and those less than 0.05 mm deep. In 4200 more jobs the cuts are of a tool that leans. The field does not measure these; none that `main` holds is freed in this set. That is no proof for the class, see "The second review of `a945a78e3b`". The reviewed head freed 44 jobs with a real hit in the same set, 43 of them straight down.

- Dropped: the capsule read only for a dive that starts over the stock. A dive from lower goes through the same metal.
- Dropped then, and taken now for a point only (see "The review of `60483476c9`"): a finer height on a slope, the lowest place in reach and not the nearest.

**The review of `60483476c9`: a height is a number, also at an edge.** The part was "not known" at each edge of a facet, in line with a crest, at an end wall, and for each mesh that is not one closed shell. There no cut counted, and right programs of 3D Finish did not post. Two questions had one answer. They are separate now:

1. **Where does the search for the part start?** `ColumnTops::over`. It can still say `Unsure`. That costs time only.
2. **Does the part keep the column?** `ColumnTops::highest`: the highest facet over the point or within 0.0001 mm of it. It is a number at each edge. A facet with no area in the plan is left out, because the facets beside it have the same points.

| What | The height that is used |
|---|---|
| The part, closed shells of any number | the highest facet. Under a slab, or with two bodies, it is the top of them all |
| The part, an open mesh | the same, but only where it is the top of the mesh. Else the point is open from the first plane of the path over the facet that leaves it open, and what is under that plane stands. Walls with no lids have metal with no facet over it. No new plane is cut |
| A cut a little under the part | it counts up to the gouge tolerance: a pass of a finish is under the part by up to its own tolerance. `first_open` and `opened` have the same limit |
| A cut on a slope, at a point | the lowest place of the cutter in reach (`Cut::lowest_at`). Each place of the tool took the stock down to its own height, so each place that is tried is a true bound. A square keeps its high bound |
| The raw stock (`Rest::raw_top`) | a bar that lies, over a part mesh that is no coarser than promised: its true height. A mesh of closed shells whose model is at full fidelity: its highest facet. Never under a closed part that stands out of it |

**Where the code is not sure of metal it takes the higher value**, and a height that is too high can only hold a rapid:

- an open part, a stock mesh that is open, coarse or of unknown fidelity (its model is deleted or changed; `VerifyContext::stock_mesh_exact`), a declared shape that is no bar: the one flat top of the context, as on `main`;
- an open part mesh with no plane of the path over the facet: the cut does not count, and the high end of a slope is asked as on `main`;
- the cut of a tool that leans, or of a tip that is not stated: the high end of a slope. The move in hand is read so too now (`Rest::known`); it was read as upright.

A lying bar: `main` now has a capsule read of its own for the metal of a bar (#9421). It stays beside the read of the outline, and a rapid straight down gets it too. The read of the outline and the march take the true height of the bar. The law for a leaning rapid (`rapids_posed_bar`) read an earlier cut of a ball at its tip plane, which is the fault of #9658. It reads the height that the cutter left there now.

**Stamps.** The word `cut-column-dive-disc-and-lean-top-9658` is new against `main`, so each cache that `main` saved under the stock top is stale one time. It changed with the review of `a945a78e3b`: a verdict of that head can be wrong for an upright rapid beside a leaning cut. An undercut is in it now: no cut clears stock in that law, but its rapids straight down get the read of the whole disc. A bar that lies is higher than its mesh, so its own word (`stamp_9335.rs`) is a new one too.

**Measured** with `crates/sim/tests/reach_laws/edge_field.rs`: rapids and dives in line with edges, crests, walls and rims, or with their rim there. Its judge is plane geometry and has no code of the laws. A hit is more than 0.05 mm of metal, clear is more than 0.05 mm of air. The three trees ran the same seeds: 0 to 59, 1000 to 1299, 20000 to 20499 and 30000 to 30499, the last two not used before. `main` is `9bc86e1250`, the head before is `60483476c9`.

| Set | Jobs | Real hits | Hits that pass: `main` / head before / **now** | Clear, `main` passes, held: head before / **now** | Clear, held: `main` / head before / **now** |
|---|---|---|---|---|---|
| part with slopes | 1360 | 502 | 5 / 0 / **0** | 9 / **0** | 299 / 227 / **70** |
| the same, no floor facets | 1360 | 499 | 6 / 0 / **0** | 10 / **1** | 247 / 242 / **69** |
| two bodies | 1360 | 455 | 6 / 0 / **0** | 16 / **0** | 309 / 273 / **42** |
| flat face with diagonals | 1360 | 491 | 44 / 0 / **0** | 0 / **0** | 62 / 54 / **54** |
| lying bar | 1360 | 429 | 14 / 0 / **0** | 16 / **0** | 369 / 383 / **73** |
| upright round | 1360 | 417 | 28 / 0 / **0** | 0 / **0** | 54 / 45 / **45** |
| stock with a sloped top | 1360 | 490 | 19 / 0 / **0** | 18 / **1** | 457 / 472 / **66** |
| `rapid_field`: down, across, over a part | 7200 | 4912 | 759 / 0 / **0** | 2 / **2** | 19 / 15 / **10** |

The four that are left: in two the rim of the tool touches a wall or the side of the stock to the last digit. The other two are slanted rapids of `rapid_field`. The law reads a slanted rapid at its lower end over its whole length, as on `main`; read so, the cone of seed 7049 is 0.01 mm in metal. In 2400 more jobs with cuts of a leaning tool, with no measured depth, none that `main` holds is freed. That is no proof for the class either.

Real programs: 216 Parallel finishes (2 balls, 4 parts, 3 stepovers, 3 angles, retract 0.2, 0.5 and 1 mm under the stock top), and the same with the floor facets of the part left out. The lines of `main` and of the head before are those of the review, with `main` at `6ae7380146`.

| Part | Programs | Post: `main` / head before / **now** | Post with a hit: `main` / head before / **now** | Clear, `main` posts, held: head before / **now** | `main` holds, posts: head before / **now** |
|---|---|---|---|---|---|
| closed | 216 | 113 / 92 / **113** | 0 / 0 / **0** | 21 / **0** | 0 / **0** |
| no floor facets | 216 | 113 / 61 / **113** | 0 / 0 / **0** | 51 / **0** | 0 / **0** |

**A tool that leans.** The second reading of a leaning rapid (`rapids_posed`) samples the axis of the tool. `main` read each earlier cut there at its tip plane, and a bar by its one top. With the right height of the cut alone, a swarf program on a lying bar did not post any more (`setup_align_multiaxis`): its rapid goes away over the side of the bar, with 0.01 mm of air. The quick gate found it. The sample has two readings now:

- the reading of `main` (`Rest::tips_before`) holds as before. The samples do not see the flank, so this hold is not taken back. Tried and dropped: to take it back where an earlier cut took the sample. That freed 46 of 274 real hits on a block and 6 of 277 on a bar;
- each cut at the height that its cutter left, under the true top of the stock at the point. A sample that an earlier leaning cut went through (`posed_cuts`) is air. This adds a hold only for metal at the axis.

Measured with `reach_laws/leaning_bar.rs`: a leaning ball makes 1 to 3 cuts and leaves with a rapid. Its judge is plane geometry too. A hit is more than 0.05 mm of metal; clear is proved to have less than 0.02 mm. `main` is `9bc86e1250`.

| Stock | Jobs | Hits | Hits that pass: `main` / **now** | Hits that `main` holds, pass | Clear | Clear, held: `main` / **now** | Clear, `main` passes, held |
|---|---|---|---|---|---|---|---|
| lying bar | 1000 | 277 | 19 / **14** | **0** | 646 | 217 / **216** | **1** |
| block | 600 | 274 | 117 / **114** | **0** | 275 | 24 / **24** | **0** |

The one clear job (seed 695) has between 0.002 and 0.02 mm of metal, and the law has a tolerance of 0.01 mm. The hits that pass are an older gap: on a block only the axis is sampled (up to 0.38 mm deep here), and on a bar the exact read (#9421) looks only under the way of the tip. Tried and dropped: to let that read go along the flank. It needs up to one minute for one rapid.

**A pointed drill beside a lying bar.** `lying_round_cutter_9335` had a drill of 118 degrees and rows for "0.1 mm in the bar" that are true for a flat end only: the rim of that drill is 1.8 mm over its tip, where the bar is 1 mm narrower. `main` held those by the one flat top. The test has a flat drill now, so each row is what it says, and the pointed drill has its own test with the clear row.

- Dropped: "not known holds" with a longer list of exceptions. Each edge would need its own.
- Dropped: to take the highest facet of an open mesh with no question. A wall with no lid has metal beside it that no facet covers.

**The review of `a945a78e3b`: an upright rapid beside the cut of a leaning tool.** The column reads the cut of a leaning tool as the cut of an upright one. On the side away from the lean that is too low: the metal is still there. On a lying bar and under a sloped top, `main` read one flat top, and that covered a part of the error. The true top of the stock (`Rest::raw_top`) took the cover away, and rapids that `main` held went through metal.

- **The rule** (decision of the lead on #9739): where a cut whose shape is not known is near, the one top of `main` stays, unless the rapid itself leans. A rapid is free only where the surface is known. The price is that clear rapids of a lying bar stay held, about as on `main`.
- It is in three places: the march (`rapids.rs`, `true_top`), the capsule read of the bar (`Ground::OneTop`), and the question to the part (`Rest::opened`: the section at the high end of the cut decides alone, and no plane under the threshold counts).
- Tried and dropped: the rule in the march only, as the review proposed it. On the bar it still freed 4 real hits of 2902 (0.32 to 0.72 mm deep), at almost the same price (1646 clear rapids held, and 1649 now).

Measured with `reach_laws/upright_after_lean.rs`: a leaning tool makes cuts, stands up, and an upright rapid follows. The generator and the judge are a rebuild from the text of the review, not its own files. A hit is more than 0.05 mm of metal, with the tool 0.05 mm narrower; clear is more than 0.03 mm of air. `main` is `fe1a30ec9e`.

| Set | Jobs | Hits | Hits that pass: `main` / `a945a78e3b` / **now** | Hits that `main` holds, pass: `a945a78e3b` / **now** | Clear | Clear, held: `main` / `a945a78e3b` / **now** | Clear, `main` passes, held: `a945a78e3b` / **now** |
|---|---|---|---|---|---|---|---|
| lying bar | 6000 | 2902 | 60 / 158 / **48** | 107 / **0** | 2560 | 1548 / 925 / **1649** | 50 / **101** |
| block | 1800 | 897 | 49 / 40 / **40** | 0 / **0** | 776 | 223 / 236 / **236** | 13 / **13** |
| sloped top | 3000 | 1471 | 27 / 60 / **23** | 37 / **0** | 1283 | 974 / 352 / **1030** | 28 / **57** |
| lying bar, over a part | 2000 | 959 | 51 / 66 / **49** | 15 / **0** | 843 | 405 / 294 / **421** | 10 / **16** |
| block, over a part | 2000 | 981 | 78 / 77 / **77** | 0 / **0** | 873 | 225 / 234 / **234** | 9 / **9** |
| sloped top, over a part | 1000 | 473 | 18 / 21 / **18** | 3 / **0** | 446 | 265 / 104 / **274** | 7 / **10** |

The hits that still pass are older than this change: `main` passes them too.

**The second review of `a945a78e3b`: tools that lean, law (d) alone and the chain of laws.** Its jobs have a depth, and they correct this file. Law (d) alone did free real hits that `main` holds there: 35 in 8000 jobs with leaning cuts and an upright rapid, and 247 in 6000 jobs where the rapid leans too. The laws that the app asks after it ((d6), (d7) and the second read of #1091) hold all of them, so no program posts with one.

- An upright rapid beside a leaning cut is now the work of law (d) itself: the one top of `main` stays there (the rule above).
- **For a rapid that leans, law (d7) owns the class.** Law (d) reads the axis of such a tool and the true top of the stock, and it can free a hit that `main` holds. This is on purpose: law (d7) reads the whole tool against the solid. `leaning_chain::a_rapid_in_metal_beside_a_leaning_cut_is_named` pins one job of each kind through the chain.
- The hold at the tips of the earlier cuts (`Rest::tips_before` in `rapids_posed`) had no test in this crate. `leaning_bar::a_hit_that_only_the_tip_planes_hold_is_held` is one.
- **Limit: the law holds a few clear upright rapids that `main` passes.** The review counts 174 of 30000 jobs, 154 of them with 0.06 mm of air or less, and at most 0.39 mm (a cone of 90 degrees). The same change finds 918 real hits that `main` passes.

**The pre-read of `bed0fa57f8`: four more places where the surface is not known.** In each, `main` held a rapid and this change freed it, with metal in its way. Each is read as on `main` again, and none got a finer rule.

| Place | The metal that passed | Now |
|---|---|---|
| A point over an inner facet of an open part mesh, under the first plane of the path that leaves the point open | 2.5 mm in walls with no lid | the column is open from that plane up, and not from the facet |
| A lying bar with a part mesh that is coarser than promised, or of unknown error, and stands out of the bar | 0.3 mm of the true part | the one top of the context. `sloped` had this limit, and the bar did not |
| The tip planes of `Rest::tips_before`, with a cut under a roof of the part | up to 0.28 mm in the stock over the roof, in law (d) alone | a cut under the plane where the part ends does not count |
| A form mill whose outline ends a hair (here 0.0000003 mm) under the radius of the tool, which the tool table permits | 0.74 mm beside a cut on a slope | no lift is known at its rim, so its cuts are not `Cut::sure`, and a slope stays at its high end |

- `reach_laws/known_surface.rs` has one pin for each. All four fail on `bed0fa57f8`.
- A concave arc that starts straight up has a lift that is at most 0.027 mm too low, and the same on `main`. No dive into metal passes with it, so nothing changes there. It is in the pin of the form mill.
- Two clear rapids stay held, before and now: a leaning ball straight back through its own slot over such a roof, and a dive 0.5 mm over the cut of that arc on a slope of 45 degrees.
- The word of `stamp_9658.rs` stays. No build with the head before was merged, and each cache that `main` saved under the stock top is stale one time already.

Measured again with the same seeds on `main` (`b42ec19825`) and with the repair. The numbers of `bed0fa57f8` are those of the tables above, and it ran again for the sets "no floor facets" and `rapid_field`. No hit that `main` holds passes in any set.

| Set | Jobs | Hits | Hits that pass: `main` / before / **now** | Clear | Clear, held: `main` / before / **now** | Clear, held by `main`, free: before / **now** |
|---|---|---|---|---|---|---|
| upright after a lean, lying bar | 6000 | 2902 | 60 / 48 / **48** | 2560 | 1548 / 1649 / **1649** | 0 / **0** |
| the same, block | 1800 | 897 | 49 / 40 / **40** | 776 | 223 / 236 / **236** | 0 / **0** |
| the same, sloped top | 3000 | 1471 | 27 / 23 / **23** | 1283 | 974 / 1030 / **1030** | 1 / **1** |
| the same, the three over a part | 5000 | 2413 | 147 / 144 / **144** | 2162 | 895 / 929 / **929** | 1 / **1** |
| `edge_field`, no floor facets (an open mesh) | 1360 | 499 | 6 / 0 / **0** | 804 | 247 / 69 / **82** | 179 / **166** |
| `edge_field`, the other six | 8160 | 2784 | 116 / 0 / **0** | 4109 | 1550 / 350 / **350** | 1201 / **1201** |
| `rapid_field`, seeds 0 to 399 of three kinds | 7200 | 4878 | 727 / 0 / **0** | 1515 | 26 / 11 / **11** | 17 / **17** |

- The price is 13 clear rapids in the open mesh, which `main` holds too.
- For a flat or sloped stock and a lying bar with leaning cuts, the finer height frees almost nothing, as decided above. The peak of the issue and its control programs are free as before (`circular_ring_links.rs`).

**The time of one rapid.** One rapid with little air over many passes of a taper needed more than 10 s. Two things took the time, and no answer changes with either:

- The profile of a taper or of a form mill is split from its drawn outline, and each read of a height made that split again. `Lift` holds it, made one time.
- A slope is searched for its lowest place over a point (`Cut::lowest_at`), also where the cut is higher than one that was read before. `Cut::over` finds that first, from the lowest tip in reach.

Eight rapids over 1176 feeds of a ball taper need 25 s, and 100 s before (the slowest one 4.6 s, and 25 s before). `main` needs 0.06 s, because it reads each cut at its tip plane. The rest is the height search itself; #10385 has it.

A ball finish with a low retract (9840 moves, a closed part of 41612 facets, 240 rapids at Z9.6 under a stock top of Z10) needs 37 s, and 174 s before. `main` needs 26 s. With the retract over the stock top it needs 8 s, and 22 s on `main`. The findings are the same before and now.

Tried and dropped: to ask a smaller square only for the cuts that can be under the rapid in it. It gave 2 percent.

**The reported program and #8946.** `main` now gives a held 2D program out with its links over the clearance plane, when that posts. The reported Circular program is such a one: the plan crosses at Z 7.2, under the peak at Z 8, and is held. Alone it now posts with the links at Z 20 and the same cuts. `bull_nose_peak_retract_rapid_is_refused_and_controls_post` reads the plan in a pattern folder, where no link is lifted, and also pins the lifted program. The control programs must not be lifted, so that a wrong refusal cannot hide behind the lift.

**Considered and dropped.**

- Lifting `Cut` Z globally by corner radius in `move_cuts`: false positives everywhere inside the flat/center zone, because lift depends on radial distance to each queried column `q`.
- Keeping chord-wide `span = z0.max(z1)` on sloped straight feeds: caused false `RapidInStock` over cleared portions of a slope (`sloped_ball_cut_candidate_rapid_over_cleared_slope_is_clean`).
- Salting all toolpaths globally: unnecessary cache churn on operations over the stock.

**Limits.**

- A slanted rapid is read at its lower end over its whole length, as on `main`.
- An upright rapid beside the cuts of a leaning tool: the shape of such a cut is not known to the column. It is read as the cut of an upright tool with its tip at the high end, which can be too low on one side and too high on the other. So the one top of `main` stays there, and most clear rapids of a lying bar are held (the table above). A follow-up can give such a cut its true surface.
- The shank and the holder law reads a column that a cut opened as clear up to the sky, also over the flutes. `opened` opens more columns beside a slope than `main`, so that law can name fewer moves (2580 for 2593 in the example of the review; the program stays refused). The follow-up is #10385.
- A level rapid back over its own shallow slot of a ball or a bull nose can be held with some tenths of a millimetre of air. The follow-up is #10385.
- The flank of a leaning tool in a stock that is no bar is not read; only its axis is. `main` has the same.
- Beside a cut on a slope a square of the plan is read at the nearest place of the cut, so its height errs high. The point in its middle is read at the lowest place, and that decides.
- A cut that passes under a separate slab clears the stock on the slab, when the section at the height of the cut is open there. `main` has the same, seen with a flat end.
- Past the sliced outline of a stock that leans, the smallest square is refused when the part is at the plane under the height of the cut. This is by reading only; no program shows it.
- Metal narrower than some hundredths of a millimetre can pass, as in `rapids_capsule` before.

`Clearance` / `Sweep` / `Finish` laws read `Rest::surface_before` or `Rest::surface_steps` and inherit this fix automatically. Reversible within `crates/sim/src/verify/{column_top,raw_top,rapids_posed,rapids_posed_bar,posed_cuts,cut_index,cut_read,island_threshold,rest,hidden,hidden_span,kerf_left,rapid_stack_lean_sure,rapids,rapids_capsule,sliced_stock_capsule,reach_points,sample_batch,reach_reference,wide_reach}.rs` and `crates/app/src/operation/{stamp_9658,stamp_9335}.rs`.

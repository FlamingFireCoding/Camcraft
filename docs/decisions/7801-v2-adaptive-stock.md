## #7801 - V2 2D Adaptive: stock to leave and stock above Top of Part

**Decided.** Under DEBUGGING V2 PATHS, 2D Adaptive (Spiral) leaves the stock
to leave on the walls, and plans its levels from the true stock top where the
stock stands over Top of Part. This is the first slice of #7801. Both options
work as they do for 2D Pocket (#7793), so the two kinds of V2 agree.

| Option | V2 | How |
|---|---|---|
| Stock to leave | planned | Each outline is moved in by it (`Region::offset`), and the recipe keeps the tool disc off the moved walls: the tool centre stays the tool radius plus the stock from the true wall, and the finish lap comes to that. `PocketParams::validate` refuses a negative one. |
| Stock above Top of Part | planned | The ladder starts at the stock top of the job (`Approach::stock_top`, the highest stock in the frame of the parameters), so no level takes more than one stepdown of stock. `validate` refuses a clearance or retract plane under that top by name. |

- 2D Adaptive has one stock to leave, on the walls. It has no field for a
  stock on the floor, on either planner.
- **An outline that the stock fills or splits is refused by name**, with its
  number in a job of several outlines (#7800). The move is made for each
  outline alone, so it cannot drop a small pocket without a word. Dropped:
  a move of all outlines at one time, which can.
- **The load is read over the true walls**: the stock to leave is stock, and
  a tool that came into it would read it. Dropped: reading it over the moved
  walls, which hides that stock. The two readings accept and refuse the same
  jobs in the probe; the measuring grid lies otherwise, so 2 of 75 paths get
  another spiral step. No law tells the two readings apart.
- The recipe gets the moved walls with no stock to leave, so the levels and
  the finish laps are those of that job (one job is pinned move for move).
- The authored cut window (Top of Part over Bottom of Part) is checked before
  the ladder is raised, as #7957 decided for 2D Pocket.
- The refusal of stock above Top of Part stays in `v2/pocket.rs` as the
  backstop of the raise: a ladder that does not start at the stock top is
  refused, never planned through the stock.
- The old planner keeps a level at Top of Part under raised stock; V2 steps
  from the stock top by the stepdown, as 2D Pocket does. So the first level
  of the old planner takes all the stock over Top of Part in one cut
  (`cut_levels_under`), and no level of V2 takes more than one stepdown.

**Still refused by name, under #7801.**

| Option | Why it is not in this slice |
|---|---|
| Conventional milling | The finish laps need the direction of the shared finish stage, which #7795 adds for 2D Pocket. A recipe PR changes no shared stage. |
| Helix pitch, pass start Inside | #7794 plans them for 2D Pocket first. |
| Plunge, Ramp, pre-drilled entry, the approach settings | The spiral recipe takes only a helix that is centred on its entry point (`RECIPE_ENTRY_OFF_SEED`). |
| Start picks | The entry choice of the kernel can hold a picked point; the pick is not wired and has no law yet. |
| Exit picks, pass start Outside, turning-point blends, corner relief, rest machining | Not studied for the spiral yet. |

**Stamp.** No salt. `settings_planned` now reads an Adaptive that leaves stock
as planned by V2, so its stamp gets the digest of the V2 choice
(`planner-v2-8181`): a path of the old planner that stayed current under V2
reads Stale there one time (pinned). Under the old planner no stamp changes.

**Laws.**

- motion `adaptive_v2::stock_tests`:
  `the_stock_to_leave_stays_on_the_wall_of_each_outline`,
  `the_stock_to_leave_is_the_job_of_the_walls_moved_in_by_it`,
  `the_stock_to_leave_hides_no_pocket`.
- app `planner_compare::adaptive::stock`:
  `v2_adaptive_leaves_the_stock_to_leave_on_the_wall`,
  `v2_adaptive_plans_its_levels_from_the_true_stock_top` (with both
  options), `v2_adaptive_refuses_a_window_upside_down_and_a_plane_under_the_stock_top`,
  `v2_adaptive_refuses_a_stock_to_leave_that_fills_the_pocket`,
  `an_adaptive_with_stock_to_leave_reads_stale_under_the_other_planner`.

The mutations and the numbers of the probe are in the PR.

**File sizes.** `adaptive_v2.rs` was at 400 lines. The outlines and their
place in a refusal move to `adaptive_v2_outlines.rs`.

**Cost to change later.** Low: one function of the motion module and one line
of the adapter.

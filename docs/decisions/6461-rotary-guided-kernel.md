## #6461 - Rotary Guided (1/5): the motion kernel

**What was decided**

1. **Stacked on #6299.** The kernel reads the #6288 cut-sense law
   (`rotary_flow_sense.rs`), which exists only on PR #6299. This branch
   starts from that PR's head (`d71414eeb`) with `origin/main` merged
   in, last at `dfa3c48c1` (**Overlapping issues stack**). PR #6356 (#6323)
   and PR #6335 (#6324) also change `rotary_flow_emit.rs`, but this slice
   needs neither, and a branch can stack on one parent only. Their lines
   and this branch's emitter lines do not touch, so this PR merges after
   them (`Merge after #6356`, `Merge after #6335`) and takes
   `origin/main` then.
2. **The kind name is passed in, and Rotary Flow keeps its words.** The
   shared checks get `*_as(kind, ...)` forms, and the plain forms keep
   the Rotary Flow words, so their calls in `rotary_flow.rs` do not
   change. The emitter gets `named(kind)`, the chord walk a `kind`
   field, and `prove_path` a `kind` argument (one changed line in
   `rotary_flow.rs`). Every Rotary Flow string stays byte
   for byte, and the Rotary Flow suite and its Lift digest pass
   unchanged.
3. **The largest ball-centre radius is read before the passes.** The
   lead limit and the agreement limit are stated at `rho_max`. The
   kernel reads it as the largest mesh radius of the facets over the
   area plus the ball radius. A ball at that radius clears every facet,
   and the push-out reaches it over the outermost vertex. So the value is
   the largest pushed-out centre radius within the chord margin, and a
   steep or disagreeing guide is refused before any pass is planned. The
   notes state the measured largest centre radius too.
4. **The default limits.** The steepness limit is the lead of an
   80-degree helix at `rho_max` (`2 pi rho_max / tan 80`). The agreement
   limit is 2 degrees of helix angle at `rho_max`, read over windows of
   one ball diameter. The pass cap is 4096. Each one can be stated
   (`min_lead`, `agree_deg`, `max_passes`).
5. **The stepover is measured on the pushed-out ball centres.** At each
   grid station (every half ball radius along the axis), the distance
   between neighbouring passes is measured normal to each of the two
   passes, and the larger value counts. Two translates in theta are not
   parallel on a twisted flank, so one tangent can under-read the gap.
   The next offset is the largest one before which EVERY offset holds
   the stepover to the pass before it, at every station. The search
   scans out from the pass in spans. A span is taken only when no
   centre moves more than a quarter of the stepover across it, and
   every centre at its midpoint stands within the chord margin of the
   chord between its ends; a span that fails is halved, down to the
   chord margin's arc at the outermost radius (where a jump in the
   ground is sampled as it is). Distance to a pass is convex along a
   chord, so no offset inside a taken span stands farther from the pass
   than its farther end plus about that margin. The scan stops at the
   first sample whose gap exceeds the stepover, and a safeguarded
   secant refines inside that bracket only. So a groove or a rise
   between two passes is visited, not stepped over (the chord on the
   far side of the turn never reads as "near" either). The family
   closes when the scan reaches the end of the turn.
6. **Uniform where it holds.** After the greedy family gives `N`, the
   uniform division `2 pi / N` (then `2 pi / (N + 1)`) is kept when it
   holds the stepover at every station, between each pass and every
   offset up to the next (the same scan). On a body of revolution it
   always holds (exactly so on a true revolution, and with `N + 1` on a
   faceted one). Otherwise the greedy, uneven offsets stay. The notes say
   which. On a cylinder the spacing where the passes run along the axis
   (a helix's 0-degree station) is therefore the uniform chord
   `2 R sin(pi / N)` at the ball-centre radius `R`, with `N` the least
   count that holds the stepover: the stepover rounded down to a whole
   division of the turn, not the stepover itself. The hand-change test
   pins that value within the chord tolerance, and that `N - 1` passes
   would stand wider than the stepover.
7. **A radius jump is refused, not split.** The issue allows a refusal
   or a Lift split. A jump means that the guide does not follow the
   flutes. A split program cuts the lands and the roots and leaves every
   wall, which looks like a finish and is not one. The law is that no two
   stations within half a ball radius of axial travel differ in radius by
   more than the ball radius. It is read on the grid row when the family
   takes it, and again on the walked centres. Air (a radial that meets no
   facet) still splits a pass with a Lift link, as the issue says.
8. **The equator contact reads a touch band.** After the push-out, every
   centre stands one chord margin past the ball radius. So the guard
   reads each face within the ball radius plus TWO margins, and refuses
   when any of those faces stands at or above the equator about the
   station radial (cosine from the tip below 1e-3). A single nearest
   point does not work: the push-out always leaves the floor nearest by
   float dust. Each radial wall that the family steps toward lands in
   that band, so a radial flank is refused by name there. A wall across
   the passes that the band does not catch is refused as "a wall the
   radial ball cannot finish" when the next offset cannot advance past
   the chord margin.
   The guard reads its faces from the field's axial station bins, so
   the bins keep the same touch band past their ends. Both come from
   one function (`touch_reach` in `rotary_guided_pass.rs`). The bins first kept only the push-out's
   one margin. A face between one and two margins past the window's end
   was then missed beside the last station's ball. The refusal test
   `a_contact_past_the_window_end_inside_the_touch_band_is_refused`
   pins that face. No other pinned output moved.
9. **The exit feeds out.** The last pass leaves along its radial at feed
   to the clearance cylinder (#6323's law). The last centre stands under
   stock that was never cut there.
10. **Held ends.** The passes always stop at the model's end planes (the
    area is the model's own axial extent). When stated stock goes on past
    an end by more than a tool diameter plus the tolerance (Rotary
    Parallel's #2343 reach), the notes name that end as held. The entry
    plunge at each end is at plunge feed.

**Why**

- Stacked on #6299 (1): the cut-sense law is the issue's own rule for
  the pass sense, and copying it would leave two laws to keep in step.
- The kind name passed in (2): one set of shared checks, emitter, walk
  and proof serves both kinds, and Rotary Flow's pinned words cannot
  drift.
- `rho_max` before the passes (3): the steepness and agreement limits
  must refuse before any pass is planned, and the bound read from the
  mesh never under-reads the pushed-out radius.
- The default limits (4): an 80-degree helix is where a radial ball
  pass stops being a finish and Rotary Contour's job starts; 2 degrees
  of helix angle is below what a picked edge's facet noise shows.
- Spacing on the centres with a first-crossing scan (5): the issue's
  review finding is that a developed-cylinder step spreads on a flank.
  A search that may step past a crossing can skip a groove or a rise
  between passes and leave it uncut, while every measured pass pair
  still reads within the stepover.
- Uniform where it holds (6): a body of revolution must space evenly
  (the issue pins it), and the same scan keeps the uniform family
  honest between its passes.
- The jump refused (7), the touch band (8): the radial pose proves only
  the ball centre; a pass that feeds down a wall, or a flank cut by the
  ball's side, is not proved and must not be posted (Prime Directive).
- The feed exit (9) and held ends (10): #6323's law and #2343's reach,
  so the kinds behave alike at their ends.

**Considered and dropped**

- Stacking on all three open PRs (one parent only), or waiting for them:
  the kernel needs only #6299.
- A wrapper that rewrote "Rotary Flow" into "Rotary Guided" in the
  returned errors: the kind name is passed in instead.
- A uniform `dtheta` from the developed cylinder at `rho_max`: on a
  steep flank it spreads the stepover by `1/cos(slope)` (the issue's own
  finding). The lobed-rotor test shows offsets tighter than that step.
- Splitting a jumping pass with Lift links (item 7).
- Growing the offset step by up to 2x while the gap stays under the
  stepover (the first search): it can step past a crossing and skip a
  groove between two passes. A test pins the groove case (red on that
  search, green on the scan).
- A scan at a fixed angle (a quarter stepover of arc at the outermost
  centre), or one that only bounds how far a centre moves between
  samples: a groove the ball wedges into has a sharp bottom in the
  centres, and two samples on its opposite walls can stand close
  together while the bottom between them is deeper than the stepover
  from the pass. Both stepped over the groove's bottom in the groove
  test. The midpoint's bend off the chord is what bounds the gap
  between samples.
- A looser bend than the chord margin: it would let the gap between
  samples exceed the stepover by that much. A tighter one costs rows
  on every pass. The suite's planning time rose by about a third.

**Line counts**

- New: `rotary_guided.rs` 360, `rotary_guided_twist.rs` 337,
  `rotary_guided_family.rs` 395, `rotary_guided_pass.rs` 225.
- `rotary_flow.rs` stays 513 lines (one line changed: the `prove_path`
  kind argument).
- `rotary_flow_pass.rs` (404 on main) and `rotary_flow_guard.rs` (471 on
  main) were over the 400-line law before this change and grew by the
  walk's `kind` field and the `prove_path` argument. They are split so
  both end under 400 lines, by a pure move with no behaviour change.
  The facet reach screen (`boxes_of`, `near`, `mesh_dist`) moved from
  `rotary_flow_pass.rs` to the new `rotary_flow_screen.rs`, and the
  pose and arc helpers (`center`, `axis_drift`, `arc_dev`, `pose_at`,
  `what`) moved from `rotary_flow_guard.rs` to the new
  `rotary_flow_guard_sweep.rs`. `rotary_flow_pass.rs` re-exports
  `boxes_of`, so every caller keeps its path. Line counts after the
  split: `rotary_flow_pass.rs` 364, `rotary_flow_screen.rs` 61,
  `rotary_flow_guard.rs` 393, `rotary_flow_guard_sweep.rs` 95.

**Cost to change later**

The limits are parameters with defaults, so a different default is a
change of one constant. The jump law and the touch band are one function
each in `rotary_guided_pass.rs`, and the band's reach is
`touch_reach` there. The kind's #6462 slice adds the operation and its MCP and CLI on top of `rotary_guided`, and does not touch these
laws.

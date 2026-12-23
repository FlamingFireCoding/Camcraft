## #8273 - Smoother 2D Pocket motion: arcs in the Zigzag closing ring, a tangent helix end, and G64 ON on Centroid

A Centroid CNC12 user reported uneven motion on a 2D Pocket (44 x 36 x 8,
corners R5, D6) at the helix entry and in the round corners. The issue
names four causes. This record covers parts 1, 2 and 4; part 3 (the 2D
Contour seam on the corner arc) is not in this change.

**Decided.**

1. **The Zigzag and Auto closing ring gets the ring arc fit**
   (`machining2d/pocket_emit.rs`). A closed pass of these strategies (the
   ring that removes the wall cusps) is fitted with `ring_fit` at
   `ARC_FIT_TOL`, as an Offset ring is. An open pass (the rows and their
   links) stays a line walk, so the rows do not change. The crossing law
   of #2240 (`post_crossing_free`) now runs on these walks too, as it runs
   on each other arc-fitted pocket walk: an arc that would cross another
   feed stays chords and the arc-output note says so. On the reported
   pocket the planar G1 moves under 0.5 mm fall from 384 to 56; seven of
   the eight corner arcs of each level stand, one is held by the crossing
   law.
2. **The helix tries the tangent centre first**
   (`machining2d/descent_helix.rs`). For each place where the orbit may
   close (the pass start, then the points along the first pass), the
   first centre tried is the one that ends the orbit along the next move:
   the first cut (a fitted walk's own tangent, `seg_dir`) at the pass
   start, or the link back to the pass start elsewhere. Left of that
   direction for a counter-clockwise orbit, right for a clockwise one. The
   eight fixed directions stay the fallback in their old order. Every
   Offset ring start of the reported pocket now ends tangent (180 deg in
   XY on main for the counter-clockwise orbit).
3. **Centroid: Smoothing writes `G64 ON` and `G64 OFF`**
   (`assets/posts/centroid-mill.cps`). An operation whose stream asks for
   smoothing (`PARAM Smoothing`, #616) gets `G64 ON` after its preamble
   and `G64 OFF` at its end. The CNC12 Mill Operator's Manual v4.20,
   section 12.23 (quoted on the issue): these words switch smoothing for
   the job and change no parameter. `G64 ON P1`..`P99` (a preset) is never
   written: it loads P220-P231, which stay after the job. The operations
   that ask for no smoothing (`app::smoothing::of`: drilling, tapping,
   threading, probing, facing, the lathe kinds) get neither word, as
   before.

**Why.** Short G1 moves and a reversal at the helix end make the control
slow down at each point, whatever its smoothing. Centroid's own smoothing
manual says that smoothing helps programs with many short moves, and that
2.5D work with long lines and arcs usually does not need it - so parts 1
and 2 come first, and part 4 makes the check box do what its name says.

**The deviation on Centroid is the control's.** Haas (G187 E) and
LinuxCNC (G64 P) write the asked deviation. `G64 ON` has no deviation
word; the control uses its own setting (P220 and the parameters after
it). The post states the asked deviation in a comment
(`SMOOTHING ROUGH 0.05 MM ASKED - G64 ON USES THE CONTROL TOLERANCE`).
The fixture check of #5773 still reads the asked deviation; a control
whose P220 setting is looser than the ask is the user's setting, as with
the old comment, which asked the operator to set the preset. A preset
number as a post option can come later.

**Dropped.**
- An arc fit on the rows: a row is straight, and a fit of the row links
  could bow a link across the rows.
- Flipping the orbit direction when only the other side has room: the
  helix direction is the user's setting (climb or conventional on the
  orbit). Where a row start stands on the wall, the orbit has room on one
  side only; there the end depends on the orbit direction, and a link
  back to the start can still reverse (Auto D10 R2: 98 deg, then the
  link). Those cases are printed by the pin, not pinned.
- Searching all along-pass points for a tangent centre before any fixed
  direction: it picks points farther along the pass, with a longer link
  back over the cut and the same reversal at the start.

**Changed behaviour.** Zigzag and Auto pockets with a round wall post
arcs in their closing ring (on every post), and more helix entries land on
another centre, so example catalog and golden readings of those
operations can move. Centroid programs with Smoothing on have `G64 ON` /
`G64 OFF` in place of the old comment.

**Pins.**
`machining2d::pocket_smooth_motion::the_zigzag_and_auto_closing_ring_cuts_its_round_corners_as_arcs`,
`machining2d::pocket_smooth_motion::the_helix_ends_tangent_to_the_first_cut_where_that_centre_has_room`
(camcraft-motion), and
`script_centroid_smoothing::a_smoothed_operation_runs_between_g64_on_and_g64_off`,
`script_centroid_smoothing::an_operation_without_the_ask_gets_no_smoothing_word_and_no_preset_is_written`
(camcraft-post `script_goldens`).

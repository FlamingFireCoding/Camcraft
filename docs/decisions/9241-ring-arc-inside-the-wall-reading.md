## #9241 - A 2D ring arc that bows past the verifier's reading of the wall posts as lines

**Decided.** The sided arc fit of the 2D rings (`arc_side::ring_fit`: 2D Pocket
Offset rings, Waterline and Auto, 2D Offset, and the rings fallback of 2D
Adaptive, on the old planner) reads each arc that it fits by how far the arc
bows off its chords toward the wall. An arc that bows more than the budget
posts as the lines of its own vertices: the points that the plan proved. The
rule is in `machining2d/arc_wall_bow.rs`:

- The bow of an arc on a chord is how far it stands off the chord, read at
  the larger of the arc's two end radii. It counts where the chord has the
  area on the side of the arc's centre (a hollow of the wall): there the arc
  bows toward the wall.
- A chord can itself stand inside the true offset: the area's offset chords
  its round joins at 0.005 mm. A chord is read as a join chord where the walk
  turns toward the wall at one of its ends (or an end has no neighbour) and
  its sagitta on the circle of the tool radius plus the leave is at most
  **0.006 mm**; that sagitta is added to the bow. A longer chord is an edge.
- The budget for the sum is **0.007 mm**. The verifier's gouge allowance is
  0.010 mm. Its solid law sweeps an arc as chords with a sagitta of 0.002 mm
  and widens them by that much, and an arc centre stands on a lattice of
  0.001 mm. 0.010 - 0.002 - 0.001 = 0.007.
- The lines must not be past the wall at a point by more than the arc that
  they replace. So an arc stays as it is: where it stands off a chord that
  has the area on the other side than its centre (round a boss the arc
  stands off its chords away from the wall; more than the path lattice,
  **1e-6 mm**); where one of its chords lies past its circle; where a vertex
  stands as far past its circle (from the smaller end radius) as the arc
  bows past the chord that is over the budget. Such an arc keeps the
  decision of `main`.
- Since round 4 of #9276 an arc can go back to lines in part, and the
  comparison is point by point. A chord between two vertices on the arc's
  circle or inside it lies inside the circle: its line is nowhere nearer the
  wall than the arc. The lines stand nearer the wall than the arc only on
  the two chords at a vertex that is past the circle, by at most as much as
  that vertex. That is a deeper cut only where a line is past the wall
  itself. An edge of the area's own offset follows the wall, but not to
  the last digit: measured, it can stand up to about 1.7e-6 mm past the
  wall along its length, on `main` as well. In job `30633-1` of the
  comparison the program of `main` has a line of 0.86 mm that stands
  1.45e-6 to 1.50e-6 mm past the wall from end to end, and 23 of its 321
  vertices at that level are 1e-6 to 5e-6 mm past it. Where an arc goes
  back to lines, the lines follow that edge. A chord of a round join is up
  to 0.005 mm past the wall, and so is an edge where it meets such a chord. So where a vertex more than 1e-6 mm past the
  circle has, among the two chords on each side of it, one with a sagitta of
  at most 0.006 mm on the circle of the tool radius plus the leave
  (whichever way the walk turns there: a join chord that two other edges cut
  short turns toward the wall at neither end), or one that is not known (the
  fit gives the rule two points of the walk past each end of a run, and
  none past the end of a pass that is not closed), the two chords at that
  vertex stay a piece of the arc of `main`, on to the next vertex on the
  circle each way. The other chords go back to lines. Where a chord over the
  budget is in such a piece, lines would not take its bow away, and the
  whole arc stays as on `main`.
- The arc note counts an arc that went back to lines once, in part or as a
  whole; its pieces that stay arcs are no fitted arcs of their own.
- A path keeps the fit of `main` as a whole where the crossing law acts on
  it (round 4 of #9276, `ring_arc_main.rs`). That law runs after the fit and
  gives an arc that crosses another feed back to its chords. Where a ring
  arc is lines, it reads other feeds than on `main` and can decide in
  another way: it kept an arc that `main` gives up, and that arc was
  0.0049 mm deeper at a wall point than the lines of `main` (job `34142-0`
  of the comparison; held on both sides). It could also give up an arc that
  `main` keeps, as a whole. So a path with a ring arc put back to lines is
  made a second time with the fit of `main`; where the crossing law gave an
  arc up in either of the two, the path of `main` is posted. This costs a
  second run of the emitter for such a path and for no other.
- The same second path decides for blended turns. A corner that `main`
  rounds and that stays sharp beside a walked arc is cut to its vertex, and
  that vertex can be one of a round join: 0.0010 mm deeper than `main` at a
  wall point in job `30306-0` of the comparison (held on both sides). So
  where the two paths tally their corners in different ways (the count of
  each verdict, or the largest corner rest), the path of `main` is posted.
  This compares tallies, not corner by corner; in the comparison the
  tallies differ in 4 of 253 changed jobs with blended turns.
- A piece that stays is the arc of `main`, and a line between vertices on
  or inside the circle needs no argument. A line through a vertex past the
  circle rests on reading the wall as the mesh that the area was offset
  from. That is an argument about the offset, not a proof of the offset
  code. What was measured, with the measure and its threshold, is in the
  pull request of this change (#9276, "Comparison with main").
- **Open point for the reviewer.** In the comparison of round 4 (6851
  jobs; wall points every 0.01 mm, the full cutter radius, the exact
  distance to the nearest feed move) 99 wall points in 4 jobs (`30633-0`,
  `30633-1`, `30260-0`, `30001-0`) read between 1e-6 and 1.7e-6 mm deeper
  than the program of `main` at the same point. No point reads more than
  2e-6 mm deeper. A second way of measuring (the moves sampled every
  2e-5 mm, nearest sample by brute force) gives the same values. At those
  points the arc of `main` is inside the wall and the line of this change
  is an edge of the offset as above. So "no deeper than `main`" holds at a
  threshold of 2e-6 mm and not at 1e-6 mm. A rule that holds it at 1e-6 mm
  is under "Considered and dropped" (a piece at every vertex past the
  circle).
- The side of the area is read chord by chord. The fit reads it on the first
  chord of a run that has one, and a run can have chords with the area on
  the other side.
- Under a radial stock to leave of **0.02 mm** or more no arc is read: the
  leave holds the bow, and the fit is the one of `main`.

- With blended turns (`blend_turns`) the corners of the walk are rounded
  after the fit. A vertex of an arc that went back to lines is judged as the
  fit had it (`ring_fit_held` names each; `fillet_corners_except` reads
  them). Where the walk as fitted had no corner (a vertex between two lines
  of one such arc, and an end of it where the arc ran on into its neighbour
  by less than the corner angle of the rounding, 0.5 degrees) the vertex
  stays sharp and is not counted as a corner. Where the fit had a corner
  that the fillet law refuses on the fitted pieces, that refusal stands and
  is counted as on `main`. Only a corner that the law rounds on the fitted
  pieces is rounded, on the lines. A corner arc at any other vertex would
  leave stock that the fitted arc did not leave: before this rule was added,
  up to 0.054 mm more than `main` at a wall point.
  A vertex is named by its pass and its index in the pass, not by its
  point: a pass can visit one point twice, and each visit keeps its own
  name (by the point, the second visit took the verdict of the first). The
  seam of a closed walk is never rounded; it is counted as read on the
  lines.

The path's arc note counts a held arc with the arcs that "could not be proved
inside the cutter-centre area", in the keep-out emitter too (an operation
with "Do not touch" picks, blended or not). The verifier, its allowance and
the fit tolerance do not change.

A program in which arcs go back to lines has more moves: one line for each
chord of the arc. Where the wall is meshed finely and many arcs are held, the
program can be several times as long (the largest seen: 6.4 times).

**Why.** The sided fit bounds the bow of an arc off its chords at the fit
tolerance, 0.01 mm. That is the whole allowance of the verifier, which then
has no room for its own chord reading. On the part of the issue (a boss whose
round wall is meshed at 0.5 mm chords, 3 mm tool, stock to leave 0) one arc
of each level stands 0.0091 mm past the wall. `verify` reports it as a cut
past the finish surface and the post is held. Each line of the same ring
stands at most 0.005 mm past the wall and is clean. The 3D twin of this
fault is #8881.

The fit does not know the walls. It has the walk and the area. A chord of the
walk is a move that the plan proved, so the bow of the arc off its chords is
what the arc adds, and lines take it away again.

**Considered and dropped.**

- Loosen the verifier, or its allowance. The verifier is right: the arc does
  stand that far past the wall.
- A lower fit tolerance for all rings. It gives fewer and shorter arcs on
  every job, also where the arcs are clean.
- Hold arcs round a boss too (over 0.005 mm), and hold an arc whatever its
  vertices do. A few more of 4200 random jobs posted. But in 4 of the 4200
  the lines stood deeper past the wall than the arc that they replaced (by
  0.000003 to 0.0017 mm; an earlier form of it, in 27 of 2100 jobs). No path
  may be deeper than the one of `main`.
- Compare the arc's largest bow with the farthest vertex only (the rule up
  to head `785601779c`). The two are different spots. In one job of a later
  check (`24032-1`: a wavy round boss, 1 mm tool, 2D Offset) `main` posts an
  arc that is 0.0002 mm past the wall at a spot where the lines were
  0.0020 mm past it: the vertex there is on a join chord, 0.0021 mm past
  the wall. A unit test pins that arc with its numbers.
- Put such an arc back to lines when `verify` would hold the arc anyway (a
  reading over 0.008 mm). It kept every newly posted job of a 249-job sample
  (73 of 73). But the reading is an estimate, and `main` posts arcs that
  stand up to 0.0098 mm past the wall, so "held anyway" is not proved.
- Keep every arc that has any vertex past its circle. Proved without the
  offset argument, but it kept 26 of those 73 newly posted jobs.
- Keep the whole arc where a vertex past its circle is beside a chord of
  join size. It kept 54 of the 73, and it held the job of #9241 itself
  again: one of its two arcs has a vertex 0.0016 mm past the circle beside a
  chord of 0.05 mm. With pieces, 72 jobs of that sample post that `main`
  holds, and the job of the issue posts.
- Put every chord with a vertex past the circle back to a piece of the arc,
  join chord or not. No offset argument is needed then, but 52 jobs of the
  sample post that `main` holds, for the 72 of the rule that was taken.
- Read the bow only, with no join chords, and keep each arc that has any
  vertex past its circle. The part of the issue stays held: its arcs have
  vertices a little past their circles.
- Fit a run again on the side of the most chords. It would change arcs in
  programs that post today; lines are what the plan proved.
- Pass the walls into the fit and measure each arc against them. This is the
  exact proof. It needs the part's section at each level in the emit code of
  three planners, in files that are at the 400-line limit. It is the better
  base for a later change (see below).

**Stamps.** `stamp_9241` adds a salt to the stamp of 2D Pocket (not Zigzag),
2D Offset and 2D Adaptive (not Trochoidal) with a radial stock to leave under
0.02 mm. Those go Stale once after an update. An operation with a leave of
0.02 mm or more, a Zigzag pocket, a Trochoidal adaptive and every other kind
keep their stamp. The scope is wider than the change in two cases, because
the stamp cannot see them: an operation of the new planner (which does not
use this fit), and a 2D Adaptive whose rings fallback is not taken.

The salt reaches 7 saved operations in 5 example projects (`first-router-part`,
and the catalog cases `2d/first-part`, `2d/adaptive-pocket`, `2d/qa-q01-plate`
and `multiaxis/indexed`). Each regenerates at this change to the moves that
main generates, so only their stamps are renewed; the saved moves and the
posted programs of the examples do not change.

**Refresh note.** `stamp_modules.rs` gets one line at its end, and `stamp.rs`
one call after the `stamp_9043` call. Other pull requests add lines at the
same places (`stamp_9073` and `stamp_9213` are on `main` since this branch
was cut). In a merge keep each line; each salt has its own scope, so the
order of the new calls among themselves is free, but it is part of the
digest: after the merge it must not change again. `stamp.rs` is over 400
lines on `main`, so the merged file must not be longer than the one of
`main` plus nothing: put the call on the line of an existing comment, as
this change does. This change does not touch the files of #8958 (the 3D
twin).

**Not covered.**

- An arc round a boss, an arc with a chord past its circle, an arc with
  chords on both sides that it stands off, and an arc whose chord over the
  budget has a vertex past its circle beside a short chord (or beside the
  end of a pass that is not closed) keep the decision of `main`. Where
  `verify` holds such an arc, the job is held as before. A ring's last arc
  could be read past the end of its pass, where the ring closes; that is not
  done.
- Lines in place of an arc leave up to the fit tolerance (0.01 mm) more
  stock at a wall point than the arc did: the arc stood that far past its
  chords, toward the wall.
- A wall whose mesh stands off the true model by more than the importer
  promised leaves less than 0.010 mm (`model_excess`); such a job can be held
  as on `main`.

**Follow-up (not filed).** #8958 holds the same kind of arc for the 3D
rings in `machining3d/ring_arc_hold.rs`, with the walls and the verifier
itself. One shared helper for both, with the part's section passed to the 2D
fit, would replace the bound of this change by a measurement and would cover
the arcs that this change leaves to `main`.

Two more, each with its own comparison against `main` (not filed):

- The limit "an arc with a chord that lies past its circle stays" is on the
  safe side and may not be needed: a chord past the circle has both ends
  past it, and the last limit reads those. Without it more of the jobs that
  stay held would post. It changes which jobs post, so it is not part of
  this change.
- The leave from which nothing is read (0.02 mm) is wider than needed: a
  budget of 0.007 mm plus the leave would keep arcs that are clear of the
  wall at a small leave.

**Cost to change later.** Low. The rule is one module of the motion crate
with its pins, two arguments of `ring_fit`, and one scoped salt. A change of
a bound moves paths, so it needs a new salt.

## #9241 - A 2D ring arc posts only when it is proved inside the verifier's reading of the wall

**Decided.** The sided arc fit of the 2D rings (`arc_side::ring_fit`: 2D Pocket
Offset rings, Waterline and Auto, 2D Offset, and the rings fallback of 2D
Adaptive, on the old planner) reads each arc that it fits against a bound on
how far the arc can stand past the wall. An arc over the bound posts as the
lines of its own vertices: the points that the plan proved. The bound is in
`machining2d/arc_wall_bow.rs`:

- The budget of an arc whose centre is on the area's side (a hollow of the
  wall) is **0.007 mm**. The verifier's gouge allowance is 0.010 mm. Its
  solid law sweeps an arc as inscribed chords with a sagitta of 0.002 mm and
  widens them by that much, and an arc centre stands on a lattice of
  0.001 mm. 0.010 - 0.002 - 0.001 = 0.007.
- The budget of an arc whose centre is on the wall's side (round a boss) is
  **0.005 mm**. There the swept chords stand inside the circle toward the
  wall, by up to their sagitta: 0.002 mm less is left.
- The depth of an arc is the worst sum, over the chords that it replaces, of
  the depth of the chord itself and the bow of the arc off the chord toward
  the wall. The radius is the larger of the two end radii.
- The depth of the chord itself is 0 on a straight edge of the area. A chord
  of a round join stands inside the true offset by its sagitta on the join's
  circle, whose radius is the tool radius plus the stock to leave. The
  offset chords its joins at 0.005 mm. A chord is read as a join chord when
  its sagitta on that circle is at most **0.006 mm** and the walk turns
  toward the wall at one of its ends (a sine over 1e-6), or the neighbour at
  an end is not known.
- In a hollow the bow is the sagitta of the arc on the chord. Round a boss
  the arc stands off the chord away from the wall, so its sagitta is taken
  off the chord's own depth (an arc on the circle of a join has no depth,
  though its chords have), and the excess of a vertex past the circle is
  added. A chord round a boss counts only where both its ends stand past
  the circle by that sagitta or more. Anywhere else the chord is deeper
  than the arc somewhere, and lines in the arc's place would cut deeper
  than the arc does: that arc keeps the decision of `main`.
- The side of the area is read chord by chord. The fit reads it on the
  first chord of a run that has one, and a run can have chords with the
  area on the other side. With the wrong side the fit can pass a vertex
  toward the wall by its whole tolerance; read by its own side, such a
  chord shows it.
- Under a radial stock to leave of **0.02 mm** or more no arc is read: the
  leave holds the bow, and the fit is the one of `main`.

The path's arc note counts a held arc with the arcs that "could not be proved
inside the cutter-centre area". The verifier, its allowance and the fit
tolerance do not change.

**Why.** The sided fit bounds the bow of an arc off its chords at the fit
tolerance, 0.01 mm. That is the whole allowance of the verifier, which then
has no room for its own chord reading. On the part of the issue (a boss whose
round wall is meshed at 0.5 mm chords, 3 mm tool, stock to leave 0) one arc
of each level stands 0.0091 mm past the wall. `verify` reports it as a cut
past the finish surface and the post is held. Each line of the same ring
stands at most 0.005 mm past the wall and is clean. The 3D twin of this
fault is #8881.

The fit does not know the walls. It has the walk and the area. So the bound
uses only those, and it is on the safe side: an arc that it cannot prove
goes back to lines, which is what the plan had before the fit. An arc that
stays is still read by the check of the posted program.

**Considered and dropped.**

- Loosen the verifier, or its allowance. The verifier is right: the arc does
  stand that far past the wall.
- A lower fit tolerance for all rings. It gives fewer and shorter arcs on
  every job, also where the arcs are clean, and it does not bound the depth
  of a join chord.
- One bound of 0.002 mm of bow on each arc beside a turn toward the wall
  (a join depth of 0.005 mm for each such chord). Measured on 186 random
  jobs it gave up 55 of 944 arcs in jobs that post on main. The sagitta of
  the chord on the join's circle is the true depth, and it keeps most of
  them.
- The side as the fit read it for the whole run. Three of 1200 random jobs
  stayed held: the arc had its centre on the wall's side by the facts and
  on the area's side by the first chord of its run.
- Lines for each arc of a run with two sides, and each boss arc over
  0.005 mm by the bound. It held 9 % of the arcs of the jobs that it
  changed, and in 27 of 2100 jobs the lines of a join stood deeper past the
  wall (0.005 mm) than the arc that they replaced (0.0036 mm). No path may
  be deeper than the one of `main`.
- Fit the run again on the side of the most chords. It would change arcs in
  programs that post today; lines are what the plan proved.

**Stamps.** `stamp_9241` adds a salt to the stamp of 2D Pocket (not Zigzag),
2D Offset and 2D Adaptive (not Trochoidal) with a radial stock to leave under
0.02 mm. Those go Stale once after an update. An operation with a leave of
0.02 mm or more, a Zigzag pocket, a Trochoidal adaptive and every other kind
keep their stamp. The scope is wider than the change in two cases, because
the stamp cannot see them: an operation of the new planner (which does not
use this fit), and a 2D Adaptive whose rings fallback is not taken.

**Refresh note.** `stamp_modules.rs` gets one line at its end, and `stamp.rs`
one call after the `stamp_9043` call. Other open pull requests add lines at
the same places. In a merge keep both lines; the order of the calls in
`stamp_full` is part of the digest, so keep `stamp_9241` after the salts that
are on `main` and put the salt of the other branch after it or before it as
that branch's pins say. Each salt has its own scope, so one order is as good
as the other. This change does not touch the files of #8958 (the 3D twin).

**Not covered.**

- The bound is not a measurement. It holds some arcs that the verifier would
  pass (on the part of the issue, one arc 0.0073 mm past the wall in each
  level), and an arc round a boss that the verifier holds while its lines
  are no shallower stays held, as on `main`.
- The two calls of the keep-out emitter (`pocket_avoid`: an operation with
  "Do not touch" picks, and the 2D rest plan) pass the same arguments as the
  plain emitter, but no pin drives such a job to a held arc.
- A wall whose mesh stands off the true model by more than the importer
  promised leaves less than 0.010 mm (`model_excess`); such a job can be held
  as on `main`.
- A held job whose finding is on a line, or on an arc that this fit did not
  make (a blended turn, a lead), is not changed.

**Follow-up (not filed).** #8958 holds the same kind of arc for the 3D
rings in `machining3d/ring_arc_hold.rs`, with the walls. One shared helper
for both, with the walls passed to the 2D fit, would replace the bound of
this change by a measurement.

**Cost to change later.** Low. The rule is one module of the motion crate
with its pins, one argument of `ring_fit`, and one scoped salt. A change of a
bound moves paths, so it needs a new salt.

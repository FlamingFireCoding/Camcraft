## #8469 - 2D Contour, Inside: a Ramp transition after another entry ramps on the cut path

**What was decided.** On the bore side (`contour_bore::bore_entry`), the
straight-chord Ramp arm no longer takes its straight chord on a lower
level when the operation's entry is not a Ramp (Helix, Plunge or Arc) and
the level transition is a Ramp. It takes the arm's existing zig-zag along
the lead-in and the ring (`zig_segs_onto`), the same fallback it already
took for a chord steeper than the ramp angle. Where the zig-zag does not
fit, the existing named stand-ins hold as before. A Ramp entry keeps its
straight chord (that case is #8398's, PR #8425). So does a later ring's
first level (`prev_z` at clearance): its stock stands at the top, so its
chord is one stepdown, as on `main`. The zig-zag's traverse from the end
of the level above to the lead-in's start crosses the uncut core too, so
it runs over the carried stock top plus the plunge height (capped at
clearance) where that stands over the level link's plane: up over the
leg, across, and down the lead-in's start, which every level above cut.
The fed stand-in's traverse takes the same plane, and so does a tabbed
lower level of the same case (`contour_step::engage_level`), which takes
no arm: it rises at the leg to that plane before it crosses to the
lead-in, where main's level above had fed its straight chord along the
same line. So does the crossing from one ring to the next at the same
level (an island pocket's outer ring, then its island ring), which runs
at the pass link's plane before any arm: in the same case it rises at the
tool to that plane first, where main's lower-level chord had cut the
corridor. Each of these rises only lifts the tool, under the salt's own
predicate. Where the carried stock's top stands over the clearance plane,
none of this applies and the level keeps main's straight chord (#8496
review round 4, B5): no rise, capped at clearance, can clear that stock,
and main's chord cut the corridor that every lower level then crosses.
"Over" reads the first-traverse law's tolerance
(`approach::FIRST_TRAVERSE_Z_TOL`, 1e-6 mm; #8496 review round 6): a top
over clearance by a rounding difference (a block top of
`1.1 + 19.05 = 20.150000000000002` under a typed 20.15) is at clearance
there, so it keeps the rule here too, and the post is never released by
the one law while the other takes main's chord.
The scoped stamp salt
`stamp_8469` makes caches of the affected Contours read Stale once. Its
bore side is the side Inside or Auto, or a sketch chain row set to Inside
on an op of any side.

**Why.** The entry of another arm cuts only the first level's path (the
lead-in and the ring). The bore side never cuts the core, so it still
stands at the top of the cut on every lower level. A straight chord from
the end of the level above to the next lead-in runs across that core: the
issue's square pocket read 6.26 mm (Helix) and 5.13 mm (Plunge) on a 4 mm
stepdown at level 2, and on `main` the thin last level read 12.4 mm even
at a 3 degree ramp angle. The path of each lower level is the path that
every level above cut, so a zig-zag along it never meets more than one
stepdown. Because no lower level of this case takes a straight chord any
more, no later level relies on a lane that an earlier chord cut.

**Considered and dropped.**
- Changing only the second level (the column that `column_opened` calls
  not opened). A head-vs-main probe found 16 of 2400 random cases deeper
  than main with it: the third level's straight chord then crossed core
  that main's second-level chord had opened. Every lower level is changed
  instead (0 deeper in 8000 cases).
- The issue's proposal, a per-chord proof with `prev_z - z` as the bound
  in a fresh column. It reads `contour_bore_chord::chord_within_step`, which
  exists only in PR #8425 (not on `main`). A straight chord of this case
  could only pass that proof where it runs along the cut path, so the
  result is nearly the same. The rule here needs no stock reading, and it
  composes with #8425: #8425's proof stays the bound for a Ramp entry.
- Skipping `chord_clears` (the blocked-chord stand-in) for this case.
  Main's decision there (a named substituted dive) is kept, so no case that
  main names posts without its note.
- Traversing at the level link's plane, as the arm's zig-zag did before.
  Under carried stock above the retract plane, a head-vs-main probe found
  that rapid 2 to 4 mm into stock in 4 of 12,000 cases where main's short
  rapid stayed clear. The same held for a tabbed lower level's crossing
  (3 of 10,000 cases, 2.0 to 4.5 mm), until it took that plane too.
  Counting every rapid, not only each program's deepest, found the
  ring-to-ring crossing of island pockets too: 6 of 20,000 cases added
  rapids into carried stock (up to 4 per program, up to 3.16 mm) where
  main's chord had cut the corridor. With its rise, 0 of 20,000 cases
  have any rapid into stock that main does not have.
- Keeping the zig-zag where the carried stock stands over clearance. Every
  rise there is capped at clearance, so each lower level's crossing ran
  through the stock that main's chord had cut away: one rapid into stock
  per level where main has one in all (seed 7771 case 3843: 11 against 1,
  each 0.818 mm). Rising over clearance would break the clearance plane's
  contract. That input is already a misconfiguration ("Clearance in
  stock", `RapidInStock`), so the case falls back to main's decision.

**Cost to change later.** One condition in `bore_entry` (`on_path_only`,
which also reads the carried top against clearance),
its traverse plane (`hop`), the rise to the same plane in
`contour_step::engage_level` (the ring-to-ring crossing and the tabbed
level) and the salt. A future stock model that knows what each level opened
could allow a straight chord over opened stock again; that would change
paths once more and needs its own salt.

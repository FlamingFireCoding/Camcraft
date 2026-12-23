## #8469 - 2D Contour, Inside: a Ramp transition after another entry ramps on the cut path

**What was decided.** On the bore side (`contour_bore::bore_entry`), the
straight-chord Ramp arm no longer takes its straight chord on a lower
level when the operation's entry is not a Ramp (Helix, Plunge or Arc) and
the level transition is a Ramp. It takes the arm's existing zig-zag along
the lead-in and the ring (`zig_segs_onto`), the same fallback it already
took for a chord steeper than the ramp angle. Where the zig-zag does not
fit, the existing named stand-ins hold as before. A Ramp entry keeps its
straight chord (that case is #8398's, PR #8425). The scoped stamp salt
`stamp_8469` makes caches of the affected Contours read Stale once.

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

**Cost to change later.** One condition in `bore_entry` (`on_path_only`)
and the salt. A future stock model that knows what each level opened
could allow a straight chord over opened stock again; that would change
paths once more and needs its own salt.

## #8781 - The row guide gives one row where one pass covers the area

**What was decided.** `guide/rows.rs` makes one row, in the middle of the
cutter-centre area, when the area is one step wide or less across the rows
(`span <= step`, so `gaps` is 1), the band stays under the tool diameter
by the plan tolerance (`span <= 2 r (1 - PLAN_TOL)`), and either:

- the choice asks for the closing ring, or
- the area has no width: it is at most the guide tolerance across.

In every other case the rows are as before: `ceil(span / step)` gaps, with
a row on each of the two extremes. The one row has index 0. A note names
it: "the area is W mm across, one step or less: one row in its middle
covers it". The completeness guard (`judge`) reads the final set as
before, so the coverage is read, not assumed.

An area of exactly the tool diameter has no centre area. The region stage
already refuses it by name (`EMPTY_CENTER`), so the guide needs no refusal
of its own for it.

**Why.**

- *Load.* The band is at most one step wide, so one row takes at most the
  step of new material. At a step of the whole diameter a band of nearly
  the diameter would make the one row a full-width cut (180 deg contact),
  which the load stage refuses (`FULL_WIDTH_SLOT`); the two rows of `main`
  do not. The probe against `main` found this, so the band must stay under
  the diameter by the plan tolerance (5 %). The law tests read the load
  with the load stage (`load_limit`), on open stock over the band (a face).
- *Coverage with the ring.* Each point of the area is at most half the
  step, so at most the tool radius, from the area's boundary. The ring
  therefore cuts the centre area and the material beyond it (the material
  that the tool can reach is the centre area grown by the radius). The
  middle row cuts the band at the load. Nothing that the two rows cut is
  lost.
- *Coverage with no width.* The two rows of before lay on one line, within
  the tolerance. One row there cuts the same material.
- *Without the ring, a band of some width keeps its two rows.* The guard
  of the guide reads only the centre area. A middle row would satisfy it
  and still leave half the band uncut at each wall parallel to the rows:
  the walls are cut only by rows on the extremes. Under the safety floor,
  no loss against `main` is accepted, so `main`'s rows stay there.

**Considered and dropped.**

- *One middle row whenever the guard reads the centre area as covered.*
  It loses the parallel walls without a ring (above).
- *A planner-side comparison of the uncut area of one row against two
  rows.* With a ring or with no width it cannot fail (the argument above),
  so it would be a guard that no input reaches. The guard of `judge` reads
  the final set for every input.
- *Rows at the middles of equal strips (one row per strip) for every
  width.* That moves every row of every rows plan and changes the wall
  coverage of all of them. It is a larger change than this issue asks.
- *A stated place for the one row.* `RowsChoice` has no field for it; a
  new field is a change of the choice type and its callers.

**Cost to change later.** Local to `plan` in `guide/rows.rs` and its law
tests in `crates/pathkernel/tests/laws/guide_rows_one.rs`. No recipe calls
`RowPlanner` yet, so no app output moves.

**Follow-up.** A Face recipe over open stock (#4885) builds its own region
with no ring. There a band one step wide or less still gets its two rows.
One row there needs a choice that says that the walls of the area are not
walls (open stock), or a stated place for the row.

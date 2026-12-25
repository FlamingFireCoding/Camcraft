## #8782 - Path kernel: an entry goes down in rapid to a feed height only where the caller proved the column free

**What was decided.** The converter from a kernel plan to a toolpath
(`camcraft_motion::kernel_emit`, one shared stage) takes an optional proof
of the columns under the entries, `FreeColumns`, through a new entry point
`emit_levels_proved`. `emit_levels` and `emit_plan` are unchanged and pass
no proof.

- The proof is a function `floor_at(xy, r) -> ColumnFloors`, the cutter
  radius `r` and a gap. `ColumnFloors` has one floor for each part: the
  cutter over the stock that is left after the earlier operations, the
  cutter over the jaws and the clamps, the shank, and the holder. Each is
  the lowest setup Z that the tool tip may reach on the straight way down
  over `xy` with that part touching nothing, read over the part's whole
  disc, never at the point alone, and lowered by the part's height above
  the tip. The converter takes the highest of them
  (`ColumnFloors::floor`). It passes `r` to `floor_at` so that a recipe
  cannot read the floor at the point by accident; a cutter radius that is
  not a positive finite number is refused by name (`BAD_FOOTPRINT`). `r`
  must be the full radius of the tool that the plan was built for: the
  entry does not keep its tool, so the converter cannot check it, and a
  smaller `r` is a wrong proof.
- For a part, `None` or NaN is "not proved", `-inf` is "read, and nothing
  is there", and `+inf` is "no height is free". One part that is not proved
  makes the whole column not proved, unless a part that is read already
  blocks it (below). The converter
  joins the parts itself, so an unreadable stock cannot drop out of the
  maximum and leave a proof that rests on the jaw alone.
- The proof covers the rapid down and nothing else. The way under the feed
  height is fed, through the floor when the plan goes under it. Under a
  stock floor that is cutting; under a floor that a jaw or a clamp sets it
  is a collision at feed, to the same points as without the proof. The
  converter does not check it: the caller must check the fed part (the
  approach, the descent and the cuts) against the fixtures. The floor is
  read under the first point only, so a floor under a later approach point
  is not seen.
- With the proof, an entry goes from the height the tool comes in at (the
  clearance height, or the exit height of the level before when that is
  higher) straight down in rapid over its first point, to `floor + gap`, but never under that first
  point and never under the stock top. The first point is the first
  approach point (at or above the stock top) or, for an entry with no
  approach (`Entry::led` allows one), its first descent point, which may be
  deep; the stock top bound keeps that rapid out of the stock too. The rest
  of the way down is fed, the approach included: over a proved column the
  approach is never a rapid, even above the clearance height, so no rapid
  down ends under `floor + gap`. The lateral rapid at the height the tool
  comes in at is `main`'s; it can pass inside the gap, never under the
  floor by more than `EMIT_TOL`.
- A part above the height the tool comes in at, `+inf` included, says that
  the column is blocked there: the lateral rapid over it would already
  touch. The entry is refused by name (`COLUMN_BLOCKED`) rather than
  written. This is asked first, of the parts that are read: an unread part
  can only make the true floor higher, never lower, so one read part above
  the tool is enough, whatever the unread parts are. "Above" is by more
  than `EMIT_TOL` (1e-5 mm): a caller lowers the obstacle of the shank and
  the holder by their height above the tip, and 32.2 - 7.2 is 25 + 3.6e-15,
  which an exact comparison refuses at clearance 25. A floor inside the
  margin gives no rapid down, since `floor + gap` is over the tool; the
  lateral rapid is then at most 1e-5 mm under it. A clamp at Z 30 at
  clearance 25 is refused also when the holder is not read.
- Without the proof, with a part that is not proved, or with nothing under
  any part (`-inf`), the descent is the one of `main`: fed from the height the tool
  comes in at. With a proved floor whose `floor + gap` is not under that
  height there is no rapid down, and the descent is fed from there. A gap that is not a positive
  finite number is refused by name (`BAD_FEED_GAP`).
- The move rule of the module doc changes in one place: a rapid along the
  tool axis may go down only in the descent of an entry, to that height.

**Why.** The issue asks for a rapid to a feed height only where the way down
is proved free of stock, jaws and clamps; the converter itself knows none
of these. The caller (a recipe) is the one that holds the stock model, the
rest stock and the fixtures, so the proof comes from the caller, and the
converter only applies it and keeps every rule it had. Without a proof the
output is byte for byte the output of `main`, so no operation's output
moves in this PR (no app output change, no stamp salt).

**Considered and dropped.**
- The stock top plus a fixed offset, as the old planner does
  (`Approach::plunge_height`, 2 mm): it checks no rest stock, no higher side
  of the stock and no jaw, which the issue's "Done means" names. Dropped.
- Building the proof inside the converter from the stock and the fixtures:
  the converter would need the stock model, the rest grid and the fixture
  boxes, a new dependency of a shared stage on the simulator. Dropped; the
  recipes that have them pass the floor.
- A rapid under the entry's first point (down to the floor plus the gap
  when that is under the approach): the approach is the proved air of the
  entry stage, and the moves under it belong to the entry. Dropped.
- A rapid under the stock top for an entry with no approach, into a column
  the caller proved: the module's rule keeps only proved steps under the
  stock top, and the rapid would then rest on the caller's floor alone.
  Dropped; it stops at the stock top and the descent is fed.
- A point floor `floor_at(xy)` with the footprint left to the doc: a recipe
  that reads the stock at the point puts the rapid inside the stock beside
  it (4 mm in the pre-review's case on a step). Dropped for the radius
  argument.
- One number for the whole column (`floor_at -> Option<f64>`), with the
  join left to the caller: the PR's own holder test joined the readings with
  `flatten().reduce(max)`, which drops an unreadable stock. Dropped for one
  field for each part, joined in the converter.
- `+inf` read as "not proved": it gave the lateral rapid of `main` over a
  column that the caller says has no free height, with no note. Dropped; it
  is refused as blocked, as `f64::MAX` is.
- An unread part asked before a blocked one: a clamp known to be above the
  clearance then gave `main`'s lateral rapid into it, with no note, because
  the holder was not read. Dropped for the order above. The cost is a
  refusal where `main` writes that rapid; no caller passes a floor today,
  and #8888 (point 4) asks the first recipe to show none against `main`.
- A rapid down over a column with nothing under any part (all `-inf`): it
  is safe if the reading is true, but an empty reading is also what a
  reader gives outside its model, and then nothing proves the column.
  Dropped for the slow descent. A recipe that wants the rapid there gives a
  finite floor that it knows, such as the table's top.
- A refusal of an entry that feeds under a fixture's floor: the converter
  would have to check the cuts too, and `main` writes these moves. Dropped
  here; the caller checks the fed part.

**Callers.** On this branch V2 Pocket and V2 Adaptive call the converter.
`main` has since added V2 Face, V2 Circular and the V2 trochoid
(`face_v2.rs`, `circular_v2.rs`, `trochoid_v2.rs`); each calls `emit_levels`,
so it passes no proof. The byte comparison with `main` in the PR covers V2
Pocket and V2 Adaptive only. It gets cases for the other three after the
ordered refresh of the branch.

**Not done here (follow-ups).** No recipe passes a proof yet, so no
operation gets faster with this PR alone. V2 Pocket and V2 Adaptive can
pass a floor built from the simulated rest stock and the fixture boxes
(`finishing3d::StockCeiling::cylinder_at` and `fixture::cylinder_hits_box`
read the same things) in their own recipe PRs. `cylinder_at` falls back to
the raw top where its stock reading is unreadable: a recipe must say `None`
there, unless that top is proved to be over the stock. The reader under it
(`verify::prior_surface`) gives `None` both for "no column under the disc" and
for an unreadable height, so a recipe cannot make `-inf` out of it. Each recipe also
checks the fed part of its entries against the fixtures. The work that is left is
tracked in #8888: `links::relink`, the simulator's rapid checks, and the
recipes that pass a floor.

Before V2 Pocket passes a proof, `links::relink` (`pocket_v2_links.rs`)
must learn the rapid down: `Hop::at` takes a hop only when its descent has
no rapid, and `retract` and `keep_down` read the first descent move as the
plunge. With a proof as it stands, a Retract or Keep down link would be
left at the clearance plane with no note (safe, but not what the user
set). The simulator's rapid checks need the same look, with a rapid that
ends under the clearance plane over a proved column.

**Cost to change later.** Small: one optional argument of the converter.
A recipe that passes a wrong floor would make a rapid end in material, so
each recipe PR that passes one needs its own law test against its stock.

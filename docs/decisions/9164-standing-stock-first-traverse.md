## #9164 - The first traverse goes over the stock that stands round an own block

**Decided.** The live first-traverse law reads the highest point of the stock
that stands in the setup, not only the top of the setup's own block. A program
whose clearance is under that point is held with `FirstTraverseLow`, and the
text names the height. The heights of the operation do not change.

**Why.** "Its own stock" in the hold of the setup before it takes only the
material over the new outline away. The rest stands round it to its old height,
and the program sim shows it. The first move of an operation comes from an
unknown X/Y at the clearance height, so all of that stock is in its way.

**Details.**

- Only the live law changes. The post and each display of the findings read it,
  also for a path that was generated before this change, so no stamp changes.
- Where the program sim refuses the operations ahead, the law reads the top of
  the uncut blocks that the stock comes from. This can be too high by what was
  cut off, never too low.
- In a 3+2 plane the corners of each column are read along the tool axis. This
  can be too high by one cell of the grid.
- The grid is kept by the digest of the program ahead, eight grids at most. A
  refusal is not kept.

**Considered and dropped.**

- "Top of stock" of the operation reads the standing stock. The same height gives
  Top Z, and in the own block the lower top is the right one.
- One box round the two stocks. It puts material over the own block, and each
  correct rapid there would be refused.
- A clearance that rises by itself. It changes the posted program of a user who
  did not ask for it. The finding names the height, and the user sets it.

**Not covered.** A later move of the path that goes beside the own block (a lead,
a link) is not judged against the stock that stands there.

**Cost to change.** Small: one module, `operation/standing_top.rs`, and one line
in `operation/first_traverse_live.rs`.

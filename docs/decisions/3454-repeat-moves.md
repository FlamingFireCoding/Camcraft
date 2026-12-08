## #3454 - A straight move that ends where the tool stands is not posted

**Decided.** The post engine does not call `onRapid`, `onLinear` or
`onPlunge` for a straight move that ends at the end point of the last move.
The rule is in `crates/post/src/post/repeat_move.rs`. It holds only when all
of these are true:

- The end point and the A/B/C angles are the same. The grid is 1 nm for a mm
  program and 0.0001 in for an inch program. A grid of 0.001 mm is not
  correct for a mm program: a lathe writes diameters, and two radius values
  on one step can print as two different words.
- The last move wrote a line. A move in a canned-cycle group writes none.
- No other record stands between the two moves (compensation, torch, cycle,
  section, parameter, warning).
- The two moves are both rapids, or both cuts.

An arc is always posted, because equal ends can mean a full turn.

**Why.** One rule serves each post. A script that does not see the move keeps
its own modal words true. The first feed at the end point of a rapid stays,
so a post can still refuse it (`sinker-iso.cps`, a burn of zero depth). A
second feed at the same point is now not seen by the post.

The grid holds against the last written point. Small steps add up, and the
program writes them when they reach one digit. The CL path does not change,
so simulation and verification do not change.

**Dropped.**

- A text filter on the output lines. It must read each dialect, and it can
  remove a modal word that the next block needs.
- A check in each `.cps` file. That is more than twenty copies of one rule.
- A change of the CL or of the intermediate stream. Both keep one record for
  each toolpath move.

**Limit.** A post that writes more digits than the grid (for example
`tormach-lathe.cps` in inch) does not write a step that is smaller than
0.0001 in until the steps add up to one grid digit.

**Cost to change.** One module and one call in `engine.rs`, plus the NC
goldens.

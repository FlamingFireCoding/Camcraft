## #9329 - A rotary start under the bar is held on the standing stock

**Decided.** For a rotary kind, the read of #9272 (the start 0.002 mm lower, on the
standing stock alone) runs two times. The first read lowers the start along its
tool axis. The second read is the one of #9272: lower in Z too. The first read that
gives a finding ends the law, so one start has one finding.

**Why.** The laws of a rotary kind read the start along its tool axis. Under the bar
that axis points down, so a start that is lower in Z is farther out along it. The
read of #9272 then got a height that was too high, and a start at the exact top was
free from about 128 degrees from up. A complete program posted: a 4th-axis mill, a
Rotary Parallel on the lowest strips of a bar, first tool axis 138.8 degrees from
up, clearance on the swept corner of the old stock.

**Details.**

- The second read stays. A machine whose head alone tilts, a move with no tool axis
  and a tool beside a vertical rotary are read in Z, and a step along the axis does
  not lower them enough.
- A start at 0 to 90 degrees was held before too, but its finding could say "under"
  the top and not "on" it. The first read gives the height that the user set.
- A kind that is not rotary has the read of #9272 only. Nothing changes there.
- Only the live law changes, as in #9272. No stamp changes.

**Considered and dropped.**

- The read along the axis only (the first proposal of the issue). It lets the three
  starts above go free.
- A change of `first_traverse_low_swept`. It has no fault: it reads the start that
  it gets.

**Known limits.**

- The second read holds a leaned tool up to about 0.003 mm over the top. The step
  that the text asks for, 0.01 mm, is free.
- Where the own block covers all of the old stock, the lower corners of that old
  stock are not in the points that `standing_top` gives. A rotary start on exactly
  those corners is then judged as a start on the own block.

**Cost to change.** Small: one function in `operation/on_standing_top.rs`.

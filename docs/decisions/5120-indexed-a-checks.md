## #5120 - The indexed-A stock and strokes judgment of `camcraft-sim check`

**What was decided.** With `--indexed-a +X|-X` (#5091), the moves of a
section cut at an A index other than 0 are no longer skipped by every
check. The stock check and the machine-limits check judge them; the
fixture law and the machine model keep them named as not judged.

- **Stock.** A move of an indexed section is stored in the part frame and
  carries the tool direction `(0, -sin A, cos A)` on `Move::axis`. The
  cut needs no new engine: the field arm of `stock_sim` already sweeps
  each move's chords along that axis (`field_cut`). The probes lean with
  it: the ring plane of every disc read is square to the axis (two unit
  vectors crossed from it), each band station sits at `tip + off·axis`,
  and the body column of a rapid stations along the axis from the tip to
  the first band, one cell apart. A station is read only where the
  closed-form box bounds prove its flat disc can reach the stock (the
  box crosses the disc's plane, and the box's projection into the plane
  is within the disc's radius); elsewhere the station costs no read. The
  read budget and the not-judged-by-name exhaustion of the upright probe
  are kept. The upright path is untouched: an A0 move carries no axis and
  reads exactly as before.
- **Strokes.** The strokes of a machine file are in PROGRAM coordinates
  (`assets/machines/AGENTS.md`, `travel`), as for every other move: the
  part-frame move is turned back about X by the index that its tool
  direction states (`atan2(-ay, az)`, X passes through), and
  `MachineCheck::check_path` reads the machine X, Y and Z with the zero
  origin it always uses. The turned-back move carries no pose: the pose
  gate of `machine::judge` is not this check's path (PR #5014 rewrites
  that gate), and the A word's own travel and rate stay with #2592.
- **Not judged.** The judge's "indexed A" entry names what is still not
  judged on the indexed lines: the fixture law (the check does not know
  which fixtures turn with A) and the machine model (the generated model
  poses the machine, not the turn of the work). The A travel and rate are
  named with them.

**Why.** A 4th-axis program that indexes A between 3-axis cuts could be
read (#5091) but none of its indexed cuts were judged: the workaround was
manual review of those sections. Now the steel and the strokes are judged
at each index, and the checks that cannot know the posed fixtures or the
turn say so by name.

**Readings.**
- The issue's "program words plus the work offset origin" is read as the
  existing law: the strokes are program-coordinate, so the moved-back X,
  Y and Z are judged with a zero origin, as every other move is. No work
  offset enters the limits check.
- A clean indexed program is not a full pass: the fixture law and the
  machine model stay not judged on the indexed lines, and a check that
  did not run never reads as a pass (the run exits 3 with each named).
  The A0-only programs keep their full-pass results.
- The stock is read in the part frame because it rides the part
  (`verify::c_steel`'s law): the part frame is its rest frame, so the A0
  cuts and the indexed cuts land in the same field box.
- No machine file with a limited-travel work-turning A ships, so the
  travel pin uses `vmc-tree.mch`, the invented machine of the check
  suite, and an invented indexed program.

**Dropped.**
- The A index against the machine's rotary travel, and the rapid rate of
  the index move: #2592.
- The fixture law and the machine model on indexed sections: they need
  the posed model and the knowledge of which fixtures turn with A
  (#2592).
- Arcs and canned cycles at an index: the reader refuses them by line
  (#5091); nothing turns their records here.
- The app's NC runner (#2218): it stays 3-axis; an indexed program
  refuses there at the parse or at the frame.

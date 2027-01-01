## #2224 - the NC reader reads a continuous A axis and G93 (first slice)

**Recommended default, taken unattended** (AGENTS.md "Autonomous Work
Law"). The maintainer can overturn each point below.

- **An option of its own.** `ParseOptions::continuous_a` opens an A word
  beside X, Y and Z on a `G0` or `G1` block, and `G93`. It needs `indexed_a`,
  which states the sense of the axis. Dropped: reading both with `indexed_a`
  alone. A 4th axis that only indexes alarms on such a block, so the refusal
  is an answer there. Each caller of today keeps its refusals.
- **A turning block becomes short lines on the part.** Each has the tool axis
  of the middle of its turn, its NC line and its two A angles
  (`ParsedSection::a_angles`). The stock engine cuts such moves already.
  Dropped: a new kind of move in `cl`. Each reader of a toolpath would have to
  know it.
- **How short.** The tool point stays within 0.005 mm of its true path, and one
  line turns at most 1 degree. The second limit is for the tool, not for its
  point: the axis is held through a line, and a wide tool leans with it. A
  block of more than 100 000 lines is refused. That is 277 turns up to 131 mm
  from the A axis. Farther out the lines are shorter, so it is fewer turns.
- **A is a straight count of degrees.** There is no rollover: `A350` to `A10`
  turns back by 340 degrees. A control whose A rolls over at 360 can turn by 20
  degrees there, so the check refuses `--continuous-a` with a machine file that
  states `rollover: true` for A, as `linuxcnc.cps` refuses such a machine.
  Dropped: the short way for such a machine. Controls do not agree on it.
- **`G28` and `G30` with no axis word** at an A angle other than 0 send A home
  also, and the program does not say to which angle. The posts write this before a
  tool change. The return is read, and A is then not known: the next A word must be
  absolute and alone on its block, before X, Y or Z moves. Else the line is
  refused. The check names the turn as not judged. Dropped: A home taken as A0.
- **An A block is a motion, not an index.** On this axis a turn with the tool
  in the part cuts. So `G1 A720.` is a ring, and it starts no section.
- **All axes start and end together**, as RS-274 states for `G1`. The same is
  taken for `G0`. A control can move a rapid in another way; the reader does
  not know it, as it does not know it for three axes.
- **The feed.** Under `G93` a move states its speed on the part: the length of
  the block times its F. Under `G94` it states the F word as it stands,
  because controls do not agree on what F means when A turns. In an inch
  program that is the word times 25.4. A caller must not read it as a speed on
  the part.
- **Refused by line, as before:** an arc or a canned cycle at an A angle other
  than 0, cutter compensation while A turns, and all of these under `G93`; `G53
  G1` under `G93`; B and C words; `G43.4`.
- **Read-back stays a 3-axis check.** It names a program that turns A as not
  checked, with this option also.

Cost to change later: small. The motion is in `crates/gcode/src/turning_a.rs`.

Provenance: RS-274/NGC (NISTIR 6556) for the motion and `G93`; ISO 841 for the
sense of A; the textbook bound for the error of a chord.

## #2224 - the check and the window read a continuous A axis (second slice)

**Recommended default, taken unattended.** The maintainer can overturn each
point below.

- **A flag of its own.** `camcraft-sim check --continuous-a +X|-X`, and the
  same for `camcraft-sim-window`. It stands in place of `--indexed-a`; both
  together are refused. Dropped: one flag for both. The refusal of an A word
  beside X is right for a 4th axis that only indexes.
- **What is judged.** The stock, the holder law and a stopped spindle on the
  part, short move by short move, each with the tool at the middle of its turn.
  Also a turn with no other axis: on this axis it is a motion. The X, Y and Z
  travel at the program words, the whole line as one move.
- **The lean of the tool.** The true tool leans by at most 0.5 degree from the
  judged one. 60 mm over the tip that is 0.5 mm, which is less than the usual
  cell of the stock. The check states no smaller distance.
- **What is named as not judged:** the feed and the A travel of a turning line,
  and the fixtures and the machine model on each move that is not at A0. So a
  program that turns A never exits 0.
- **A feed down with a turn.** The entry check names it as not judged when it
  goes along the tool axis steeper than a ramp. This includes a tool that
  stands still beside the A axis while the part comes up to it.
- **One finding for a line.** A turning line is many short moves; a rapid
  through the part, a holder hit, a stopped spindle or a travel fault of it is
  stated one time.
- **No guessed start.** A turn before the first move of X, Y or Z has no known
  tool position. It is named, and it cuts nothing. When the first move turns A
  also, only its end is judged, and `--start` cannot start it. The playback
  leaves the turn out and does not refuse the program: it cuts nothing, the part
  stands at its angle for the next move, and the list names the line.
- **It is slow on many turns.** One short move costs about 15 ms (a release
  build, a bar of 80 x 20 x 20 mm, cells of 0.6 mm), so ten turns take about
  one minute. Almost all of it is the cut of a tilted tool in the stock engine.
  Dropped: coarser moves, which lean the tool more. A faster cut is work in
  `crates/sim`.
- **The picture** turns the part at each short move and keeps the tool on the
  line of the program. A turn with the tool still takes the time of its path on
  the part. The machine turns with the part where its 3D
  model has an A axis, else it is not drawn while the part is turned (#2592).

Provenance: RS-274 / ISO 841 for the A axis; the textbook rotation about X.

## #2224 - a sim job states the A axis (Simulate button)

**Recommended default, taken unattended.** The maintainer can overturn each
point below.

- **`sim_bundle.rotary`** states the axis (`A`), its sense (`+X` or `-X`) and
  whether it turns while the tool cuts. The export writes it for a machine with
  one rotary axis, an A about X that turns the part, and a work offset on its
  centerline. Each other rotary setup with turned work is refused by name.
- **Indexed or continuous** comes from the planned toolpaths: A is continuous
  where the tool axis changes inside one operation.
- **The options `--indexed-a` and `--continuous-a` stay refused beside `--job`.**
  The job answers them.
- **A height that is lost stays lost.** After `G53 G0 Z0` with no `--wcs`, a post
  can write X and Y on one line and Z on the next. The rapid of that next line was
  judged from Z0, which is in the middle of a part on a rotary, and the check said
  that it ran through material. Each rapid is now not judged until the program
  states the axes that the home move took. A feed stays judged as before, because
  it cuts.

## #2224 - a stock of any shape

**Recommended default, taken unattended.** The maintainer can overturn each
point below.

- **A round bar on the A axis is the usual stock.** The sim job states a
  cylinder along X or Y as an analytic cylinder with its `cyl_axis`. A tilted
  cylinder goes out as a mesh of a polygon around its circle, so that no
  material is missing. `--stock` takes `round-x`, `round-y`, `round-z` or a STL
  file.
- **A stock that is not a box or an upright cylinder is read plane by plane**
  from the first move, as after a turned cut. The upright probe reads one plane
  of a column, and a bulge or an overhang can stand over air there.
- **A straight plunge into such a stock is not judged**, also a steep feed that
  is not straight. The plunge law reads the surface from above. Dropped: a new
  plunge law for a column with air in it.
- **A mesh that the field refuses stays not judged** (an open shell, a work
  limit). Long facets are split first, so that a large flat facet is no reason.

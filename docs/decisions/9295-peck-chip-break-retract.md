## #9295 - Drill, cycle Peck: a stated chip-break retract that the posted program keeps

**Decided.** The Drill operation gets one optional length, the chip-break retract (`chip_break_retract`,
millimetres in the file and over MCP). It belongs to the Peck cycle, and to Auto for the holes that Auto pecks.

- **None stated** (every older document, and the default of a new one): nothing changes. The chain shows the
  1 mm hop it has always shown, the hole keeps its cycle record, and each post writes the program it wrote
  before (G73 on the posts that have it), byte for byte.
- **Stated:** the generator makes the chain with exactly that hop. Verify, the simulation and the time estimate
  read the same moves. The hole is posted as the plain moves of its chain on every post, through the same road
  as the deep-hole pecking chain of #4095 (no cycle record reaches the script, the section carries
  `PARAM DeepPeckChain true`). So the posted hop is the stated one on each control.

**Why plain moves, for every post.** A canned chip-break cycle does not take its back-off from the program.
LinuxCNC's G-code reference gives G73 no word for it (the control fixes it); FANUC-style controls take it from
a machine parameter. A post can therefore not state the retract in a G73 block. The issue offers three ways
for each post: the control's cycle where it does the stated hop, plain moves, or a refusal by name. No shipped
post has a cycle word for the hop, so one rule serves all of them: plain moves. No post refuses (the audit
`chip_break_chain.rs` pins the list of refusing posts as empty).

**Why an optional value and not a number with the default 1.0.** With a plain number, 1.0 would have to mean
"the control's cycle" to keep every old program, and then the page would state a 1 mm hop that the control does
not make. `None` says what is true: the control's own cycle. A stated 1.0 is a real 1.0 mm hop, as plain moves.

**Finding, not changed here (follow-up, not filed).** With no retract stated, the path shows a 1 mm hop and the
posted G73 makes the hop of the control (0.254 mm on LinuxCNC by its reference, a parameter elsewhere). That
difference exists on `main` today for every G73 post. This PR does not change it, because the program of every
old document must stay byte for byte; it gives the user the way out (state the retract). Whether an unstated
Peck hole should get a note on the path, or post as plain moves by default at a cut, is the maintainer's call.

**Refusals, by name.**
- zero, negative or not finite: at the command door and at the generator;
- under the posted resolution: 0.001 mm in a millimetre document, 0.0001 in (0.00254 mm) in an inch document;
- not less than the travel from the R plane to the hole bottom, at that hole (every hop would end at R: that is
  the Deep cycle). The hole's bottom is not always known at the command door, so the generator refuses it;
- on a cycle other than Peck or Auto: refused, and the value is kept (the same rule as the deep-hole pecking
  group; dropped: clear it silently in the same command);
- with radial (cross) holes, and on a lathe: refused. No lathe post is audited to write a chain of plain moves
  (the rule of #4095). `cross.rs` keeps its fixed hop.

**Laws of the hop** (`crates/motion/src/drilling/chip_break.rs`): after each peck but the last the tool rapids
to `min(depth + retract, R)`. It never ends above the R plane, and it always ends above the depth it left. A
retract longer than the first pecks is not an error: those hops stop at R, as the 1 mm hop does today with a
short peck. The peck depths do not depend on the retract.

**Auto.** With Auto, a hole that Auto drills in one plunge or with the Deep cycle does not read the retract;
its cycle record carries none and it posts as before. Dropped: refuse a stated retract when no hole pecks (the
answer would change with the hole list, and Auto is chosen for mixed lists).

**Project file.** One new optional key, `chip_break_retract`, on the Drill parameters and on a cached cycle. It
is written only when stated. A document that states it (or holds a cached cycle that carries it) is written as
version 115, a conditional step above every other one, so that an older build refuses the file by its version
and never drops the retract and posts the canned cycle in its place. A document that states none keeps the
version and the bytes it had. If another PR takes 115 first, the later one renumbers.

**Page.** A group "Chip-break retract" with a header switch in Passes, drawn for Peck and for Auto, and while a
retract is stated. The switch writes 1 mm (the hop that the path showed), not a number of the page's own.
Dropped: an "auto row" with a seed law (`auto_seed`): that law is for values that the app derives, and nothing
is derived here.

**For the siblings.** The record is a struct (`camcraft_cl::cl::ChipBreak`) on the operation, on the kernel
parameters and on the cycle, so #9296 (peck reduction and minimum) and #9297 (full retract after a depth) can
add their numbers to it without a new field at each construction site. #9298 (a dwell in a plain-move chain)
is not touched: the Peck cycle still carries no dwell.

**Cost to change later.** Low for the number itself. The file key and the version step are the lasting parts:
renaming the key needs a migration.

# The setup probe and the stock beside its block (#8908)

**Decision.** The probe of "Probe work offset" keeps 25 over the stock that it touches,
as before. Stock that stands higher beside that point is read now, in two places.

1. **When the path is made.** A clearance that is over all the stock of the setup stays
   as it is. A clearance in that stock, or on it, goes to 25 over it, when the Z travel
   and the Z stroke of the machine have room for that. With no room, the clearance is
   the one of before.
2. **When the program is posted.** The program is held only when the body of the probe,
   on the way that this post really goes, is in the simulated stock or on it. Each
   other program posts the block that it posted before.

No stamp moves. A path from before this change never reads Stale because of it.

**Why two places.** A path is made before a post is picked, and the stock that counts is
the stock under the real motion. That motion is not the same on each post. Eight mill
posts write this probe (each other one refuses it). Between the operation before the
probe and its first touch, they write:

| Post | Motion | Judged |
|---|---|---|
| Fanuc, Doosan DNM | `G43 H.. Z<clearance>` where the tool is, then across | yes |
| Siemens 840D, Mazak | down to the clearance where the tool is, then across | yes |
| Mach4 | `G91 G28 Z0.`, then down where the tool is, then across | yes |
| LinuxCNC | `G53 G0 Z0`, then down where the tool is, then across | yes |
| Tormach PathPilot | `G53 G0 Z0`, `G30`, then down, then across | no |
| Haas | `G53 G0 Z0.`, across at the top of the machine, then down at the probe point | no |

`G30` goes to a position that is stored in the control, so the program does not state
where the Tormach probe goes down. Haas never goes across at the clearance. A test reads
this motion from the real program of each post
(`each_post_goes_the_way_that_it_is_judged_by`). A post is known by its text: a script
that the user changed, or wrote, is not judged.

**The way.** Down where the operation before the probe ended, then straight across to the
probe point. That start is known when the operation before it, in the order of the
program, is in the same hold on the same machine. The assumption: a tool change moves Z
only. The six judged posts write no X or Y between the two operations.

The body of the probe is judged in parts: the stylus at the tip, and the shank and the
holder where they are wider, each at its own height over the tip. A column of the
simulation counts where a part goes over its middle. "On the stock" is less than
0.002 mm over it: a program states 0.001 mm or 0.0001 in.

**What is not known stays as it was.** The post holds nothing, and so posts what `main`
posts, for each of these:

- a start that the program does not state: the first operation, an operation before the
  probe in another hold or on another machine, a file for each operation;
- a post that is not one of the six;
- stock that the simulation does not give: a block that stands round a model, and a
  setup whose simulation is refused;
- a setup with carried stock, which has its own law for the first rapid.

**The stock when the path is made** is the highest of:

- the grid of the program simulation, all of it;
- the grid of the carried stock, all of it;
- the ridge of an uncut tilted block, where the simulation reads it too low. It counts
  only where the column beside it is not cut. A Face that took the ridge off leaves the
  grid as the stock;
- a block that stands round a model. It is in no simulation, so it is not proved to
  stand. It can raise a clearance where there is room. It never holds a program.

**The room** is read by the two laws of the machine check: the end of the Z travel, and
the Z stroke over the span of the setup at the gauge line, with the paths that exist when
the probe is made. A machine whose Z is inverted, or a setup whose Z is flipped, is not
read: the clearance is the one of before.

**No room for 25 over the stock.** The user decides this, and the decision is open. The
answer is one function, `setup_probe::way::with_no_room`:

| Answer | Path with no room | Post |
|---|---|---|
| `Hold` (now) | the clearance of before | held where the way is in the stock |
| `StrokeEnd` | the end of the stroke, where that is over the stock | held where the way is in the stock |
| `BlockAsBefore` | the clearance of before | never held |

The tests pin three programs for it: a stock of 80 and a stroke to 100, a stock of 312
and a stroke to 336.55, and a stroke that ends on the stock.

**The post states the height of the path.** Each post gets the `ClearancePlane` of the
section. That plane was from the heights of the operation and not from the path, so on
Fanuc and Doosan DNM a raised path alone changed nothing in the first rapid.
`posted_heights` (`commands/setup_probe.rs`) states the start of the path of the setup
probe. Each other operation has the heights that it had. The setup sheet prints the same
height when the path is current.

The touch point, and so the height that the work offset gets, does not change.

**A path can differ from the one that a new generation gives, and read Ok.** That is the
price of no stamp. It is safe: the post judges the path that exists. The message of a
hold says to generate the probe again when that helps.

**Earlier versions of this change, and why they went.**

- 25 over the stock beside, always: it held a program with a clearance of 330 over a
  stock of 316 and a stroke that ends at 336.55.
- The highest stock in all the setup as the reason to hold: it held programs whose probe
  never goes over that stock, on each post.
- The ridge of the uncut block within four cells of the grid: it raised a clearance that
  was over all the stock, where a Face took the ridge off.
- A stamp that moved for a clearance near a block: files read Stale and got the same
  path back.

**Not in this change.**

- The heights page of the operation shows the clearance that the user set, not the raised
  one. It shows a draft, which has no path yet. The setup sheet and the program are right.
- A change after the path of the probe was made can take the room away: another
  machine, or an operation in its setup that goes lower at the gauge line. The machine
  check then holds the program, as it does for each path past the stroke. For another
  machine it names the probe and says to generate it again; then the probe has the
  clearance of before. With a stamp the probe would read Stale there, which is the same
  work for the user.
- Post options that change the motion between two operations are not read.
- Each other operation in a setup with a small block of its own. Its clearance is from
  that block, and it can post a rapid in the stock beside it. A probe that a user made is
  one of them.
- The body of the probe on its way down to the touch, against the stock beside it.

**Cost to change later.** Small: `with_no_room` is one word, and the list of judged posts
is one line.

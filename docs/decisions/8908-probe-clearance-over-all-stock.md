# The setup probe and the stock beside its block (#8908)

**Decision.** The probe of "Probe work offset" keeps 25 over the stock that it touches,
as before. Stock that stands higher beside that point is read now, when the path is made.
The post states the height of that path. Nothing is held at the post by this change.

1. **When the path is made.** A clearance that is over all the stock of the setup, or
   on it, stays as it is. A clearance under that stock goes to 25 over it, when the Z
   travel and the Z stroke of the machine have room for that. With no room, the
   clearance is the one that the user set.
2. **The post states the height of the path.** Each post gets the `ClearancePlane` of the
   section. That plane was from the heights of the operation and not from the path, so on
   Fanuc and Doosan DNM the first block of the probe, `G43 H.. Z<clearance of the
   operation>`, could be under the start of the path. `posted_heights`
   (`commands/setup_probe.rs`) states the start of the path of the setup probe. Each
   other operation has the heights that it had. The setup sheet prints the same height
   when the path is current.

No stamp moves. A path from before this change never reads Stale because of it.

**Which program posts is the decision of `main`.** The law of the first rapid (#9164,
#9176, `operation/standing_top.rs`) refuses each probe that starts under the highest
stock that stands, on every post. An earlier version of this change had its own hold at
the post, for the way that six posts go. That law came after it and decides more, so the
hold is gone: it held two kinds of programs that `main` posts clear (a pattern folder
before the probe, and "Go home" before the probe), and its message could name another
height than the one of `main`.

What this change adds to that law: a probe that `main` refuses for a clearance under the
stock gets, with one new generation, a clearance of 25 over that stock where the machine
has the stroke, and then posts.

**#9272 after the base of this branch.** The text of the next paragraph is true on the
base of this branch. `main` has the fix of #9272 since: its law refuses a start on the
top of the stock that stands too, to the rounding of the posted number. After the merge
with `main`, a clearance on the stock is refused at the post as on `main`, and the rule
of this version does not raise it.

**Left open, not solved here (#9272).** The law of `main` refuses a start under the
stock. A start at exactly the height of the stock is not under it, so it posts: the
stylus slides on the top (depth 0.000; in inches the rounding can put it up to 0.0013 mm
under). This change does not touch such a clearance: from 0.002 under the stock up, the
path and the program are the ones of `main`. An earlier version raised it where there
was room. That lost a program that `main` posts: at the first generation the operations
after the probe have no path, so the room is not proved, and a drill after the raised
probe was then past the length of the Z slide (Tormach 770M, stock and clearance 311,
test `a_clearance_on_the_stock_stays_at_the_first_generation_and_the_program_posts`).
A clearance under the stock is one that `main` refuses, so a raise of it can lose no
program.

**What the posts write** between the operation before the probe and its first touch, read
from the programs:

| Post | Motion |
|---|---|
| Fanuc, Doosan DNM | `G43 H.. Z<clearance>` where the tool is, then across |
| Siemens 840D, Mazak | down to the clearance where the tool is, then across |
| Mach4 | `G91 G28 Z0.`, then down where the tool is, then across |
| LinuxCNC | `G53 G0 Z0`, then down where the tool is, then across |
| Tormach PathPilot | `G53 G0 Z0`, `G30`, then down, then across |
| Haas | `G53 G0 Z0.`, across at the top of the machine, then down at the probe point. On a machine that states no safe retract (LinuxCNC 3-axis): down where the tool is, then across, as Fanuc |

No post is judged apart by this change. Two tests read this from the real programs:
`no_post_states_a_height_under_the_start_of_the_path` and
`haas_goes_down_then_across_on_a_machine_that_states_no_safe_retract`.

**The stock when the path is made** is the highest of:

- the grid of the program simulation, all of it;
- the grid of the carried stock, all of it;
- the ridge of an uncut tilted block, where the simulation reads it too low. It counts
  only where the column beside it is not cut. A Face that took the ridge off leaves the
  grid as the stock;
- a block that stands round a model. It is in no simulation, so it is not proved to
  stand. It raises a clearance where there is room. It holds no program.

"On the stock" is from 0.002 mm under its top: a program states 0.001 mm or 0.0001 in.

**Not solved here: a block that no cut makes known.** The stock above is read from the
operations that cut before the probe. The block of a setup before it, with no cut before
the probe in the program (a setup with only its own probe, or with no operation), is in
no segment of that walk. The probe is not raised over it. Where a simulation knows the
block, `main` refuses the program at the post; where none does, the program posts with
its first rapid under the top of that block, on `main` and here. No loss, and no gain.
This is #9357. `main` closed it after the base of this branch (#9375): the post gives a
note that names the block, and it does not hold the program.

**The room** is read by the two laws of the machine check: the end of the Z travel, and
the Z stroke over the span of the setup at the gauge line, with the paths that exist when
the probe is made. A machine whose Z is inverted, or a setup whose Z is flipped, is not
read: the clearance is the one that the user set.

**The room at the first generation is not proved.** The probe is the first operation of
its setup, so the operations after it have no path when it is made first. A raised probe
and a deep operation after it can then be past the length of the Z slide together. Only
a probe that `main` refuses is raised, so no program is lost. The refusal of the slide
gets a second line with the reason (`raised_in_the_span`): the probe, the height of the
stock, the height that it went to, and "generate it again". A new path is made with the
paths of today, keeps the clearance of the user, and `main` then names the stock.

**No room for 25 over the stock.** Settled by the owner: the program is held. The path
keeps the clearance of the user, and the law of `main` refuses it at the post with the
height of the stock. The end of the stroke is not taken in place of the margin.

**Another machine after the path was made.** A raised clearance can be past the Z stroke
of the new machine. The machine check holds the program, and this change puts the reason
before the numbers of the stroke: the probe, the height of the stock, the height that it
went to, and the end of the stroke. A new path has no room for 25 on that machine, so
"generate it again" alone would not help. The advice is a clearance over that stock and
in the stroke. Where the stroke ends under the stock, the message says that this machine
has no stroke over it.

The touch point, and so the height that the work offset gets, does not change.

**A path can differ from the one that a new generation gives, and read Ok.** That is the
price of no stamp. The law of `main` judges the path that exists.

**Earlier versions of this change, and why they went.**

- 25 over the stock beside, always: it held a program with a clearance of 330 over a
  stock of 316 and a stroke that ends at 336.55.
- The highest stock in all the setup as the reason to hold: `main` now has that law
  itself, for the first rapid of each operation.
- A hold at the post for the way that six posts go: see above.
- The ridge of the uncut block within four cells of the grid: it raised a clearance that
  was over all the stock, where a Face took the ridge off.
- A stamp that moved for a clearance near a block: files read Stale and got the same
  path back.

**Not in this change.**

- The heights page of the operation shows the clearance that the user set, not the raised
  one. It shows a draft, which has no path yet. The setup sheet and the program are right.
- An operation in the setup of the probe that goes lower at the gauge line, and that is
  added, or generated again with a lower floor, after the path of the probe was made,
  can take the room away. The machine check then holds the program, with the reason
  above.
- A clearance that the user fixed is raised with no note when the path is generated. The
  path, the `CLR` column of the setup sheet and the program show the height. `main` does
  the same for the margin over the own block.
- Each other operation in a setup with a small block of its own. Its clearance is from
  that block. The laws of `main` (#9164, #9175) read these paths at the post.
- The body of the probe on its way down to the touch, against the stock beside it
  (#9175 on `main` reads the shank and the holder in the moves of the path).

**Cost to change later.** Small: the rule is `room::clear_of`, one function.

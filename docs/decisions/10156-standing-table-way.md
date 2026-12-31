## #10156 - A clamp beside a B table that a post never turns is read where it stands

**What was decided.** A post that writes A alone never turns a B table under an
A head. For such a post the gate now reads the steel that stands still in the
frame of the part on the whole path. It is one rule, with no list of angles:

- A move that A alone makes as the path states it is read as stated. Its tool is
  in the YZ plane at the two ends.
- A move that A makes on its own way is read on that way, in pieces, as before
  (#9846). The letters of that move are not read: they turn a B that stands.
- The line of the operation is not used. This table turns nothing about it.

**The way out is part of the program.** After the last move the post sends Z home
with the head still tilted (#9847). The joint solver had the table at B 180
there, so up on the machine was read as down on the part. Beside a table that
stands, the tool is now read straight up, against each fixture.

**Why.** Past A 90 the letters of a pose say B 180 (A 120 is A 60 B 180). The
gate took them to the joint solver, turned the table to B 180, and read the
clamp there. The program leaves B at zero, and the shank went through the clamp
with no message. Only a turn on a way of its own was read right.

**This is the second line.** #9901 is on `main`: the Haas, Tormach PathPilot and
LinuxCNC posts refuse each tilt of a head. So no shipped post writes these
programs, and no program of a shipped post changes. A script that a user saved
before #9901 does not refuse. The tests use such a script.

**The reading by the joints stays beside it.** The gate knows that a script does
not call the solver. It does not know which letters the script writes. A script
of a user can write the B of the letters, and then the table does turn. So this
change only adds findings, and nothing that `main` holds is released.

**A pose off the YZ plane** keeps the reading by the joints only. A post that
writes A alone refuses it by name, so there is no program with a table that stands.

**What was measured.** 3,600 random jobs with a program, 600 on each of six
machines (the B table with no end, or with a travel; it can wrap, or not). Poses
on the two sides of A 90, a feed or a rapid, the clamp on the tool, near it or
far from it. The judge reads the A words in the text of the program and shares
no code with the laws. It has its own geometry.

| By the A words | `main` | This change |
|---|---|---|
| struck, and no message | 828 | 0 |
| struck, and held | 1,075 | 1,903 |
| clear by 0.5 mm or more, and posted | 949 | 900 |
| clear by 0.5 mm or more, and held | 723 | 772 |
| within 0.5 mm: not judged | 25 | 25 |

**Which right jobs are held now.** 49 of the 949, all with a script that is not
shipped. They are one kind: a clamp near a leaning tool, 41 on a feed and 8 on a
rapid. The shared laws put an upright column round a leaning tool, and
that column is wider than the tool. They do the same at A 60 on `main`.

**Which right jobs were held before.** 723, and they stay held: the reading by
the joints has the clamp at B 180, and with these programs it is not there.

**Considered and dropped.**

- To replace the reading by the joints. It would release the 723 jobs. But a
  script that writes the B of the letters would lose its only right reading.
- To read the letters of each move. From A 60 to A 120 they turn B by 180
  degrees. That holds a clamp that no tool comes near.
- A narrower column in the shared laws. It is a change for each machine.

**Limits that stay.**

- The way out is read against the fixtures only. Against the part and the stock it
  is still read with the table at B 180 (#10310).
- The random jobs do not have the way out. Two pins have it.
- The clearance report says "not computed" for a path past A 90, as before.

**Cost to change later.** Low: `as_stated_by_a` and one reading in
`fixture_pole_b::swept_hits`, and `operation::tilted_retract::standing` (app crate).

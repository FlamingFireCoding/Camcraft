## #9464 - a PathPilot tap row imports with the pitch not set

**Decided:** a tap row follows the rule of #7153 for thread mills. The table
imports, the tap has pitch 0 (not set), and the answer of the import names
it. A project keeps it, held by name. The hold is in the one door that the
creation, the generation and the post read (`tool_gate::repair_hold`), so no
operation takes the tap and no cached path of it posts until the user states
the pitch. A tap with no pitch marks no hole as tapped and is not suggested.
A `.camtools` export of it is refused by name, because the reader refuses
such a file whole.

**Why:** the format has no pitch column. A pitch of 0 has no safe feed, and
"M4" has a coarse and a fine pitch.

**Dropped:** reading a pitch from the description ("M6x0.5", "1/4-20"): the
thread-mill rule does not read it, and the two must agree. Skipping the row:
it loses the tool and its number.

**Cost to change later:** small. A reader of stated pitches goes into
`tool_table_pathpilot_desc.rs`, for taps and thread mills together.

## #9469 - a PathPilot spot drill row, and its point angle

**Decided:** "spot drill", "spotting drill", "spotdrill" and "NC spot" give
the kind `spot_drill`. The words must stand together, and "after", "for",
"no" and like words before them speak of a different tool. One angle in
degrees from 60 to 150 is read. Without it the tool gets 120 degrees, and
the answer says that this is a guess.

**Why:** the angle sets the posted depth. Of the two usual angles, 90 and
120, the guess of 120 gives the smaller depth: a 90 degree tool then makes
a spot that is too small, which can be cut again. The guess of 90 with a
120 degree tool makes a spot that is too wide.

**Dropped:** 90 degrees, the start value of the tool page, for that reason.
118 degrees, the twist drill value: it is no usual spot drill angle. A hold
like that of the tap: the issue asks for a message, and the wrong angle here
is on the shallow side.

**Cost to change later:** one constant, `GUESSED_ANGLE`. A name without an
angle exports only with that value, as a "drill" does with 118 degrees.

## #9464 - a PathPilot tap row imports with the pitch not set

**Decided:** a tap row follows the rule of #7153 for thread mills. The table
imports, the tap has pitch 0 (not set), and the answer of the import names
it. A project keeps it, held by name. The hold is in the one door that the
creation, the generation and the post read (`tool_gate::repair_hold`), so no
operation takes the tap and no cached path of it posts until the user states
the pitch. A tap with no pitch marks no hole as tapped and is not suggested.
A `.camtools` export follows the thread mill too: the file is written, and
the reader refuses it by name until the user states the pitch and exports
again.

**Why:** the format has no pitch column. A pitch of 0 has no safe feed, and
"M4" has a coarse and a fine pitch.

**Dropped:** reading a pitch from the description ("M6x0.5", "1/4-20"): the
thread-mill rule does not read it, and the two must agree. Skipping the row:
it loses the tool and its number.

**Cost to change later:** small. A reader of stated pitches goes into
`tool_table_pathpilot_desc.rs`, for taps and thread mills together.

## #9464 - "tap drill" is a drill

**Decided:** "tap drill" as one name, and a "drill for M4 tap", are drills.
"drill" ahead of "tap" with a thread size is a drill too. A row that is as
wide as its thread (over 0.97 of it), a "combination" or "combo" tool, and
words that do not decide are taps.

**Why:** a drill read as a tap is held and cuts nothing. A tap read as a
drill breaks in the hole. So a tap is the reading in doubt.

**Dropped:** "drill" anywhere in the name gives a drill: "drill tap M4" is
a tool that taps.

**Cost to change later:** small, all in `tool_table_pathpilot_tap.rs`.

## #9469 - a PathPilot spot drill row, and its point angle

**Decided:** "spot drill", "spotting drill", "spotdrill" and "NC spot" give
the kind `spot_drill`. The words must stand together, and "after", "for",
"no" and like words before them speak of a different tool. One angle in
degrees from 60 to 150 is read. Without it the tool gets 120 degrees, and
the answer says that this is a guess.

**Why:** the angle sets the posted depth. Of the two usual angles, 90 and
120, a guess that is too blunt makes the spot too small, and it can be cut
again. A guess of 90 makes it too deep and marks the part when the real tool
is 120.

**Dropped:** 90 degrees, the start value of the tool page, for that reason.
118 degrees, the twist drill value: it is no usual spot drill angle. A hold
like that of the tap: the issue asks for a message, and the wrong angle here
is on the shallow side.

**Export:** a tool that an import from before this change left as a drill
with "Spot Drill" in its name exports the same file as before. The answer
has a note that the name reads back as a spot drill.

**Cost to change later:** one constant, `GUESSED_ANGLE`. A spot drill with
no angle in its name exports only with that value, as a "drill" does with
118 degrees.

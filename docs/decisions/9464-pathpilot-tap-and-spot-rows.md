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

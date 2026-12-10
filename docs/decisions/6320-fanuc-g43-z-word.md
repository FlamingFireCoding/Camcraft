## #6320 - The Fanuc mill post turns G43 on in a rapid with its Z word

**What was decided.** At each tool change the Fanuc mill post
(`assets/posts/fanuc.cps`) writes `G00 G43 H<n> Z<clearance>` in one
block, right after `T<n> M6`, before the spindle start. The height is the
section's ClearancePlane, else its RetractPlane: the height that the first
X/Y traverse already used (#1633). The first traverse then does not
write that height again. It writes its own Z-only rapid only when its
height differs (a first rapid above the clearance) or when Z has left the
G43 height (a G43.4 arm, or a new section). A section
that states neither plane keeps the bare `G43 H<n>`: its first X/Y
traverse is already refused by name (#1633), so the program is not
written. This is option 1 of the issue.

**Why.** G43 adds the H value to the end point of its own block. If the
block has no axis word, a control with parameter 5006 bit 6 (TOS) = 0
moves Z by the offset value, and the program does not state that move.
With TOS = 1 the control shifts the coordinate system and does not move
Z. (0i-F Operator's Manual for Machining Center B-64604EN-2/01, PDF
p. 142 and p. 147; FANUC America D74F-0210-PB11, PDF p. 159.) When the
Z word is in the G43 block, the tool goes straight to the compensated
clearance height on both settings. The post states no move that the
program does not show. This does not depend on the TOS value of the
machine, and no manual gives its factory value.

**Dropped.**
- Option 2 of the issue: a machine-file field for TOS, with the bare
  block only where the field says 1. It adds a field and a refusal for
  each machine that does not state it, and the one-block form is safe on
  both values.
- Putting the G43 block after the spindle start, at the first traverse.
  The issue asks for G43 H Z and then the X/Y positioning. A later block
  also leaves more lines between the tool change and the offset, so more
  output (probe and cycle paths) would have to keep the height state.

**Not changed.** The Haas, Mazak, Doosan DNM, Mach3 and Mach4 posts write
their own bare `G43 H<n>` after `T.. M6`. None of them uses the Fanuc
output, so they are follow-ups and not part of this change. The
`camcraft-gcode` read-back reads the new block as a rapid to the
clearance height. A G43 block below the clearance still fails the
`clearance` rule at the X/Y traverse after it (pinned in
`readback/clearance.rs`).

**Cost to change.** Low: one function in `fanuc.cps` (`lengthOffsetOn`)
and the height check in `xyFirst`. The goldens show each change.

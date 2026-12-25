# The tool length in the machine checks of camcraft-sim (#9060)

`camcraft-sim check --machine` put the spindle nose at the tool tip. The Z
slide of a real machine carries the gauge line, one whole tool length higher.
A move past the upper Z stop could pass, and a cut near the table could fail.

## The rule

The spindle nose is at the tip plus the whole length of the tool. The length is
flute + shank + holder from `--tools` or the sim job, as for the span of Z
(#5903). `check::gauge` has the one function for it.

The `machine model` check, the `mechanical limits` check and the machine in the
3D pane use the rule. The position in their findings is the position of the
slide, which is what a control shows as the machine position.

## What `--wcs` means

`--wcs` is the machine position of the spindle nose when the nose is at the
zero of the work offset. This is the work offset of a control that has a
positive length in its tool table. A shop that keeps negative tool lengths and
a Z of 0 in `G54` must give the sum, not its `G54` value.

## Reference moves

`G53`, `G28` and `G30` state a place of the gauge line. The parser has one
point, the tip, and it puts the tip there. `gauge::settle` puts the tip one
length lower, for the end of such a move and for each move that stays at that
Z. A Z word of the program ends it, but an increment (`G91`) from there does
not. The intermediate point of a `G28` is a place of the tip.

This changes the moves that each check and the playback read, not only the two
machine checks. The tip after `G53 G0 Z0` is now where it is on the machine.

## Not known, not guessed

- A tool with no flute or no holder length has no whole length. The machine
  model check and the Z stop are named as not judged for its lines. The X and Y
  stops are judged. The machine is not drawn there, and the pane says why.
- The run reads a program as if the length compensation (`G43`) is on at each
  move. A program that cuts before its `G43` is not found by this check.
- The length in the T map is the nominal length. The stick-out of the tool in
  the machine can be different.
- `machine limits` compares `travel` with program coordinates, as before.

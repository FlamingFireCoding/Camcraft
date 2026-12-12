## #5054 - Plasma path rules under control compensation (G41/G42)

**What was decided.** The path rules and action points of #4583 are cut
under control compensation instead of refused at the door. Rule by rule:

- **Corner rule:** supported. Under G41/G42 the post writes the part
  contour, so the corners are read there (the part's own vertices) and
  the distances before and after run along the part contour.
- **Cut end rule:** supported, measured along the part contour; the
  stretch covers the G40 cancel block (the lead-out) whole.
- **Lead-in rule:** supported; it covers the G41/G42 engage block (the
  lead-in) whole.
- **Small-hole THC lock:** unchanged. A small hole already rides the
  computer's offset under G41/G42 (its rule has no lead-out for the
  cancel), so its lock sits on its own moves.
- **Action points:** supported; the point is projected onto the part
  contour and its length runs along it.
- **Corner dwell (#5053):** not here; #6746 owns it.

The programmed contour is split at the rule boundaries and each piece
takes its feed factor. Each boundary is carried to the kerf path at the
point the control's offset puts the torch (the part point offset by the
kerf radius, normal to its travel, or the meeting of the two offset
edges at an inside vertex), the kerf path is split there with the same
marks, and `CompSpan` gains `anchors`: for each programmed move, the last
kerf move it stands for. The post places a THC lock or a signal record
before the programmed move whose run of kerf moves holds the span's
first move, and after the one that ends on its last move.

Two laws keep the control able to offset what it is given:

1. The engage and cancel blocks are never split. A stretch that reaches
   into one covers it whole: the slowed and locked stretch grows, never
   shrinks, and the notes say so.
2. A boundary whose offset point is not on the kerf path the computer
   proved (within the kerf law's 0.025 mm) is refused by name. That is a
   boundary inside a corner closer than the kerf radius, where the
   control's offset has already turned the corner; splitting the part
   contour there would hand the control a block it offsets to nothing.

**Why.** "Never gouge, refuse by name": the rules must reach the program
that is actually written (the programmed contour), and the THC records
must stand where the torch is slowed. The kerf-path rules cannot reach
the program under G41/G42 without a correspondence between the two
paths, and the anchors are that correspondence, stated once by the
generator instead of guessed by the post.

**Dropped.**
- Measuring the rules on the kerf path and projecting the boundaries
  onto the part contour: every point of a convex corner's round join
  projects to the vertex, so stretches would collapse there, and an inside
  corner's kerf vertex has no single foot.
- Laying the kerf and programmed paths piece for piece (equal counts) so
  the post could pair them by position: it would split programmed blocks
  only to match counts, and a split near an inside corner is the unsound
  case above.
- Snapping a boundary in an inside corner to the vertex: a silent repair
  that shortens the slowed stretch. It is refused instead; the user picks
  the distances.
- Keeping the refusal: the issue asks for the rules under G41/G42, and
  THC lock at corners is the main reason to use them.

**Interaction.** #6746 (corner dwell, open) adds a dwell to the corner
rule on the kerf pieces. This PR's programmed marks do not carry a dwell,
so whichever of the two merges second must refuse a corner dwell under
G41/G42 at the door (`PlasmaParams::door`): without that the dwell would
be dropped from a compensated contour.

**Cost to change later.** `anchors` is an additive field (absent in old
caches and every other generator: the old law). A span with anchors is
refused by the climb reversal; teaching it to reverse the anchors is a
local change in `cl::transform_climb`.

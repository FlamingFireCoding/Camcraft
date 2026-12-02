## #4720 - 2D Contour and Pocket: choose where a vertical descent changes from rapid to feed

**What was decided.** A new approach field, `feed_start`
(`camcraft_motion::feed_start::FeedStart`), with three values:

- `Auto` (the default): the plunge height decides, as before. No path,
  file or digest changes.
- `AboveMaterial(h)`: the rapid stops `h` mm (zero included) above the
  material top at that descent. On a later pocket level the material top
  is the floor of the level above.
- `AbsoluteZ(z)`: the rapid stops at `z`.

A stated height applies only to 2D Contour and Pocket. Both use a shared
rapid-stop rule for their planar plunges. Contour also uses it for open
runs, tab-window dives, repeat pecks and stay-down seam plunges.
Helix, ramp and arc entries keep their own start heights. A stated height
under the material top adds a note with the new `FEED_START_REFUSAL`
prefix. `approach::refusal` turns that note into the generator's error.
So the operation is refused by name, and no path is posted. A stated
height above the tool's current Z gives no rapid, and the whole descent
feeds. A stated height is not held under the retract plane, because the
operator chose it.

The closed contour's ring-to-ring dive (`contour_link::ring_link`) follows
a stated height too. With the pass link `Clearance`, the dive starts from
the clearance plane: the rapid stops at the stated height, or the whole
descent feeds when that height is above the clearance plane. Auto keeps
the earlier rapid to the retract plane, so Auto paths do not change.
With a stated height, each repeat peck retracts to the contour's hop
plane. It uses that plane to reach a stated height above the Auto peck
retract. A stay-down seam plunge already on the last cut plane feeds
from there.

The file holds `"feed_start": {"mode": "above_material" | "absolute_z",
"value": <mm>}`. It is written only when a height is stated. The MCP
`edit_operation` patch merges JSON objects. An externally tagged enum
(`{"absolute_z": 1}`) could not change its mode in one patch, so the mode
and the value are flat keys. A negative or non-finite offset, or a
non-finite Z, is refused when the command is made (`sane.rs`, the
`Approach::validate` door).

The UI shows a "Feed start" group on the Lead in / Lead out tab of the 2D
Contour (`c`) and the 2D Pocket (`p`) only.

**Why.** The issue asks for an explicit feed-start height with the
automatic descent kept as the default, and for a named refusal of a
rapid into material. One new enum keeps `plunge_height` and its meaning
(and every saved file) unchanged.

**Dropped.**

- Reuse `plunge_height` with a new meaning for zero: this would change
  every saved file that has `plunge_height: 0` (today "feed the whole
  way").
- Apply the stated height to the 3D ladders and the other 2D kinds: the
  issue names the 2D Contour and Pocket. The field is shared by all kinds
  (`Links`), so MCP can store a stated height on a kind that does not read
  it. It is then saved but has no effect. The UI does not offer it there.

**Cost to change later.** Another planar ladder can opt in by using
`Motion::with_links_and_feed_start`. A refusal for kinds that do not
read it would go in `sane.rs`.

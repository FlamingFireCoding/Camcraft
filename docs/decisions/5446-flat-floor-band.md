## #5446 - A flat floor level stays on that floor

A flat up-facing face still adds the level `face + stock to leave`. The
ladder cuts that level only on the face grown by the tool radius plus the
radial allowance, inside the axis-aligned bounds of the part section
just under that face. Stock and air outside those bounds stay on the
level, so a face mill still enters from the air and stock past the part
is still cleared. An open notch is inside the bounds, so it keeps the
stepdown. A regular ladder plane
within that same allowance below the flat gives the band to the flat level
and keeps the stepdown on the rest of the region. A flat that lands on a
ladder plane stays one full level.

The Z list is unchanged. The area limit lives in the ladder, which already
holds each level's target, so the level-count tests and the rotary
air-split ladder (it does not discover flats) stay as they are. The band
is the reach `tool_fit` insets, so the cutter centre fills the face.

Dropped: deleting the nearby ladder plane. The rest of the region still
needs that step. Dropped: hanging a polygon off the Z list. Callers that
only want the heights would all grow a region argument.

The band is one allowance wider than the tool's metal, so a deeper plane
can leave a ring about that wide uncut around the face. Cutting the ring
would be the second lap this issue refuses. Narrowing the band to the raw
face would leave the rim of the floor uncut.

## #5446 - A flat floor level stays on that floor

A flat up-facing face still adds the level `face + stock to leave`. The
ladder cuts that level only on the face grown by the tool radius plus the
radial allowance. Stock past the part and the floor round a raised
feature wait for the next regular plane, so that plane keeps its full
stepdown there. A regular ladder plane
within that same allowance below the flat gives the band to the flat level
and keeps the stepdown on the rest of the region. A flat that lands on a
ladder plane stays one full level.

The Z list is the floor discovery's list. A refresh onto main keeps the
#5795 predicate in that discovery: a face whose corners differ by at most
1e-6 mm, and a floor within 1e-3 mm over Bottom Z when the allowance is 0.
This issue adds no level of its own. The area limit lives in the ladder, which already
holds each level's target, so the level-count tests and the rotary
air-split ladder (it does not discover flats) stay as they are. The band
is the reach `tool_fit` insets, so the cutter centre fills the face.

Dropped: keeping the area outside the bounds of the part section under
the flat on the flat level. On a raised rib or post that area is the
whole open floor, so the flat level was again a full lap, 0.2 or 0.3 mm
over the next plane (#5446 review, the rest catalog plate). A band level
enters as each other closed level: the ladder's entry law, and the
cleared plane of the last whole level for the rapids.

Dropped: deleting the nearby ladder plane. The rest of the region still
needs that step. Dropped: hanging a polygon off the Z list. Callers that
only want the heights would all grow a region argument.

The band is one allowance wider than the tool's metal, so a deeper plane
can leave a ring about that wide uncut around the face. Cutting the ring
would be the second lap this issue refuses. Narrowing the band to the raw
face would leave the rim of the floor uncut. The deeper plane subtracts
that band from the cutter centre after the one tool inset. Subtracting it
before the inset would inset twice and leave a ring two allowances wide.

A flat band does not clear the whole region, and neither does a plane that
gave a band up. The ladder keeps the previous whole-region plane for the
next entry, so that entry does not rapid through stock the band left
standing.

## #4855 - Envelope rapid out of a cut: the edge keeps that cut's engagement, and the swarf tolerance has a bound

**Decided.** On an envelope rapid out of a cut (`verify::solid::judged`,
`rapids_only`, the rapid follows a cutting move that ends where it starts,
no pose change along it), the cutting edge's allowance is the engagement
the cut left it with: the least allowance, from the gouge tolerance up to
the finish tolerance, under which the edge standing at the rapid's start
enters nothing (`solid::engagement`, bisection to 1e-6 mm, read from
above). Before, the edge kept the whole finish tolerance along the whole
rapid. The shank and holder keep the gouge tolerance, and a lift up the
tool's own axis keeps its column rule, both as before.

The Swarf and Advanced Swarf `tolerance` is at most
`SWARF_TOLERANCE_MAX` = 1.0 mm. A larger value is refused by field and
value (`OpParams::named_refusal`) when the operation is created or
edited: "tolerance must be at most 1 mm for a swarf operation (got X)".

**Why.** The issue's Expected: the flute allowance on a rapid out of a cut
is at most the engagement of that cut, and a rapid that drives the edge
deeper is convicted by the rapid law itself (`RapidInPart`), not only by
the column law (`RapidInStock`). Measuring the engagement at the start
pose covers every direction the issue names (a dive straight down, a dive
with a sideways step, and a sideways step into a wall) with one rule, and
it can only be tighter than the #4684 budget: it is never above the finish
tolerance and never below the gouge tolerance. The finish law already
judged the start pose on the cut. A swarf finish budget above 1 mm is a
roughing allowance, not a finish tolerance; the shipped example and every
test fixture use 0.05 to 0.3 mm.

**Dropped.** A bound by the axial drop of the rapid alone (no allowance
when the rapid moves down its tool axis): it misses a sideways step into
a wall, and it would convict a rapid that moves down and away from the
face it touched. A cap on the finish tolerance inside `camcraft-sim` for
every envelope kind (Finish3D, the 5-axis and rotary kinds): those kinds
read the same tolerance as their scallop and ladder budget, so a bound
there is a product decision for each kind. The engagement rule already
makes the rapid's allowance independent of the tolerance's size beyond
what the cut itself went into. A refusal at project load: the bound is a
command door, as the other `named_refusal` rules are.

**Cost.** Up to about 20 zero-length edge reads (`SolidIndex::hits`) for
each envelope rapid out of a cut whose edge touches the model at its
start, and one read when it does not; no other rapid pays. Changing the
bound later is the one constant and its pin
(`operations::swarf_tolerance_bound`).

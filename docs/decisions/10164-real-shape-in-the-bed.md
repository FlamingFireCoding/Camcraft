# docs/decisions/10164-real-shape-in-the-bed

## #10164 - The bed of a vise is asked for the shape that is drawn

**What was decided.** The rule for the bed of a built-in vise (#9674, #10061) reads the facets of
a piece, and not its sizes. An import over a block keeps the sizes of the old block, so the old
rule read a block that is not there.

- **What is asked**: a block, a pair of parallels, a step block, a soft jaw, and a fixture that is
  a file or a drawn profile. Each one with and without an import.
- **A hold, and no warning.** The issue leaves the choice between a hold and a warning for a shape
  whose box is in the bed and whose steel can be clear of it. The rule does not use the box. It
  cuts each facet at the sides of the bed, so steel beside the bed is clear, and steel in the bed
  is there. A fixture from a file gets the same hold: the job of the issue posts with it too.
- **The touch stays 0.02 mm**, on each axis of the vise.
- **The depth** is the height from the lowest to the highest steel of the piece in the bed. For a
  block and for a pair on one level that is the number of before.
- **A body that is wider than the bed** has no wall in it. The vertical line through its face, or
  through the middle of the bed, tells where its steel is.
- **A sheet and an open mesh** can have one height only in the bed. That is a hold too, and the
  depth is how far this height is under the floor.

**Why.** On the machine the piece stands on the floor, higher than it is drawn. The checks then
read the cutter against steel in the wrong place, and the program posts.

**What was considered and dropped.**

- To ask if the mesh is still the one of the sizes, and to read the box when it is not (as #9983
  does for the jaws). Dropped: the box is in the bed where a leg stands beside the vise.
- A warning for a fixture from a file. Dropped: the program of the issue goes out with a warning.

**What it costs.** A user who draws a clamp or a stop from a file with steel in the bed of a vise
of CamCraft must move it to a touch before the post. "Raise the stock" refuses such a vise by the
same words, as it does for a block since #9674 (before, steel of a file there did not stop it). The other fixtures (a strap clamp, a plate, a
rotary subplate, a chuck, a mod vise) are not asked here, as before.

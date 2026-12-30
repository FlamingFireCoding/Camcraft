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
- **A vise with an imported shape has no known bed.** Its old sizes say nothing of its steel. A
  piece in the old bed is held only where the two real shapes share more than 0.02 mm of steel. The
  mesh test is the one that the post gate has already (`fixture_clash`). The text gives no depth,
  because the depth in the old bed is not true. Without this, a plain fixture beside an imported
  vise was held (a test of #9983).
- **Where that test cannot answer, the post says so**: an open mesh whose box meets the vise.
- **Steel in an imported vise that is said, and not held**: a soft jaw, which belongs in the vise
  (nobody knows where the jaws of that shape are), and each piece in the real steel away from the
  old bed. `main` posts these jobs without a word. Two fixtures in each other are an issue of their
  own (the decision on #9983), so there is no new hold here. Where `main` holds the setup, a soft
  jaw in the box round an imported vise keeps that hold (#9983).
- **A hold of `main` goes away only where nothing stands in anything else.** `main` holds a block by
  its old sizes in the bed, or by the old sizes of the vise. Where the real shapes are clear of the
  bed, the rule of #9983 is asked before the hold goes
  (https://github.com/NeoTech/Camcraft/pull/9983#issuecomment-8226032242): the box round the real
  shape meets no other fixture, and no two fixtures of the setup stand in each other. Without this,
  a block whose real shape left the bed for a jaw came out with a warning only.
- **One fault, one time.** The box rule of #9983 and this rule can both see a piece in the bed. What
  the first has said of the bed, or of the whole vise, the second does not say again.

**Why.** On the machine the piece stands on the floor, higher than it is drawn. The checks then
read the cutter against steel in the wrong place, and the program posts.

**What it frees and what it holds.** 12,000 random jobs with drawn and imported vises, blocks,
pairs, soft jaws and plain fixtures: on the floor, 0.01, 0.05, 1 and 5 mm in the bed, over its end,
under the vise and beside it. The judge shares no code with the check: it finds each fault with a
separating axis test of boxes, at the same touch of 0.02 mm. `main` is `8f8618a613`, and the head
of #9983 in this branch is `1183ecb277`.

| | Jobs |
|---|---|
| Held by both | 4,264 (4,057 with a fault, 207 with none) |
| Freed, with a real fault | 0 |
| Freed, with no fault | 715 |
| Newly held | 2,709, each with a real fault |
| Newly held, with no fault | 0 |
| Held by none | 4,312 (3,927 with no fault, 385 with one) |
| One fault said two times | 0 |

- The 715 are holds of `main` by the old sizes of an imported shape. The real steel is clear of
  each other fixture in all of them. #9983 alone frees a part of these: its own count, with its own
  jobs, is 164.
- At a vise with known sizes 7,312 pieces are in a bed, and each one is held.
- Of the 385, 169 have a piece in the steel of an imported vise: `main` says nothing, and now each
  such piece has a warning. The other 216 have no piece in a bed: two fixtures in each other, or a
  piece in a jaw. `main` posts them too, and they are not of this rule.

**What was considered and dropped.**

- To ask if the mesh is still the one of the sizes, and to read the box when it is not (as #9983
  does for the jaws). Dropped: the box is in the bed where a leg stands beside the vise.
- A warning for a fixture from a file. Dropped: the program of the issue goes out with a warning.
- For an imported vise, to hold where the piece meets the box round its real shape. Dropped as a
  reason for a new hold: that box has the room between the jaws in it, so right jobs that `main`
  posts would be refused.

**What it costs.** A user who draws a clamp or a stop from a file with steel in the bed of a vise
of CamCraft must move it to a touch before the post. "Raise the stock" refuses such a vise by the
same words, as it does for a block since #9674 (before, steel of a file there did not stop it). The
other fixtures (a strap clamp, a plate, a rotary subplate, a chuck, a mod vise) are not asked here,
as before.

## #6076 - Rotary Flow's guide picks become Side A / Side B chain selections

**Chosen:** the picked guide chains group into SIDE chains by connected
components - picks that connect end to end (endpoint match at the chain
machinery's micron vertex key) join into one ordered polyline per side, and
each further disconnected group is the next side (Side A, Side B, ... in
the grouping order; no explicit side field). Closure is the ANGULAR
EXTENT: each side's winding about the fitted/stated axis is read through
the unwrap's own law (exposed as `camcraft_motion::multiaxis::side_turns`),
and a side that does not wind a whole number of turns (within 0.05 turns)
refuses the full wrap by name in the program notes while the operation
falls back to the band between the sides as picked - never silent. The
swept-ball guard and the kernel interface are unchanged; the grouping
lives app-side (`operation::side_chains`), so only Rotary Flow's picks
group and every non-touching pick set resolves to the exact chains the
one-chain-per-pick walk always gave (the kernel's Lift digest pin and the
three-ring band pin stay byte-identical).

**Why:** the maintainer decided both halves on the issue thread
(2026-12-07): side assignment = connected components, closure = angular
extent (endpoint closure is not the test - a helix edge winds one turn and
passes, a partial arc refuses). The oval-with-angled-end report showed the
kernel receiving one chain per picked segment, so adjacent segments
(they meet at their corners) were refused as a crossed set, and non-adjacent
picks machined only the band between them - the partial wrap.

**Considered and dropped:**
- Capping the grouping at two sides with a refusal past them. Dropped: the
  shipped #2829 law lets three or more guide chains machine one band per
  adjacent pair with the shared boundary cut once, pinned by
  `three_ring_chains_cut_two_bands_and_the_boundary_once`; a two-side cap
  would regress that shipped behaviour, which neither the issue nor the
  maintainer's decisions named. The sides still read Side A / Side B for
  the two-side case the issue asks for; further sides keep counting
  (Side C, ...).
- An explicit side field set by the UI. Dropped: the maintainer chose
  connected components over it.
- Putting the closure note inside the kernel's `rotary_flow`. Dropped: the
  kernel's own digest pin (`the_lift_link_is_the_program_the_kernel_rode_before_spirals`)
  holds its notes verbatim, and the Lift program must stay the pre-spiral
  code path; the read is exposed from the kernel (`side_turns`) and the
  note is the app's, on the app's own note list.
- A loose fixed tolerance for "whole number of turns". Dropped in favour of
  0.05 turns with the reasoning in the code: a closed ring's unwrapped
  extent is exact to the vertex dust, a one-pitch helix edge to the mesh
  float, and an open loop is short by at most its one facet step; the
  smallest partial that matters is a quarter turn.

**Cost to change later:** the side count lives in the grouping (any number
of sides), so a future "exactly two slots" rule is one named refusal in
`drive_chains_of`'s RotaryFlow arm; the closure tolerance is one constant
(`CLOSURE_TOL_TURNS`).

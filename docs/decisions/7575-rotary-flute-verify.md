## #7575 - the rotary verify reads the flute against the part

**What happened.** The radial field law of the rotary kinds
(`operation::rotary_law::rotary_into` → `verify::rotary_hits`) used
the flute only to carve the standing radius `M`. It judged the shank
and holder bands (`ShankHit`) and the rapids (`RapidInStock`), but
never the flute against the part. The #7566 probe proved it: a ball
laid flute-first on a 50 mm flat of the R19 obround, moved 0.05 mm and
then 0.5 mm into the flat, was silent. At 2 mm it was reported only
because the shank then met the arc. Today's rotary kinds cut with the
ball tip on a radial pose, where the kernels' proofs keep the flute
clear, but a pose that brings the flute down to the part (a lateral
shift, a lean, the side contact of #7565) had no verify behind it.

**What was decided.**

- `Field::carve` already merges the flute's carving solids (the ball,
  the flute cylinder up to `flute_len`) into runs per ray. The same
  runs are now read against the part's own radius `P`, which no cut
  lowers. A run that enters the part deeper than `flute_allow` makes the
  sample a flute gouge. This reads every rotary feed sample, whatever the pose.
- The depth is read along the normal of the facet that `P` was read
  on: the radial depth times |cos| of the angle between the ray and that
  normal (the cast stores it per cell). Under a plane facet this is
  exact, so a flute lying in tangent contact on a flat far off the
  crown is not over-read. A radial-only read put a flute 0.009 mm
  into the flat at 0.018 mm, which is past the budget. A facet with no
  normal keeps the radial read, which over-reads.
- `flute_allow` is the operation's finish budget,
  `tolerance.max(GOUGE_TOL)`, tightened by the model's excess like the
  other two allowances. A cut may stand that far off the model, as the
  envelope law's gouge gate allows for a 3-D finish. A non-finite or
  negative `flute_allow` is a law that cannot judge the flute: the path
  reads `EnvelopeUnjudged { why: Unjudgeable }` at the first cut, as
  main's #7156 reads a dead step, never a pass. It holds the post. (The
  first head of this PR said `Gouge` there; main's #7156 moved every
  could-not-judge arm of this law to `EnvelopeUnjudged`, and this
  refusal follows it.)
- The finding is the existing blocking `Warning::Gouge { at }` ("move N
  cuts past the finish surface"). There is no new variant, so the cache
  format does not change. One warning per move: a band hit on the same
  move keeps its named `ShankHit`, so the verdict of every case that
  was convicted before stays the same. A flute gouge outranks the
  advisory `SweepHit`.
- The read rides the carve's own walk of the cells: each flute piece's
  entry on a ray is read against `P` where the carve gathers it (the
  deepest entry of the merged runs is the deepest piece's entry). The
  carve rule and its hash map are main's, unchanged. A first cut sorted
  the intervals into a vector instead, and that cost 25 % on the
  oval-scale verify (13.5 s → 16.8 s for 1,984 moves in the test
  profile, three interleaved runs of each binary). Read in the walk it
  costs 0.5 % (13.49 s → 13.56 s).
- A legitimately side-cutting program stays silent: a flute that rides
  the part within the finish budget (the Contact mode of #7565/#7566)
  is read at its depth along the facet normal, and tangent contact or a
  depth inside the budget is no gouge. Pinned off the crown, where a
  radial read would over-read
  (`the_flute_depth_is_read_along_the_flats_normal_not_the_ray`).

**Limits, stated.** The field reads cell centres (0.25 mm): a gouge
narrower than a cell between two rays is not seen, as for the bands.
A deep gouge spans many cells, so at least one of them reads it. The part is read solid from the axis out to `P`, so
a flute in an undercut that a ray crosses twice reads as in the part (an
over-report). The bull nose is read by its enclosed core and the cone
not at all, as the carve reads them (the corner's reach is not judged).
At a grazing facet, or across an edge, the normal read is the facet plane's,
so it is only as good as the plane. Rays near the grazing facet read
the same intrusion from the facets next to it.

**Considered and dropped.**

- A new `FluteGouge` variant with a spot and a depth. `Gouge` is the
  verdict word for a cutter in the finished part, and it blocks the post.
  A new variant changes the cache format and every match site for no
  change in the verdict.
- Allowing only `GOUGE_TOL` (0.01 mm). The rotary kernels place the
  points within the operation's tolerance, and the verify lerps the tip
  straight between them, so a straight chord over a curve could read as
  a gouge. The finish budget is the promise the operation states.
- An exact mesh distance from the flute capsule for each flagged
  sample. It is more exact at edges, but it costs a facet search per
  sample. The facet normal costs one cosine per cell, computed once.

**Pins.** On main's own fixtures. In `operation::rotary_law_tests`
(the obround of #7565, through `rotary_into`):
`a_flute_in_the_part_is_a_gouge_that_blocks_the_post` (0.02, 0.05 and
0.5 mm into the flat are a `Gouge` that blocks the post; 2 mm keeps its
`ShankHit`, which also blocks), `a_flute_in_tangent_contact_is_silent`,
and `the_flute_budget_is_the_finish_budget_less_a_coarse_models_excess`.
In `verify::rotary_tests` (a square bar, flats 6 mm off the axis):
`a_flute_below_the_parts_surface_is_a_gouge_and_at_the_budget_silent`
(on the crown and 4 mm off it), `the_flute_depth_is_read_along_the_flats_normal_not_the_ray`,
`the_flute_read_does_not_hang_on_the_facets_winding`,
`a_flute_budget_no_number_holds_fails_closed`,
`a_flute_gouge_is_never_ranked_under_the_sweep_finding` and
`a_band_hit_on_the_same_move_keeps_its_named_finding`.

**Cost to change later.** Low. One field allowance, one read in the
carve, and one cosine per cell. A named flute variant can replace the
`Gouge` word later, with no change to the law.

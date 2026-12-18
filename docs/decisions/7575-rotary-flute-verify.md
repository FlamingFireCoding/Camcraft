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

- `Field::carve` walks the cells of each of the flute's carving solids
  (the ball, the flute cylinder up to `flute_len`). The same walk now
  reads the flute against the part's own radius `P`, which no cut
  lowers: each piece SHRUNK by `flute_allow` (`Shape::shrunk`: a ball's
  radius less the budget, a cylinder's radius less it and a free flat
  bottom raised by it) that enters below `P` on any ray is the flute
  more than `flute_allow` deep in the part. This reads every rotary
  feed sample, whatever the pose.
- Why the shrunk flute. A point of the shrunk flute inside the part is
  a part point with the whole `flute_allow` ball around it cut away:
  the cut stands more than the budget off the model there, along the
  face's own normal, whatever face it is. It is exact for a plane at any
  angle to the ray (a flat far off the crown, a 45 degree flank: a
  radial-only read put a flute 0.009 mm into a flat at 0.018 mm, past
  the budget) and for a wall normal to the axis, which no ray reads
  (a shoulder: the ray just past the wall reads the higher step's top).
  The first head of this PR read the radial depth times the cosine of
  the facet `P` was read on. At a shoulder that facet is the higher
  step's top (cosine 1), so a flute standing inside its budget against
  the wall read the whole step height: an internal pre-review measured
  a false blocking `Gouge` at 7 of 50 wall stations across a cell
  (budget 0.05 mm, 0.03 mm in) and 17 of 50 (0.1, 0.08). The shrunk
  read is silent at all 50 there and needs no normals.
- A pre-filter keeps the cost: a shrunk entry below `P` puts the whole
  piece's entry more than `flute_allow` below `P` along the same ray
  (or on the axis), so most cells stop at one subtraction. A piece too
  thin to shrink (radius at or under the budget) keeps the radial read,
  which over-reads. The foot of the flute cylinder on the ball's centre
  and the flute's top (where the shank goes on) are not shrunk: the
  union of the shrunk pieces is then the shrunk flute, or holds it.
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
  pose-sweep `SweepHit` (both block the post).
- The read rides the carve's own walk of the cells: each flute piece is
  read on a ray where the carve gathers its interval. The carve rule
  and its hash map are main's, unchanged. A first cut sorted
  the intervals into a vector instead, and that cost 25 % on the
  oval-scale verify (13.5 s → 16.8 s for 1,984 moves in the test
  profile, three interleaved runs of each binary). Read in the walk it
  costs 0.5 % (13.49 s → 13.56 s); the shrunk read's cost is in the
  PR body.
- A legitimately side-cutting program stays silent: a flute that rides
  the part within the finish budget (the Contact mode of #7565/#7566)
  is read at its depth along the face's normal, and tangent contact or a
  depth inside the budget is no gouge. Pinned off the crown, where a
  radial read would over-read
  (`the_flute_depth_is_read_along_the_flats_normal_not_the_ray`), and
  against a shoulder wall swept across a cell.

**Limits, stated.** The field reads cell centres (0.25 mm): a gouge
narrower than a cell between two rays is not seen, as for the bands.
A deep gouge spans many cells, so at least one of them reads it. On a
wall normal to the axis this is a station band: a flute that stands
past its budget by less than a cell is read only where a ray's station
falls inside the shrunk flute's reach past the wall (measured on the
pin's stepped shaft, 50 wall stations across a cell: budget 0.05 mm,
0.1 mm in: 11 of 50; 0.2 mm in: 31 of 50; a cell or more past the
budget: 50 of 50). The cosine read had the same band, starting at the
wall instead of at the budget (21 and 41 of 50 there), and paid for it
with the false gouges inside the budget. The part is read solid from
the axis out to `P`, so a flute in an undercut that a ray crosses
twice reads as in the part (an over-report). The bull nose is read by
its enclosed core and the cone not at all, as the carve reads them
(the corner's reach is not judged: a miss). Across a convex edge of
the part the shrunk read is the depth of the deepest part point under
the cut, which is the cut's distance from the model there.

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
  sample. It costs a facet search per sample; the shrunk read costs one
  more ray interval on the few cells past the pre-filter.
- The radial depth times the facet's cosine (this PR's first head): a
  false blocking gouge at a shoulder wall for a cut inside its budget
  (above).
- Reading `P` at the neighbouring rows too, to close the station band
  at an axial wall: it convicts a flute standing inside its budget
  beside the wall again (the higher row's `P` is not where the flute
  is).

**Pins.** On main's own fixtures. In `operation::rotary_law_flute_tests`
(the obround of #7565, through `rotary_into`; a module of its own so
it and #7664's pins in `rotary_law_tests` do not touch):
`a_flute_in_the_part_is_a_gouge_that_blocks_the_post` (0.02, 0.05 and
0.5 mm into the flat are a `Gouge` that blocks the post; 2 mm keeps its
`ShankHit`, which also blocks), `a_flute_in_tangent_contact_is_silent`,
and `the_flute_budget_is_the_finish_budget_less_a_coarse_models_excess`.
In `verify::rotary_flute_tests` (a square bar, flats 6 mm off the
axis, a stepped shaft and a tapered bar):
`a_flute_below_the_parts_surface_is_a_gouge_and_at_the_budget_silent`
(on the crown and 4 mm off it), `the_flute_depth_is_read_along_the_flats_normal_not_the_ray`,
`the_flute_read_does_not_hang_on_the_facets_winding`,
`a_flute_budget_no_number_holds_fails_closed` (`EnvelopeUnjudged`),
`a_flute_gouge_is_never_ranked_under_the_sweep_finding`,
`a_band_hit_on_the_same_move_keeps_its_named_finding`,
`a_flute_against_a_shoulder_wall_is_read_by_its_depth_into_the_wall`
(the 50-station sweep: 0 inside the budget, 50 a cell past it),
`a_flute_cylinder_in_the_part_is_a_gouge_with_the_ball_clear`,
`a_flat_end_mills_bottom_is_read_by_its_depth_too` and
`the_flute_read_holds_at_every_station_angle_and_lean` (across the
column wrap, upright and leaning).

**Cost to change later.** Low. One field allowance, one read in the
carve, and one shrunk interval on the cells past the pre-filter. A named flute variant can replace the
`Gouge` word later, with no change to the law.

## #4675 - CL arcs: one minimum chord, shared by the builder, the `.cl` writer and the stream writer (#3463, #3491)

**Decided.** One module of the cl crate, `cl::arc_floor`, holds the arc
floor and the writers' lattice law:

- `short_arc_on_lattice` is the stream writer's law of #3442 and #3474,
  moved from `post::cnc_arc_lattice` without a change. The post calls it
  from there, so a short arc in an outside `.cnc` file stays legal input
  and posts as before.
- `arc_under_floor` is that law plus the chord floor `MIN_ARC_CHORD =
  0.001` mm (one micrometre, the lattice step of the `.cnc` stream and the
  `.cl` dump): an arc of half a turn or less whose true in-plane chord is
  under one micrometre. `PathBuilder::push_arc` and `push_arc_in` give such
  an arc as the straight move to its end (a helix keeps its Z), and
  `cl::text::to_text` writes such a record as a `Feed`.
- **Law: a generator writes a full turn as two halves**, never as one arc
  record whose end is its start (#3491 item 2). An arc with equal true
  in-plane ends is a full turn stated as one record, and neither rule
  touches it. But float noise that puts the end of such a record a little
  ahead of its start makes it a short arc, and the floor (and the stream
  writer) give it as a straight move. `holes/full_turn_halves.rs` pins the
  law over Circular with its helix entry, both Bore strategies and Thread.
  #3491 names `docs/decisions/3442-coincident-arc-blocks.md` for this law;
  that file is not on `main`, so the law is stated here.

**Why.** Every generator site that #3463 names (the corner fillet at its
radius floor, `fit_arcs_sided`, the biarc refit, the arc lead) emits
through `push_arc` or `push_arc_in`, so one rule at the CL boundary covers
them all, and each new generator gets it for free. The `.cl` record has no
start: after the reader, a sub-micrometre arc has its end on its start and
posts as a full circle (the reproduction on #3491). The writer is the last
place that knows the true sweep, so it takes the same rule.

**Dropped.**
- A floor in each generator: five copies of one rule, and the next
  generator would miss it.
- The ring's `MIN_ARC_CHORD = 0.01` mm (`motion::ring_zig`) as the shared
  floor: ten times the issue's limit, and it would change real arcs of the
  shipped goldens. The ring keeps its own stricter floor.
- The chord floor in the post's input law: #3463 says that a short arc in
  an outside `.cnc` file stays legal input, so the post reads only the
  lattice law, as before.

**Output contracts.** A generator arc under one micrometre of chord now
reaches the toolpath, the simulation, the `.cl` file and the stream as
the straight move to its end; before, the stream writer (#3442) already
posted it as a straight move, so the posted G-code of such an arc does not
change. An arc of one micrometre or more is unchanged.

**Cost to change later.** Low: one constant and one function. A larger
floor changes real arcs and the goldens that hold them.

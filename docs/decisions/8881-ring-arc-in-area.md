## #8881 - A 3D Pocket ring arc stays in the cutter-centre area, or its run stays lines

**Decided:** After the ring levels of the 3-D rough (Offset rings, Waterline) fit their arcs, each arc is traced against the level's cutter-centre area, the area the plan proved (`machining3d::ring_arc_hold`). An arc whose trace stands more than 0.001 mm (`ARC_AREA_SLACK`) plus the radial stock to leave outside that area is posted as the lines of its own vertex run. The fit itself does not change; every other arc stays.

- The cause on the issue's boss: the fit (`fit_arcs_sided`) bounds each chord's bow at the fit tolerance, 0.01 mm, which is the verifier's whole gouge allowance. Where the ring runs along a corner of the area seen from outside it, the arc bows out of the area toward the part. On the boss that bow was 0.009 mm; the offset's round join chords already stand up to 0.005 mm inside the true offset, so the cut reached 0.0136 mm past the finish surface and `verify` held moves 95 and 111 (Waterline at stepover 1.2: moves 72 and 87).
- The level's arc note counts a held arc with the arcs that "could not be proved inside the cutter-centre area", the words the HSM arcs already use.
- The trace is read at a sagitta of 0.01 um between samples. The arc is also read where each of the area's corners near it faces it, because a corner can poke over the arc between two samples. Only the area's edges near the arc are read, and an arc that meets none of them is inside. One arc is read at 4096 even samples at most; a half turn past about r 136 mm is read coarser and the larger bow between its samples is added to its reading (0.00004 mm at r 500 mm), so a large ring keeps its arcs too.
- When the fitted segments do not map back onto the pass (an arc ends off it, a line leaves it, or the walk stops short), every arc of the pass is held and the pass posts as its own vertices. The fit never does this today; the floor must not depend on it.
- A positive leave is room the arc may spend: a fitted arc stands at most about 0.015 mm off its chords, so a rough with a leave of 0.02 mm or more posts the same program as before. A negative leave counts 0.

**Why:** The arc must not cut past a point the plan proved by more than the plan's own rounding. The two-sided vertex share (#689) and the side law (#1579) bound the arc at its vertices only; between them nothing held the bow toward the part under the allowance.

**Probe (head against a release build of main 7c5e11364426, 384 jobs):** 8 shapes (the issue's oval boss, a 32-sided frustum, a 64-sided cylinder, a square boss, an 8-sided oval, a 16-sided dome, a round pocket and a 16-sided oval pocket), 4 tools (flat 2, 3.175 and 6 mm, bull-nose 6 mm r1), Offset rings and Waterline, leave 0, 0.01 and 0.3, stepdown 0.7 and 1.5. 229 identical; 101 post with fewer arcs (all at leave 0, 3 at leave 0.01), with the same deepest feed and no finding; 6 that main held with "cuts past the finish surface" now post clean; 48 refused by name on both (a Waterline stepover over the reach of the bull-nose). No new refusal, no deeper feed. Every job at leave 0.3 is identical. The same jobs give the same counts on the final code merged with main 6e24de2969.

**Second probe (final code merged with main 6e24de2969, against that main):** 0 new refusals, 0 new findings of any severity, 0 deeper feeds, 0 changed rapids and 0 changes at a leave of 0.015 mm or more, over:

- 256 more MCP jobs (leaves 0, 0.005, 0.015 and 0.02): 135 identical, 83 post with fewer arcs, 6 that main held now post clean, 32 refused alike.
- 1512 3D Pocket jobs (9 shapes, 3 tools, open and closed footprints, 7 leaves, 2 stepdowns): 1218 identical, 280 differ, 14 refused alike.
- 168 **Multi-Axis Rough** jobs: 130 identical, 38 differ, all at leave 0. In 24 of them the tool's tilt changes too, not only the arcs: the poses are read from the base path, and an arc that bowed off an edge gave another reading than the edge's own vertices. A 32-sided frustum with Offset rings and a 10 degree lead (3.175 mm tool) goes from 26 leaned moves to 0; a 64-sided cylinder goes from 83 to 93 with Offset rings and from 81 to 52 with Waterline. The pose code did not change, and the points of the rapids and plunges are the same.
- 180 **Rotary Offset** jobs: 108 identical, 72 refused alike. No path carries an arc on either build.

**What it costs: a round wall at leave 0 is cut in facets.** The wall ring of a round pocket or a round island runs along the mesh's chords, so an arc through its vertices always bows out of the area by the ring's own sagitta. Past 0.001 mm that ring posts as the mesh's vertices. Main posted these arcs with a clean verify. With a 6 mm tool, Offset rings, one level set of 2.5 mm:

| Round pocket | Arcs, main to this | Moves, main to this |
|---|---|---|
| r 10 mm, 128 sides | 23 to 17 | 42 to 356 |
| r 20 mm, 140 sides (the STEP importer's 0.005 mm chord) | 64 to 54 | 90 to 430 |
| r 20 mm, 180 sides | 60 to 55 | 86 to 414 |
| r 20 mm, 360 sides | 59 to 57 | 88 to 523 |
| r 40 mm, 180 sides | 314 to 214 | 708 to 1060 |
| r 40 mm, 360 sides | 101 to 95 | 206 to 1100 |
| r 145 mm, 360 sides | 1218 to 1018 | 4400 to 5117 |

The facets are the points the plan proved, and at a leave of 0.01 mm or more every one of these pockets is identical to main. A 3D Pocket that leaves stock for a finish pass is therefore not affected. A larger slack for a wall that curves away from the tool, where no join chord adds to the bow, could keep these arcs; that needs its own proof against the verifier's mesh tightening and is a follow-up, not part of this fix.

**Golden:** The kernel baseline `kernel_pocket3d_rings_outside.cl` moves on purpose: one arc round the island corner (fitted at r 2.969 about a centre 0.031 mm off the corner) bowed out of the area and is now its seven chords. Its note now counts 2 of the 5 fitted arcs as not proved inside the area (the other one already stayed chords for a crossing), and 3, not 4, as crossing another feed.

**Considered and dropped:**

- A tighter fit tolerance for all ring arcs: it would drop arcs where no bow leaves the area, and still not bound the bow against the area's own rounding.
- A tighter slack of half the allowance (0.005 mm, the #689 share): with the round join chords (0.005 mm) the cut could still reach the whole allowance, and a coarse mesh tightens the verifier's allowance further.
- Reading only the bow toward the model: the area's edge is also the region's rim, which `verify` holds to the same allowance; the lines are the points the plan proved on both.
- The HSM arcs' proof (`arc_proof::proved`, its inscribed fan and tangent hull both inside the area): its hull leaves the area wherever a ring arc touches the wall, so it would refuse nearly every wall arc of a ring, also the ones that bow into the area.
- A change to `verify`: the verifier was right.

**Stamp:** A saved 3D Pocket, Rotary Offset or Multi-Axis Rough with Offset rings or Waterline and a radial leave under 0.02 mm reads Stale one time (`stamp_8881`). A program whose arcs all stayed reads Stale too, because the parameters do not show the bow. Each other operation keeps its stamp.

**Not covered:** `kernel_pocket3d_rings_outside.cl` has no arc left, so the kernel goldens' arc cover rests on the other goldens. Between two samples, a corner that leans over the arc sideways can read less than its full depth; the fit's own bow limit (0.01 mm) still bounds it, as on main.

**Cost to change later:** One module, one call in `ring_arcs` and one scoped salt. No stored field, no project format and no parameter changes.

## #8881 - A 3D Pocket ring arc that the verifier convicts posts as lines; each other arc stays

**Decided:** After the ring levels of the 3-D rough (Offset rings, Waterline) fit their arcs, `verify` itself reads the arcs that run within 0.02 mm of an edge of the level's cutter-centre area (`machining3d::ring_arc_hold`). It reads them with the level's own model, footprint, height and radial leave, and with the tool's true tip. An arc that it convicts of a cut past the finish surface or the footprint posts as the lines of its own vertices. Each other arc stays as fitted. The fit and `verify` do not change.

- The cause on the issue's boss: the fit (`fit_arcs_sided`) bounds each chord's bow at the fit tolerance, 0.01 mm, which is the verifier's whole gouge allowance. Where the ring runs along a corner of the area seen from outside it, the arc bows out of the area toward the part. On the boss that bow was 0.009 mm; the offset's round join chords already stand up to 0.005 mm inside the true offset, so the cut reached 0.0136 mm past the finish surface and `verify` held moves 95 and 111 (Waterline at stepover 1.2: moves 72 and 87).
- The reach of 0.02 mm is twice the fit tolerance. A fitted arc stands at most about 0.015 mm off its chords, and the chords lie in the area. An arc farther than the reach from each edge is thus in the area, where the plan proved each point. A radial leave of 0.02 mm or more holds the bow by itself, so nothing is read there.
- The level's arc note counts a held arc with the arcs that "could not be proved inside the cutter-centre area", the words the HSM arcs already use.
- When the verifier cannot judge the level, each arc that it was asked about is held. When the fitted segments do not map back onto the pass, the whole pass posts as its own vertices. The fit never does this today; the floor must not depend on it.
- A verdict needs the tool. Multi-Axis Rough and Rotary Offset run the same ladder and state no tool tip there, and the verdict on a Multi-Axis Rough program is the swept ball's. With no tool stated, no arc is read and none is held, so both post as before.

**Why:** Main posts the arcs of a round wall with a clean verify, and those arcs are correct. A rule of its own that is stricter than the verifier takes them away; a looser one needs a second proof of the verifier's laws. The verifier's own verdict is neither: what it holds on main is what becomes lines, and nothing more.

**Probe (this change merged with main c2a5bd8f8b, against that main, release builds):**

| Probe | Jobs | Identical | Both post, differ | Main held, this posts clean | Held or refused alike |
|---|---|---|---|---|---|
| MCP, generate to post, leaves 0, 0.01, 0.3 | 384 | 330 | 0 | 6 | 48 |
| MCP, leaves 0, 0.005, 0.015, 0.02 | 256 | 218 | 0 | 6 | 32 |
| 3D Pocket, motion API with `verify`, 9 shapes, 7 leaves | 1512 | 1498 | 0 | - | 14 |
| Round pockets and a round island, motion API with `verify` | 64 | 64 | 0 | - | 0 |
| Multi-Axis Rough, motion API | 168 | 168 | 0 | - | 0 |
| Multi-Axis Rough, MCP with `verify` | 96 | 62 | 0 | - | 34 |
| Rotary Offset, motion API | 180 | 108 | 0 | - | 72 |

No new refusal, no new finding, no deeper feed. The jobs that main held are a 32-sided frustum and a round pocket at leave 0, flat and bull-nose 6 mm, each with "cuts past the finish surface".

**Considered and dropped:**

- A trace of each arc against the area with a slack of 0.001 mm (the first form of this fix): the wall ring of a round pocket runs along the mesh's chords and always bows past them by the ring's own sagitta. At leave 0 it turned those walls to facets (r 20 mm with 140 sides: 90 to 430 moves) where main posts arcs with a clean verify, and it changed the tilts of 24 Multi-Axis Rough jobs.
- A larger slack in that trace: a slack that keeps the round walls has no proof on a corner, where the join chords add to the bow.
- A tighter fit tolerance for all ring arcs: it drops arcs where no bow leaves the area, and still does not bound the bow against the area's own rounding.
- The HSM arcs' proof (`arc_proof::proved`): its hull leaves the area wherever a ring arc touches the wall, so it refuses nearly every wall arc of a ring.
- A change to `verify`: the verifier was right.

**Stamp:** A saved 3D Pocket with Offset rings or Waterline and a radial leave under 0.02 mm reads Stale one time (`stamp_8881`). A program whose arcs all stayed reads Stale too, because the parameters do not show the bow. Each other operation keeps its stamp.

**Not covered:** The generator asks with the full allowance of 0.01 mm. Where the check of the posted program uses a smaller one, because the model is coarser than the importer promises, an arc between the two is still held by `verify`, as on main. The 2D Pocket rings use the same fit tolerance and are not changed.

**Cost to change later:** One module, one call in `ring_arcs` and one scoped salt. No stored field, no project format and no parameter changes.

## #8172 - A 2D Contour on a model source takes a negative wall stock

**What was decided**

1. A 2D Contour on a model source (the whole model, a picked face, picked
   rings or picked open edges) accepts a negative `stock_to_leave`, as a
   drawn chain and the stock outline do since #7434. The by-name refusal
   of #7434 item 3 (at the command door and again at Generate) is removed,
   except along an open Boundary (item 9).
   Minus the tool radius or less stays refused by name
   (`machining2d::wall_stock_refusal`), and so does a value that leaves the
   wall within the tolerance of the tool axis (item 6).
2. On a model source `stock_to_leave` is the **wall** allowance. The
   **floor** allowance of the same laws is `max(stock_to_leave, 0)`:
   - the depth ladder (`contour_depth::ladder_in`) keeps its wall
     clearance `r + leave - LEGAL_SLACK` and probes each floor, and
     places each floor level, at the clamped value;
   - the whole-model slices (`contour_whole_slice::next_region`, the hole
     check of `contour_whole::first_split`) read the material at or above
     `z - max(leave, 0)`;
   - an open edge of a part (`contour_run_side::open_run_ride`) proves its
     ride clear of the part beyond the run's own skin (item 5).
   At 0 or more every value is the one it was: no posted program moves.
3. The gouge check reads the wall and the floor apart. The section law (b)
   already took a negative leave off the radius only. The solid law (b2)
   granted the same depth at the tip as well, so an undersize wall bought
   a dive of that depth into a floor. A radial grant alone is not enough
   either: where the edge's profile is narrower than the full radius (a
   corner radius, a ball), the profile less the undersize shrinks to
   nothing above the tip once the undersize passes `r - corner radius`,
   and a dive under the axis reads as a radial bite smaller than the
   grant. So at an undersize `u` the solid law judges the cutting edge
   capped at `r - u` (the wall's distance from the axis) at the plain
   gouge tolerance, tip and flank (`verify::solid_hits_undersize`,
   `verify::undersize_edge`): where the profile is wider than `r - u` the
   cap is the wall; where it is narrower, the profile itself holds, the
   floor included. `min(rho, r - u) >= rho - u`, so every move the plain
   grant convicts, the cap convicts; at 0 or more the edge is unchanged.
   The shank and holder keep the plain grant, as before.
4. Kept and neighbour parts in the same setup keep #7434 item 5: they are
   judged at 0 or more.
5. On picked rings, faces or edges, an undersize removes only material
   whose nearest wall is the picked wall itself; every other wall, picked
   or not, keeps all of its material. The depth ladder reads one wall
   clearance, `r + leave`, for every wall the tool meets, and the gouge
   laws grant the undersize to every wall, so alone they would let it cut
   any other wall within the tool's reach, unseen. Main refused every
   negative stock on a model source, so the rule is built to be safe by
   construction, with a refusal by name ("undersize wall: ...") wherever
   it cannot be proved. With `u` the undersize, and the picks read as
   picked (before the Boundary area law and the Limit; runs that meet end
   to end are one wall), two laws hold at Generate
   (`contour_sketch_open::undersize_pick`):
   - **Isolation** (`machining2d::undersize_wall_isolation`): no wall
     facet of the part or of a kept or neighbour part (item 4) that
     reaches above the lowest point of the path stands within
     `2u + 0.02` mm of a picked wall, unless it is that wall's own. The
     pick's own wall is read by **identity**, never guessed from the
     geometry (`machining2d::PickIdentity`, built by
     `operation::undersize_identity` from the pick records): the facets
     the user picked - the facets on both sides of each edge of a picked
     chain, the facet across each boundary edge of a picked face, a picked
     patch's facets - and, where the model carries a face record (the
     B-rep face table of a STEP import, the face record of a SolidCraft
     import, `pick::source_partition`), the facets reached from them along
     shared manifold edges (both ends within 1 um, and no third facet of
     the part on the edge) within the same source face of the same solid
     (a STEP table's face body, also where the mesh carries no solid
     ranges; else `mesh_solids`). An edge that a third facet carries -
     two shells that meet along it, as a hand-edited record that names
     two solids' walls one face would claim - stops the reach, so what
     lies past it is another wall. Each own facet also lies within 0.01
     mm of the picked outline. A model with no face record (STL, OBJ, a
     record made stale) is a soup: nothing beyond the picked facets
     themselves is the pick's own, so the other facets of a picked wall,
     and every other wall near it, refuse by name ("the model carries no
     face record"). A patch names its facets only where all carry a record
     of one solid. A kept or neighbour part's wall is never the pick's.
     A pick also may not face itself across its own material - a fin, a
     neck or a sharp tip of the picked wall, which the undersize on both
     sides would thin through or remove: two own facets that face apart
     (normals more than 1e-6 past square, each behind the other) and stand
     less than `2u + 0.03` mm apart refuse naming "the picked wall's own
     far side"; two that meet at a corner of interior angle θ refuse only
     when the undersize's offsets meet more than `2u + 0.03` from it
     (`u / sin(θ/2)`, a corner sharper than about 57 degrees at -0.3), so
     a square corner stored as f32 and an 85 degree corner are cut (a slot
     picked from inside faces itself across air and is cut). And no two
     separate picks stand within `2u + 0.03` mm of each other. Flat facets
     (floors and tops) are the floor law's (item 2), not walls. The one
     exception is the upright wall that meets the end of a picked open run
     at a square or blunter outside corner: the undersize trims its end,
     which the cut of the run itself needs. That wall is a corner facet of
     the pick's own solid that shares an edge with the pick's own wall, and
     each facet on its line, faced its way, reached from it along shared
     manifold edges within its source face; only on a model with a face
     record. A
     kept or neighbour part's wall, another solid's, another face's, or a
     wall on the same line across a gap is another wall and refuses.
     A refusal names "a wall that was not picked" or "another picked
     wall", the point, and the deepest stock that would pass.
   - **Reach** (`machining2d::undersize_pick_refusal`): the whole path -
     rings, runs, leads, links, ramps, rapids, tabs and every finish band -
     holds the tool's column (radius r from the tip up) clear of all part
     material, and of every kept or neighbour part, beyond the picked
     wall's skin (the material within `u` + 0.01 mm of the picks) at every
     height it goes ("... beyond the picked wall"); an open edge's ride
     proves the same at each of its levels
     (`contour_undersize_reach::open_run_beyond_pick`). "Clear" is a
     distance, never an area: every point of that material must stand at
     least `r - 0.002` mm from the tool's axis (the 0.002 mm graze),
     measured exactly from each edge of the material to each segment of
     the path. An arc is read as chords that stand up to their sagitta
     inside the true arc (0.002 mm, or a capped arc's widest chord), so
     its chords are read that much wider: the 0.002 mm holds on the true
     arc too. The disc sweep only gathers the candidates: it is swept
     wider than `r - 0.002` by its own flattening (5 um) and the 1 um
     lattice, so it holds every point the test must read. (Round 6 judged
     the cut by its area, at most 1e-4 mm^2 at a height; the tip of a
     sharp wall entered 0.012 to 0.055 mm deep has less, and posted.)
   Together: a point the tool removes is within `u + 0.01` of a pick, or
   stands within the graze of the tool's edge (at most 0.003 mm deep: the
   0.002 mm graze plus the 1 um lattice the sections are read on), which
   is under the 0.01 mm gouge tolerance (Reach). Every wall that is not
   that pick's own stands at least `2u + 0.02` from the pick (Isolation).
   So a removed point within `u + 0.01` of a pick is at least `u + 0.01`
   - the gouge tolerance beyond the undersize - from every other wall,
   and a grazed point next to the skin (within `u + 0.013` of the pick)
   at least `u + 0.007`. No other wall is entered deeper than the 0.003
   mm graze, none is thinned through, and the proof does not depend on
   what the feature behind the wall is (a hole, slot, pocket, boss,
   ledge, a sharp rib or wedge, another model or a ring a Boundary adds).
   A deeper ring than at 0 that cuts nothing but the picked wall (the
   undersize opens room the pick lacks at 0) is cut.
   The scope is deliberately conservative: the PR's goal is a correct
   undersize on the plain pick (a face, ring or edge whose wall stands
   clear of every other wall) of a model that carries a face record, not
   every pick. A picked wall of a soup refuses (its facets beyond the
   picked ones are not known to be the pick's). These also refuse by
   name: a wall, of any kind and picked or not, within `2u + 0.02` mm of
   the pick above the path's floor (the thin wall
   to a hole, slot or pocket; a face whose hole ring stands that near its
   outer ring; a boss, ledge or neighbour part that near); a fillet,
   chamfer, draft or other sloped facet beside the picked wall; an acute
   (under 90 degrees) or inside corner at the end of a picked open run,
   and a run that ends part way along a straight wall. Each refuses with
   the stock that would pass, and each was refused on main.
   The whole-model source keeps every wall of its section as the
   source's: two of its own walls closer than `2u` lose the material
   between them, the undersize asked of both, as a drawn ring does on
   main. It does not own another model: at a negative stock its whole
   path holds the tool its full radius off every kept or neighbour part
   (`machining2d::undersize_whole_refusal`, called from
   `contour_sketch_open::undersize_whole`), so a Boundary that includes
   another model's face is refused by name ("... would cut another
   part"), as is a neighbour within the tool's reach (both only flagged
   by the gouge check before). A Limit on a whole-model Contour stays
   refused by name. An open Boundary is item 9.
6. A negative stock that leaves the wall within the tolerance of the tool
   axis - the larger of the operation's tolerance and the 0.01 mm gouge
   tolerance (`machining2d::UNDERSIZE_GOUGE_TOL`, the app's `GOUGE_TOL`) -
   is refused by name at the command door and at Generate, on every
   source (`machining2d::wall_stock_refusal`). There the capped edge of
   item 3 has no radius left beyond the tip tolerance, so the gouge check
   could not see a dive into a floor under the axis.
7. The experimental V2 contour planner (debug only, never posted) refuses
   a negative stock: its walls are not read against the part.
8. A scoped stamp salt (`stamp_8172`, the #3704 law) marks every operation
   whose wall allowance is negative as `Stale` once. A drawn-chain Contour
   at a negative stock could be saved with main. Its verify verdict can
   change (the capped edge convicts a floor dive that main let pass), and
   so can its status (a value within the tolerance of the radius is now
   refused). At a stock of 0 or more no law reads anything new, so those
   stamps do not move. Item 9 adds no salt: it reads only a negative
   stock, already in scope, and main refused the same operation.
9. A Contour that rides an open Boundary over a part keeps main's refusal
   of a negative stock, by name ("is not cut along an open Boundary over a
   part"), at the command door (an edit of the parameters or the Boundary,
   a paste, a new source by edit, links or geometry) and at Generate
   (`contour_sketch_open::open_undersize_refusal`, `file_backstop`). Its
   ride, the extension and the ends read no picked wall, so item 5's skin
   has nothing to hold: an undersize along A's rim would cut B on the same
   line, unpicked and unseen by the gouge check. To cut that edge
   undersize, pick it as the selection (item 5) instead. A retype cannot
   make one: it carries no `stock_to_leave` into the new Contour.

**Why**

The issue's shops cut an undersize wall on a solid model as often as on a
drawn profile; with the refusal they had to draw the chain again by hand.
The laws that refused it read one allowance for the wall and the floor,
and only the wall moves. Clamping the floor reads at 0 keeps every floor
where it is at 0 mm, and holding the solid law's tip to the tolerance
keeps a reported undersize from hiding a real floor gouge.

**Considered and dropped**

- Refuse a negative wall stock at or below `-(r - corner radius)` for a
  corner-radius tool: the capped edge is exact for every profile that
  never narrows upward, so the deep values a flat end mill takes are as
  safe for a bull nose, down to the tolerance bound of item 6.
- Judge the unpicked walls at 0 in the ladder and both gouge laws: they
  would have to tell the picked wall's facets from the rest. The skin
  test of item 5 reads the picked outline instead, and refuses.
- Only say it (a path note when the picked rings go deeper than at 0):
  a note does not stop a post, and a pick that is empty at 0 and an open
  edge said nothing at all.
- Keep a core column under the axis in the capped edge instead of item 6:
  it would judge a wall within the tolerance of the axis as a gouge; the
  refusal names the bound.
- A separate wall-allowance field in `ContourParams`: every model-source
  law already takes `stock_to_leave` as the wall; only the floor reads
  needed the clamp, at four places.
- Keep the solid law's isotropic grant and add a floor check of its own:
  the capped edge at the plain tolerance is that check, in the one sweep
  `hits_lo` already makes (its tip allowance of #4855).
- Read an open Boundary's ride with item 5's skin, the picked boundary
  chain as the run: it would hold the ride itself, but the extension and
  the lead past the chain's end name no wall at all. Keeping main's
  refusal there loses nothing against main.
- Keep main's refusal for a negative stock on a picked source whose
  Boundary adds to the pick (an Include, a positive offset): the skin
  read off the raw picks (item 5) refuses each such operation that would
  cut an added wall, by name at Generate, and keeps the ones that cut
  only the picked wall.
- Clip the picked wall's skin against a band of every other wall, or
  refuse only where the tool path itself reaches into such a band: each
  round of review found one more way (an added ring, a thin wall to a
  hole) for the skin to hold another wall. The isolation law of item 5
  reads the walls themselves once, independent of the path, so the
  proof is one inequality; it refuses some picks the clipped skin would
  have cut (a wall within `2u + 0.02` that the tool never reaches at
  that height), and that is accepted.
- Decide "the same wall" from the geometry (rounds 7 to 9: a wall within
  the skin of the pick, joined facet to facet along an edge longer than
  1 um, of one body by the solid ranges, with a soup's seams read as
  stacked bodies): each round left a hole - a point contact, a selection
  of two models whose per-model ranges read as solids, a sloped seam -
  where a second body flush with the pick was cut by the full undersize.
  The identity of the pick and of the face record cannot be fooled by the
  shape. It refuses every picked wall of a soup, which main refused too.
- Judge the Reach law's cut by its area (round 6, at most 1e-4 mm^2 a
  height) or by an erosion of about 1 um: a tip entered `e` deep at a
  half angle `a` has an area of `e^2 tan a` and survives an erosion `t`
  only past `e = t (1 + sin a) / sin a`, so a 4 degree wedge entered 0.025 mm
  passes both. The distance of each material edge to the path is exact
  at every angle.
- Read the sections level by level for the walls near the pick: the
  overhead section at a low level hides a blind feature above it. The
  facets hold every wall at every height.
- Refuse a negative value with a finish sequence on a model source: its
  bands stand at `leave + allowance` and the floor is read at the clamped
  operation value, the same law.

**Cost to change later**

Small. The clamps are local to the floor reads named above; a later
change that gives the floor its own allowance passes it in their place.

**Provenance**

Published CAM practice (a negative wall allowance, bounded so that the
tool radius plus the allowance stays above zero, with the floor kept).
No vendor text.

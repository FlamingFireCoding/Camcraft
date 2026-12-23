## #8172 - A 2D Contour on a model source takes a negative wall stock

**What was decided**

1. A 2D Contour on a model source (the whole model, a picked face, picked
   rings or picked open edges) accepts a negative `stock_to_leave`, as a
   drawn chain and the stock outline do since #7434. The by-name refusal
   of #7434 item 3 (at the command door and again at Generate) is removed.
   Minus the tool radius or less stays refused by name
   (`machining2d::wall_stock_refusal`).
2. On a model source `stock_to_leave` is the **wall** allowance. The
   **floor** allowance of the same laws is `max(stock_to_leave, 0)`:
   - the depth ladder (`contour_depth::ladder_in`) keeps its wall
     clearance `r + leave - LEGAL_SLACK` and probes each floor, and
     places each floor level, at the clamped value;
   - the whole-model slices (`contour_whole_slice::next_region`, the hole
     check of `contour_whole::first_split`) read the material at or above
     `z - max(leave, 0)`;
   - an open edge of a part (`contour_run_side::open_run_ride`) proves its
     ride clear of the part with the tool radius less the undersize, so the
     asked-for cut into that edge's wall is not refused, and the part
     coming back within that reach still is.
   At 0 or more every value is the one it was: no posted program moves.
3. The gouge check reads the wall and the floor apart. The section law (b)
   already took a negative leave off the radius only. The solid law (b2)
   granted the same depth at the tip as well, so an undersize wall bought
   a dive of that depth into a floor. It now grants the depth radially
   only and holds the cutting edge's tip to the plain gouge tolerance
   (`verify::solid_hits_undersize`, through `hits_lo`'s tip allowance of
   #4855). At 0 or more the two allowances are equal, as before.
4. Kept and neighbour parts in the same setup keep #7434 item 5: they are
   judged at 0 or more.

**Why**

The issue's shops cut an undersize wall on a solid model as often as on a
drawn profile; with the refusal they had to draw the chain again by hand.
The laws that refused it read one allowance for the wall and the floor,
and only the wall moves. Clamping the floor reads at 0 keeps every floor
where it is at 0 mm, and holding the solid law's tip to the tolerance
keeps a reported undersize from hiding a real floor gouge.

**Considered and dropped**

- A separate wall-allowance field in `ContourParams`: every model-source
  law already takes `stock_to_leave` as the wall; only the floor reads
  needed the clamp, at four places.
- Keep the solid law's isotropic grant and add a floor check of its own:
  the tip allowance of `hits_lo` is that check, already proven by the
  envelope rapid law (#4855).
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

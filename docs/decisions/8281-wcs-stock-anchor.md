## #8281 - a WCS origin on a stock point follows the stock

**What was decided.** The issue's first proposal. A WCS origin placed on
one of the 27 points of the stock box (an Origin page cell while the page
anchors on the stock box, or MCP `set_wcs` with a `stock_point` and no
offset) stores that point with the WCS: `schema::WcsStockAnchor` (the
stock entity and the min/centre/max index on X, Y and Z). Each command
that writes a stock box moves each origin anchored on that stock to the
same point of the new box, in the same undo step: `SetStock`, `MoveModel`
(a stock that follows the part), `AlignPartToSetup` (a re-fitted stock)
and `UpdateModel` (a re-import that rewrites a from-model stock). The
status line names each origin a command carried: one before/after check
in the drain (`wcs_origin_watch::OriginWatch`, around every queued
command and every landed import) compares each anchored origin and its
stock box, and appends "; G57 moved with the stock from X.. to X.." (the
posted word, not the entity name) for an origin that moved with a
changed stock, and "; G54 stayed: moved off its point" for one a stock
change left off its point. So Fit stock, Set stock, face to size, a part
move, turn or alignment (`AlignModelToZPlane`, the setup alignment verbs,
`SetSetupRelative`), a re-import, a linked-model reload, a repair, an
undo or redo of any of them, and any later stock writer all say it the
same way, with no per-command call to forget. The MCP answers of
`set_stock`, `fit_stock`, `move_model` and `face_to_size` list the same
origins in `origins_moved`. A
typed, picked, circle-centre or offset origin, and a cell on the model
bounds, has no anchor and stays where it is. A later placement that keeps
the origin on its anchored point (the Origin page's turns, the angle
fields' Apply, MCP `set_wcs` with that corner as `origin`) keeps the
anchor; any other placement ends it. The undo of a setup delete or a WCS
delete brings the anchor back with the origin. The Origin page brackets
a compass cell only while the origin is on it (the live cell: for a stock cell the stored
anchor with the origin on its point, for a model-bounds cell the #7665
position match); before any cell placed the origin no cell is bracketed. The project file writes
the anchor as an optional `stock_anchor` key on the WCS row; a file
without the key opens with a fixed origin.

`face_to_size` with a new stock is the one exception: its Z values are
program Z, measured from the origin as it stands, and it places the new
box from them. An anchored origin that the new box would move along Z
stays where it is and drops its anchor in the same undo step, so the post
writes the final Z the user typed; the answer names it in
`origins_fixed`, and the Stock page's status line says "G54 kept where it
is (program Z holds); click a cell to place it on the new stock"; the
page then brackets no cell, since the origin is off the new box's point.
A move in X and Y only (the box changes size, the top
stays) goes ahead, and is named like any other carried origin (status
line and `origins_moved`).

**Why.** The operator touches off on the corner that was chosen, not on a
coordinate. A stored fixed point posts the part in the wrong place after a
stock change, with no word (the issue's 28 mm). Following the point keeps
the program true without a new question for the user.

**Considered and dropped.**
- The second proposal, a fixed origin plus an Issues row before the post
  ("Move it" / "Keep it"). It asks the user each time and keeps a known
  wrong post possible. It stays open as a choice for the maintainer.
- Inferring the anchor at stock-change time from "the origin is on a
  corner of the old box", without storing it. A typed origin that sits on
  a corner by chance would then move. The stored anchor is explicit; the
  move still checks that the origin is on the anchored point of the old
  box, so an origin that something else moved stays.
- A project version step. The key is additive: an older CamCraft that
  ignores it keeps the stored origin, which is the behaviour before this
  change.

**Considered and dropped (review round).**
- Letting `face_to_size` move the origin and computing the heights after
  the move. The typed numbers would then mean another place than the
  origin the user typed them against (typed final Z -1, posted Z-2).
- Clearing the anchor, with a status line, on a part move, an alignment
  or a re-import. Carrying it keeps the operator's corner true, as for
  `SetStock`, and the commands already list the stock they carry.
- A status call in each command's handler (round 2). Fit stock and an
  XY-only face to size were missed that way and moved G54 with no word;
  one check in the drain covers every path, also ones added later.

**Not covered here.** A model-bounds anchor (following a moved model) is
not stored. A corner anchor on a cylinder goes to the corner of its
bounding box, which lies in the air; the status line says "the corner of
the cylinder's bounds" (edge-finding on the bounds gives that point).

**Cost to change later.** Small: the anchor is one optional component and
one optional file key; removing it returns every origin to a fixed point.

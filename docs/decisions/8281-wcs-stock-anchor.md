## #8281 - a WCS origin on a stock point follows the stock

**What was decided.** The issue's first proposal. A WCS origin placed on
one of the 27 points of the stock box (an Origin page cell while the page
anchors on the stock box, or MCP `set_wcs` with a `stock_point` and no
offset) stores that point with the WCS: `schema::WcsStockAnchor` (the
stock entity and the min/centre/max index on X, Y and Z). `SetStock`
moves each origin anchored on its stock to the same point of the new box,
in the same undo step, and the Stock page's status line names the old and
the new place. A typed, picked, circle-centre or offset origin, and a cell
on the model bounds, has no anchor and stays where it is. Any later
placement of the WCS replaces the anchor (a typed origin clears it). The
project file writes the anchor as an optional `stock_anchor` key on the
WCS row; a file without the key opens with a fixed origin.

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

**Not covered here.** Commands that write the stock placement without
`SetStock` (`MoveModel` carrying the stock, `AlignPartToSetup`) do not move
an anchored origin; the origin then is no longer on the old point, so a
later `SetStock` leaves it too. The compass bracket of a typed origin is
unchanged (it still names the last clicked cell, the default-centre law
pinned in the shell tests). A model-bounds anchor (following a moved
model) is not stored.

**Cost to change later.** Small: the anchor is one optional component and
one optional file key; removing it returns every origin to a fixed point.

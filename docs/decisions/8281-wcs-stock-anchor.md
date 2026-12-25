## #8281 - a WCS origin on a stock point follows the stock

**What was decided.** The issue's first proposal. A WCS origin placed on
one of the 27 points of the stock box (an Origin page cell while the page
anchors on the stock box, MCP `set_wcs` with a `stock_point` and no
offset, the Setups page's "From stock box" and MCP `place_setup_origin`
with `source: "stock_box"` (corner: low on each axis; centre: the middle),
and the sheet job's zero (its corner word and Z zero name one of the 27
points)) stores that point with the WCS: `schema::WcsStockAnchor` (the
stock entity and the min/centre/max index on X, Y and Z). Each command
that writes a stock box moves each origin anchored on that stock to the
same point of the new box, in the same undo step: `SetStock`, `MoveModel`
(a stock that follows the part), `AlignPartToSetup` (a re-fitted stock)
and `UpdateModel` (a re-import that rewrites a from-model stock). The
status line names each origin a command carried: one before/after check
(`wcs_origin_watch::OriginWatch`) compares each anchored origin and its
stock box, and appends "; G57 moved with the stock from X.. to X.." (the
posted word, not the entity name) for an origin that moved with a
changed stock, and "; G54 stayed: moved off its point" for one a stock
change left off its point. So Fit stock, Set stock, face to size, a part
move, turn or alignment (`AlignModelToZPlane`, the setup alignment verbs,
`SetSetupRelative`), a re-import, a linked-model reload, a repair, an
undo or redo of any of them, and any later stock writer all say it the
same way, with no per-command call to forget. The check sits in four
places, which together cover every path in the window that writes a
stock or a part's placement:
around each frame's batch of queued commands (so the Stock page's Fit,
which queues the drafted pose and then the fit, is named once, from
where the origin stood before the click), around each landed import
(a re-import, a linked-model reload), around each agent call through
the window's MCP host (the AI chat, an external MCP client,
`camcraft-cli --ui`), and around the AI chat's Undo Turn. Because the
status line is written over at the next click or agent call, the window
also keeps the last move as its own toast with the from and to, which
stays until it is closed or a later move replaces it. Each document
(tab) keeps its own notice and shows it again when switched back to; the
serial a closed notice is remembered by is unique across the app, so one
tab's close never hides another tab's notice. For every caller of an MCP tool (the MCP server, the
window's live bridge and a script's `cam.call`) the check sits in the one
tool dispatch (`mcp::tools::call`), so every tool's answer, `undo` and
`redo` included, lists the origins it carried in `origins_moved` (absent
when none; an open of another document names none). A headless camscript
(`camcraft-cli script`, `process`, `sim-job`, the exports) has no status
line: the script host takes the check around every `cam` verb, so the
run's log, which the CLI prints on stdout, names each carried origin with
its from and to (`cam.call("set_stock"): G54 moved with the stock from
.. to ..`), and a `cam.import` re-import's answer carries
`origins_moved` too. A script driving a window (`--ui script`) logs the
origins the window's answers name. The descriptions of `set_part_axes`, `lay_part_on_points` and
`lay_part_on_face` say that an anchored WCS moves with the re-fitted
stock. A
typed, picked, circle-centre or offset origin, and a cell on the model
bounds, has no anchor and stays where it is. A later placement that keeps
the origin on its anchored point (the Origin page's turns, the angle
fields' Apply, MCP `set_wcs` with that corner as `origin`) keeps the
anchor; any other placement ends it. An origin already on the stock
corner or centre with no anchor (typed there) still takes "From stock
box", which stores the anchor; the same placement again is refused as
"already holds that origin". A setup copied with `datum_from` keeps the
anchor on its own copied stock (`<name>/Stock`), so the copy follows its
stock and the source follows its own; a fixed source origin is copied
fixed. The undo of a setup delete or a WCS
delete brings the anchor back with the origin. The Origin page brackets
a compass cell only while the origin is on it (the live cell: for a stock cell the stored
anchor with the origin on its point, for a model-bounds cell the #7665
position match); before any cell placed the origin no cell is bracketed. The project file writes
the anchor as an optional `stock_anchor` key on the WCS row; a file
without the key opens with a fixed origin.

An anchor counts only while the setup of its WCS reads the stock it
names (`wcs_stock_anchor::counts`). A setup that takes what an earlier
setup leaves (`from_previous`, picked, or by the #317 rule after a turn or
a link) does not read its own block, so a change of that block leaves its
origin where it is, with no line about it, and the Origin page measures
its cells on the material. The stored anchor stays: once the setup reads
its own stock again, and the origin is still on that block's point, it
follows again. The question is asked when the stock changes, on the setup
as the command leaves it (`setup_rehold::Rehold`), because the source
changes in many ways: the pick, an undo, a file, the setup order, a turn
of either setup, a link.

The step that makes a setup stop reading its own block looks once more at
the origin (`WcsFollow::onto_carried`, held by `SetSetupStockSource`,
`AlignPartToSetup`, `SetSetupRelative` and `DeleteSetup`). When the origin
had followed the own block away from the block that the carried stock is
cut from, it goes to the same point of that block, in the same undo step,
and is named like any other carried origin. Without this, a B block grown
to 30 mm and then given up for the carried 20 mm stock left the origin at
Z30, and the post cut 10 mm too deep. When the two blocks agree (a datum
copy) the origin stays, a turn included. A WCS that two setups place counts only when both
read that block. A datum copy of a setup whose anchor does not count is a
fixed origin. A setup with its own stock in the same hold still follows
it: a stock stated for a setup is the user's word (#320), and it is the
box the page and MCP measure its corners on.

`face_to_size` with a new stock is another exception: its Z values are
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
- A watch around each queued command (round 3). The Stock page's Fit
  queues two commands in one frame, and the second one's status replaced
  the first one's note, so a draft equal to the fit box moved G54 with no
  word; one watch over the batch names the net move. Making Fit one
  command was the other way; the batch watch is the smaller change and
  covers any later two-command click too.
- An `origins_moved` key added tool by tool (round 3). Ten tools and
  undo/redo were missed; the key now comes from the dispatch.
- The key added in the MCP server's `tools/call` only (round 4). A
  script's `cam.call` reaches the tools without the server, so a headless
  script moved G54 with no word; the key now comes from the tool
  dispatch every caller shares, and the script host logs the move.
- The note on the status line alone (round 4). An agent's next call
  (even a read) writes the status over within a frame; the origin toast
  keeps the words until the person closes it.
- A notice serial counted per document (round 5). The toast keeps a
  closed notice's serial under one id for the app, so a new document's
  first move (serial 1 again) stayed hidden after another document's
  first notice was closed; the serial is now unique across the app.

- Checking only the writers of a stock (round 7). The Setups page's
  "From stock box", MCP `place_setup_origin` from the stock box, a
  `datum_from` copy and the sheet job put an origin on a stock point with
  no anchor, so it stayed behind with no word. Every writer of an origin
  was checked the same way; each that puts or copies an origin on a stock
  point stores the anchor.

- Asking which stock the setup reads only when the origin is placed
  (review of `a5ca811feb`). An anchor stored on the own block, then
  `from_previous`, then a change of that block moved the origin by 10 mm
  with the material standing still, and the post cut 10 mm too deep.
- Dropping the anchor in `SetSetupStockSource`. The other ways to a
  carried stock would keep it, and a return to the own stock would not
  follow.

- Putting the origin back to where the user first placed it when the own
  block is given up. After a part move that carried part, stock and origin
  that place is wrong, and the origin had been right.

**Not covered here.** A model-bounds anchor (following a moved model) is
not stored. A corner anchor on a cylinder goes to the corner of its
bounding box, which lies in the air; the status line says "the corner of
the cylinder's bounds" (edge-finding on the bounds gives that point).
A setup that takes over an earlier setup's stock reads its corners from
the material that is left (#8438); an origin placed on such a corner is
placed there and stays fixed, because that material is no stock box an
anchor could follow. So a part move or a turn of the part leaves the
origin of such a setup in place, as before this change; the Issues row of
#8438 names a zero that is off the material.

**Cost to change later.** Small: the anchor is one optional component and
one optional file key; removing it returns every origin to a fixed point.

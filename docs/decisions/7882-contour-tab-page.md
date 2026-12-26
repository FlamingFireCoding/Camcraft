## #7882 - slice 2a: tab positions on the Contour page and in the viewport

**Chosen.**

- The Contour page's Passes group gets a **Tab positions** group: Pick tabs,
  one X and Y row and a remove button for each position, a typed add and a
  clear. A viewport click adds one position to the page draft. Apply or
  Generate commits it, as with the start and exit points of the same page.
- The page keeps the tab count equal to the number of positions, so the
  kernel's door (`contour_tab_at::door`) is never met by a page edit of the
  list. The Tab count row is a read-out while positions are stated.
- The first position replaces the evenly spaced tabs, and the status line
  says how many.
- When the list is empty again (the last Remove, or **Clear tab positions**),
  the tab count without a position comes back: 4 gives 4, 0 gives 0. The
  status line says the number, and for 0 that no tab holds the part. So a contour with the finish sequence and a count of 0, which generated
  before, generates again.
- Which count: first the one that this draft showed when its first position was
  added, applied or only typed (`OpUi::tabs_before`; 0 applied and 4 typed
  gives 4). It lives in the draft and goes with it: at Apply, at Close, and
  each time the page reads the operation again. Else the last count that the
  document held without a position (`OpGroups::even_tabs`), noted each time the
  page draws such a contour. Thus "back to" names a count that this draft or
  the document had, never one of a dropped draft.
- Both are view state of the session, not in the project file, so no saved
  project changes. The document's count is kept by entity, not by name: a pasted
  operation can take the name of a deleted one. Each open document has its own
  counts. Positions that are applied over a typed 4 and an applied 0 thus give
  0 after the Apply, said in the status line. After an applied 0, Undo to the
  positions and Remove gives 0, the last count that the document had, not the 4
  of before. For positions that
  came from a file or MCP before the page was open, the count is not known:
  Clear then keeps the number of positions, the last Remove leaves 1 (the part
  stays held), and the status line says which.
- The click's own point is stored, not the nearest point of a wall. The
  kernel already projects it onto the nearest closed ring within its reach
  and refuses a point that is too far, so there is one law, not two.
- The pick refuses only what the kernel's door refuses whatever the geometry:
  a start or an exit point, a tilted contour, more than 64 positions, a
  coordinate out of range; and the finish sequence, which `generate.rs`
  refuses with any tab. It then changes nothing. **Add tab position** has the
  same refusals and the same status line.
- The start and the exit pick refuse a click while positions are stated, and
  the Lead in / Lead out group names a typed one. The kernel takes no start
  point beside stated positions, and no exit point on any tab count over 0
  (`contour_start::pick_exit`), so an exit point also refuses the click of
  **Pick tabs**, and a list that is emptied beside one says that the count
  must be 0.
- The Tab positions group names a DXF sketch source and 'Do not touch' items
  beside stated positions; it does not stop the edit. An open run is known
  only when the contour is planned, so only Generate names it.

**Why a draft, not one command for each click.** The sheet profiles' Pick
tabs (#5319) stores each click as a command and refuses while the page has
edits. On the Contour page the start and exit picks already ride the draft;
a second rule on the same page would surprise. One Apply is one undo step.

**Dropped.** A count of 1 after each emptied list (the first form of this
slice): it turned 4 tabs into 1, and 0 into 1, without a word. The draft's
count, kept for the session by operation name (the second form): it could bring back a count that
the document never had. A click on a position to remove it: the rows have a
button, and two tabs can stand close together. Numbers beside the viewport marks.

**Not in this slice.** DXF sketch sources, open runs, 'Do not touch' and a
start or exit point beside stated tabs: each needs the kernel.

**Moved readings.** None: no planner, stamp, file or post code changes.

**Cost to change later.** Low: `crates/ui/src/contour_tab_pick.rs` and
`crates/ui/src/egui_app/op_page/contour_tabs.rs`.

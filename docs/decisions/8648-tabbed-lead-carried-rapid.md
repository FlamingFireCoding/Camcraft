## #8648 - Raise the rapids beside a tabbed level over the stock

**What was decided:** A tabbed level of a 2D Contour drops its lead-in and its lead-out (#8369), and a window between two tabs has none. The tool then leaves the wall where no level opened a way. Each rapid across that comes from a tabbed level or goes to one runs at the plunge height over the top of the stock, or at a stated feed start where that is higher, never over the clearance plane. The top of the stock is the highest that can stand in the box round the path: the stated top of the material, or the stock of the setup that the operations before did not prove lower there. The levels can read less, along the cuts only. A rapid that is higher already stays.

- **The path is made first, without the lift.** The emitters do not know the rule. The planes, the tab rides, the links over "Do not touch" items and the refusals are those of the path without it. Then `TabLift::raise` replaces a low rapid across by up, across and down. So a rapid is never lower than without the lift, no refusal ends, and each feed stays and starts where it did.
- **It is the last change of the path.** A 2D Contour with tabs asks the kernel for the path without the lift (`Approach::tab_lift_held`). The application reads the carried stock, plans the links over the fixtures and lays the links over the items on that path, and raises the rapids then, before the verification (`tab_lift_last`). A link that strikes a clamp at its own plane goes over the clamp with the full gap and its note, also where the raised plane clears the clamp by less. No later step moves a raised rapid, and the verification judges the path that is posted.
- **A rapid rises only where the tool is clear with at least the margins of each later check.** It is judged at its own place, also with copy 1 off, and at each place where the program cuts the path (the copies of a pattern folder). It is judged with the fixtures and the steel of the machine, grown by the smoothing deviation of the operation, on a mill, on a mill-turn and in a tilted plane. It is judged with the "Do not touch" items and the gap of the links over them, for the tool and for the spindle housing. Where the tool would hit something, where a fixture cannot be read, where an axis of the machine turns the work of a posed path, or where the rapid hits something at its own plane, the rapid stays and the path has a note.
- The smoothing deviation counts also with the post option off. That option is no part of the stamp, thus it can go on after the path is made.
- The spindle housing is in the stamp of a contour with tabs and protected items, because no check of the post reads the housing against items. An axis that turns the work is in the stamp of a posed contour with tabs. Each other path keeps its stamp when a machine is loaded (#1241).
- **The rapid down** goes to the height that the rapid had. Where the stock can stand over that height, the rapid stops on the stock and the tool feeds down the rest, at the slower one of the plunge feed and the feed of the entry.
- **Closed loops only.** An open run has no tab. The lift reads the cuts of the closed loops, which come first in the path, and a rapid between two open runs stays. A turned work offset makes chords of some arcs; the count of these cuts is made again after the turn.
- **A second note** says at what height the raised rapids cross, where the note of a link over a fixture has the height of that link.
- The low hop over a tab, along cuts that opened its way (#3685), stays.
- The saved path of each 2D Contour with tabs reads Stale once (`stamp_8648`). The top of the carried stock is not a parameter: it comes from the setup and the operations before this one. Thus the stamp cannot say which of these paths moved. A contour without tabs and each other kind keep their stamp.

**Why:** Before #8369 the lead-out cut a way out of the wall. Without it, a rapid at the retract plane went up to 5.806 mm deep through carried stock (the input of the issue).

**Not in this change** (the same without it): a rapid between two whole levels, the rapid down of an entry into stock that no one stated, and a clearance plane under the top of the stock. The verification names each rapid in the stock.

**Considered and dropped:**
- Take the lift out of a finished path before the links over the fixtures: some links of the emitters have the same shape, thus the path does not say which rapids were raised.
- Lift in the emitters, with a flag for each dropped lead. Each way to the next cut needed its own case, and the higher plane hid a fixture or an item from the checks that read the path: a route, a note and a refusal were lost.
- Raise each traverse at the retract plane when stock is carried: #8810 does it where it is necessary. It would move paths that have no tabs.
- Bump `GENERATOR_OUTPUT_VERSION`: each saved operation of each kind would read Stale.

**Cost to change:** Low. The rule stands in `tab_lift.rs`.

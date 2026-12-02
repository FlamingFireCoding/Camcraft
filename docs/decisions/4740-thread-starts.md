## #4740 - Thread: the number of starts (thread mill and turned thread)

**What was decided**

- The start count is one field, `starts: u8`, default 1, on the two pass
  plans that exist: `machining2d::ThreadPasses` (thread mill) and
  `turning::ThreadInfeed` (turned thread). The lead is `starts x pitch`.
  The `OpParams::Thread` and `OpParams::Threading` variants get no new
  field.
- Thread mill: each start is the whole pass ladder, turned by
  `360 / starts` degrees about the axis. The helix travels one lead per
  turn. The thread depth and the rows of a multi-form mill stay at the
  pitch. Start 0 is the unchanged single-start ride.
- Thread mill on a boss: the tool goes from one start to the next along
  the radius and then on an arc about the axis, at the height that it
  holds. A straight line between the two stations would cross the boss.
- Turned thread: start `j` enters `j` pitches further along the axis,
  inside the window, and falls one lead per turn. The starts together
  visit each lattice centre one time. Each start has its own
  `ThreadCycle` record with `lead = starts x pitch`.
- Refusals by name: 0 starts; more than `MAX_THREAD_STARTS` (8); a turned
  window with fewer than `2 x starts` grooves; chip-break dips with more
  than one start. A thread mill lead whose run-out is above the retract
  plane is refused by the existing run-out law.
- File keys are additive: `thread_starts` (flattened Thread params) and
  `infeed_plan.starts`. The keys are written only when the value is not
  1. The digest gets bytes only when the value is not 1. No older file
  goes Stale.
- This PR does not do the blunt start (Higbee). It uses `Refs #4740`.

**Why**

- The two plan structs are `Copy`, have a default, and are built with
  `..default()` at almost all sites. A field on the `OpParams` variants
  would change each construction site of the two kinds.
- A turn of `360 / starts` degrees moves a helix of lead `starts x
  pitch` by exactly one pitch along the axis. Thus the turned rides are
  the other starts. The rows of a multi-form mill are one pitch apart,
  so each row is in a groove on each turned ride.
- A shift of the start point by one pitch for each start is the method
  that public lathe programming references give. The shift is into the
  window, not past its top: each V stays on a lattice centre of the
  modelled thread, so the wave verdict judges each start with no change.
- One record for each start lets a post write one G76 for each start, or
  the G32/G33 passes, with the lead in the record. No post script
  changes: the lathe posts read the lead from the record or from the
  half-turns.
- The limit of 8 starts is our own. It keeps the lead angle in the range
  where the form of a thread mill tooth and the flank clearance of an
  insert are not a question. The posts keep their own lead laws
  (decimals, pull-out in tenths of the lead).

**What was considered and dropped**

- A shift of the turned start point past the top of the window (into
  free air). It breaks the window promise, and on a thread that is not
  at the bar end the plunge would be in stock. With the shift into the
  window, the user extends Top past the end face by `starts - 1` pitches
  to get each start of a G76 "in air" (#2878 law, unchanged).
- One ride for a multi-form mill (its rows already cut all starts in one
  turn). It leaves `starts - 1` pitches at the two ends where not all
  starts are cut. The turned rides cut all starts from the first row.
- The blunt start. A single pass of a V tooth or a V insert cannot remove
  the partial first thread: the V removes the crest of the ridge and
  leaves its base. On a turned thread the wave verdict convicts each cut
  that is not in a modelled groove, so the verdict needs a new law. This
  is design work, not a parameter. It stays open on #4740.
- Chip-break dips on a multi-start thread. The dip interval and ramps
  are laid against the single-start lead. Refused by name for now.

**Cost to change later**

- The limit is one constant (`MAX_THREAD_STARTS`).
- A different start shift for the turned thread changes the cached paths
  of multi-start threads only. Single-start output is byte-identical.

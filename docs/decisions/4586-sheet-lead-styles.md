## #4586 - Sheet lead styles, corner and edge starts, lead and order overrides

**What was decided.**

- The lead style lives in the shared kernel, `motion::sheet::lead`
  (`LeadStyle`): arc, perpendicular, tangent and angled. `LeadAsk` holds
  a style in place of the old `straight` flag. The arc and the
  perpendicular line give the same moves as before.
- An angled lead takes its angle in degrees from the tangent of the cut,
  turned to the waste side. The angle must lie between 0 and 180,
  exclusive. The two ends of that range have their own styles.
- The plan of one operation is `motion::sheet::lead_plan::LeadPlan`: the
  style of each end, the corner start, the edge start, the lead overrides
  of single contours and the manual cut sequence. The default plan gives
  the cut of each earlier file.
- This PR wires the plan into the plasma profile only. Waterjet and laser
  use the kernel style type, and their paths do not change.
- Under control compensation (G41/G42) each lead stays a straight line.
  An arc style is laid as the perpendicular line, as before. A tangent or
  angled line is kept, because it is straight. The lead length rule (at
  least the kerf radius) applies to each override too.
- Corner start (`motion::sheet::start::corner_seats`). An outside corner
  is a corner of the material that points into the waste, with a turn of
  30 degrees or more. The start is where the next edge of the cut begins,
  one kerf radius off the vertex. The sharpest corner with room for the
  two leads wins. If no corner has room, the contour keeps the automatic
  start and the path says so in a note. A start pick wins over the
  corner start.
- Edge start (`motion::sheet::start::edge_lead`, `edge_seat`). The plate
  is the outline of the setup's stock. The pierce point stands one kerf
  radius beyond the nearest point of the plate boundary. The code checks
  that the plate does not hold the point and that no stretch of the
  boundary is nearer than the kerf radius, less 0.01 mm. The lead-in is
  the straight line from that point to the ring. It is sampled each
  0.25 mm against the part grown by the kerf radius. The ring point with
  the shortest clear lead wins. The kerf law judges the lead again as a
  lit move.
- A contour whose cut stands off the plate already (a part at the plate
  edge) starts there with no lead-in.
- Refused by name with an edge start: a hole, a contour with no clear
  straight path from the plate edge, and a setup with no stock.
- An open run with an edge start must start off the plate. It has no
  lead, so a run that starts on the plate would pierce there. It is
  refused by name, also when the setup gives no plate outline.
- The plasma record states the edge start (`EDGESTART` in the
  `PLASMA` header, `edge_start` in the cached record of the project
  file). The Tormach PathPilot plasma post refuses such a path by name.
  PathPilot probes the plate with G15 at the pierce point of each
  contour, and an edge start pierces where there is no plate.
  Considered and dropped: a probe on the plate at the ring start,
  then a move to the pierce point off the plate. The control's
  behaviour between G15 and G16 at a moved XY point is not documented
  in the public sources that we use. A refusal is safe; a guessed
  probe sequence is not.
- The lead plan is part of the operation stamp when it is not the
  default plan. A changed plan makes a generated path stale. A plan at
  its default keeps the stamp of each earlier file.
- Under G41/G42, the shortest lead override is the kerf radius. When
  the operation states no kerf, the command door reads the kerf from
  the mounted torch's diameter, as the generator does.
- A contour is named by its number, from 1: the closed contours in pick
  order, then the open runs. The overrides and the cut sequence use this
  number. It does not change when the cut order changes.
- Manual cut sequence (`motion::sheet::order::resolve`). The sequence
  must name each contour one time. It is refused when it cuts a ring
  before a contour inside it, or before an open run that enters or
  touches it. The refusal names the two contours. Then
  `geometry::nesting::cut_order::validate_cut_order` checks the same
  order by its own nesting, as the issue asks.
- A small hole keeps the small-hole rule. A lead override on it is not
  used, and the path says so in a note.
- No new command: the fields are part of the plasma parameters, so the
  undoable `EditOperationParams` and the MCP `edit_operation` patch carry
  them. The project file keeps them as plain keys, absent when off.

**Why.**

- One kernel type keeps the three sheet kinds on the same lead geometry.
- A refusal is safer than a moved start or a changed order. The user
  asked for a sequence; a silent reorder would hide the problem.
- The stock outline is the only plate that the document knows. A guessed
  plate could put the pierce on the plate.
- The stable contour number lets a saved override survive a change of
  the cut sequence.

**Considered and dropped.**

- A refusal of tangent and angled leads under G41/G42. They are straight
  lines, so the entry rule holds.
- An edge start for holes by a cut through the part. This is never safe.
- A partial cut sequence (only some contours named). The sheet order law
  needs a complete schedule, and a partial list is ambiguous.
- A separate MCP tool for the overrides. The params patch covers them.
- Property page rows and the waterjet and laser wiring. They are in the
  follow-up issue named in the PR body.

**Cost to change later.**

- The file keys (`lead_in_style`, `lead_out_style`, `corner_start`,
  `edge_start`, `contour_leads`, `cut_sequence`) are part of the project
  format after the first release with them.
- The 30 degree corner threshold and the kerf-radius pierce distance are
  constants in `motion::sheet::start`. A change moves the start of each
  corner-start or edge-start cut.

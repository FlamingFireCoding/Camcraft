## #8079 - Rotary leads: a 90 degree Tangent arc and a straight Tangent line; the 180 degree lead is "Half circle"

**What was decided.**

- `RotaryLead` gains two shapes for Rotary Flow and Rotary Guided:
  `TangentArc { radius }` (a 90 degree arc) and `TangentLine { length }`
  (one straight move). Both lie in the plane of the pass tangent and the
  station radial at the join, as the half circle does, and the tool holds
  one pose through the lead.
- **Tangent arc**: the arc's centre stands `radius` off the join on the
  side of the tool axis (where the half circle's centre stands). The
  lead-in starts `radius` off the pass and `radius` back along it, moving
  in toward the pass, and meets the pass tangentially; the lead-out is its
  mirror (it leaves along the pass and turns out).
- **Tangent line**: the lead-in runs from `length` back along the pass
  tangent onto the pass start; the lead-out from the pass end to `length`
  on past it.
- **Where the plunge stands.** The half circle starts straight over the
  pass start, so its plunge is the radial plunge. The new shapes do not,
  so the tool first moves across ON the plunge cylinder (rapids chorded as
  the index chords that cylinder, under the join's pose) to the point of
  that cylinder that stands over the lead's start along the join's radial,
  and comes down along that radial. A lead-out that ends off the pass end
  rises along the join's radial onto the retract's cylinder and moves back
  across on it (feeds), and the retract's own move ends over the pass end.
  So every point of a lead, the air points included, stands at or under
  the cylinder the tool came down from: the hop for a link (issue rule 2),
  the clearance for the program's opening, where main's own opening
  stands. On an axial pass the move across is one move along the axis;
  on a pass that turns about the axis it follows the cylinder.
  Rejected: a slanted plunge from over the pass start to the lead start
  (it is not what a machinist means, and on a long line it runs a feed
  diagonally down near the part); landing the index over the lead start
  (it turns the rotary to that station, and the lead must hold the join's
  pose); one straight move across from over the join (the pre-review
  found its far end 3.19 mm over the hop for a 10 mm line on a ring:
  `hypot(hop, length)`).
- **Axial reach.** No point of a tangent arc or tangent line - its
  moves, its plunge and rise, its moves across - may stand past the
  part's axial ends: the model's own ends, clipped by a stated axial
  window. Past an end there is nothing the proofs read: the stock held
  past it and the chuck are not in the model, and a line has no other
  bound along the pass (a 60 mm line on Rotary Guided fed 60 mm along the
  axis through a held bar). Such a lead is not written: the pass keeps
  its plunge or lift, and the note names the pass, the end (the model's
  end, a held end where the stated stock goes on past it, or the window's
  end) and the reach (`rotary_lead_reach.rs`). **The user's ruling on
  #8652 (2026-12-24): on Rotary Guided tangent leads extend past the
  part's free ends, the way the half circle already reaches past a free
  end; they stay out of the chuck and fixture side.** So a free end - the
  model's own end with no stock stated past it and no tagged workholding
  within a lead's reach past it - lets a lead reach past it as far as the
  half circle that fits at its join does: half the room between the join
  and the hop (`0.5 * (hop - R_join)`; 4.995 mm for the 4 mm ball on the
  R 10 bar under a R 22 hop). `R_join` is the join's radius as `cyl_of`
  reads it: with a lateral shift, the height along the shifted radial, a
  hair under the true distance `hypot(R_join, shift)`, so read against
  the true distance the reach can run up to about 0.005 mm further (a 1 mm
  shift, ball 4, hop 18). A held end (the stated stock goes on past it,
  toward the chuck), a stated window's end and a steel end stay strict.
  **A steel end** (the round 3 pre-review's blocker): the setup's tagged
  workholding - the chuck, a fixture, the boxes the post gate's steel laws
  read, turning and fixed - standing within a lead's reach past a model
  end holds that end though no stock is stated there
  (`rotary_lead_steel::steel_past`). The window is an upper bound of what
  the gate sweeps there (round 4's blocker: it left out the spindle
  housing). It reads the gate's own band stack (`verify::steel_stack`:
  shank, holder, the spindle housing the setup's machine states, flute),
  or the tool where that is wider or taller: along the axis, half the hop
  (a lead's ball centre reaches less) plus the stack's widest radius; out
  from the axis, the plunge cylinder plus the stack's top over the tip,
  beside the radial by its widest radius, the lateral shift and the
  lead's own size (`hypot(clear + top, wide + |shift| + lead)`; round 6:
  a pass that turns about the axis carries its tangent lead sideways). So a chuck tagged 3.5 mm past a
  flush bar's end refuses the tangent leads at that end by name, the
  passes keep their plunge and lift there, and the op posts where
  lead-off posts; before, the leads were planned into the chuck and the
  post gate refused the whole op. On a machine that states its spindle
  body (80 x 60 mm), a block 40.7 mm past the bar's end - out of the
  tool's reach, inside the housing's - holds that end the same way;
  before, the housing struck it (129 / 53 problems) and the op was
  refused. The gate's smoothing growth of the boxes is within the
  window's slack (half the join's radius along the axis, the ball radius
  out from it). The steel set is every box the gate reads, the machine
  table included (the note says "a tagged fixture or the machine table").
  A turning box is read about the axis. **A fixed box** (round 5's S1: the
  table, read as if it turned, held both ends on the shipped Grbl,
  FluidNC and LinuxCNC 4-axis templates, Z travel -100, so no lead was
  ever written past a free end there) is read where the gate reads it:
  in the machine frame, each pose turned about the axis onto machine +Z
  (`posed_steel::upright_turn`). The Guided pose is radial, so the tool
  stands over the axis on the spindle side; every band rises from the tip
  (at least `r` under the axis) and stands at most its widest radius off
  its line. So a fixed box holds an end only if it also comes higher than
  `r + wide + lead + g` under the axis and within `wide + |shift| + lead
  + g` of its vertical plane (`rotary_lead_steel::fixed_unreached`), `g`
  the gate's growth of each capsule over one 0.5 mm interval: its travel,
  plus the turn of a full interval, `0.5 / top` times the band's top and
  its distance from the axis (a lead holds one pose, so the turn is slack).
  Only where the gate states that frame: a stated
  axis, one rotary, no spindle C, no tilted frame, a level axis; anywhere
  else the box is read as turning, as before. On grbl-4axis the arc and
  line are now written past both free ends (26/26, 17/18) with no fixture
  problem, a fixed box under the bar at Z -40 frees both ends with no
  problem, and a fixed block at the holder's height past the end still
  holds it. Chosen over dropping the table outright (a table that rises
  near the axis still holds) and over a bare "under `axis - r`" cut (the
  gate's capsule growth reaches lower). The op's stamp does not carry the steel or the
  housing, as for every kind (the M2.3 law: the post gate re-reads them
  live), so a cached program is never posted past a moved fixture.
  Rejected: the post gate as the only guard (a whole-op refusal where the
  lead-off fallback is at hand). The floor, the swept-ball proof, the tool column, the keep-out
  and the hop fit read the lead past the end as everywhere else. Chosen
  over an unbounded reach because past a free end nothing is modelled
  either, and the half circle's reach is the one main already writes
  there; chosen over the strict end because the user ruled it. A model
  with no stock stated cannot tell its chuck end from its free end: that
  end is read as free, as main's half circle reads it; stating the stock
  (or a window) keeps it strict. On Rotary Flow a ring pass turns about the axis at
  one station, so its leads cannot reach an end; a helical pass (a
  groove) also runs along the axis, so its leads at the first and last
  turns can, and they are bounded the same way (a 1 mm tangent arc off
  the groove's pass 1 is refused, 0.164 mm past the model's end). Under
  a lean the ball centre is not the whole tool: the tilted body stands
  along the axis past its centre by more than its radius, so a lead whose
  centres keep within an end can still carry the body past it (round 4:
  leaned 10 degrees on 5 axes, the groove's 6 and 10 mm lines reached
  0.149 / 0.179 mm farther past the low end than lead-off's body). So
  leaning, a tangent arc or line's body - the ball and each band's rim at
  the lead's pose - may stand past a strict end no farther than the body
  of the same program with the lead off does (read once from that
  program, `rotary_lead_drive::flow_lead_off`); a lead that would is not
  written, by name (`Reach::body_holds`). Rejected: lead-off's body at
  the join alone as the bound (it stood down every 1 mm line on the
  leaned groove though the program's own body reaches farther, with no steel near); a body
  read with no lean (the body stands about the centre as on the pass).
  Planning that program doubles the time of a leaned tangent lead (the
  groove: 0.22 to 0.44 s, release build); a stepdown level is planned with
  its own pattern memo.
  **Rotary Flow beside workholding** (round 6, mkinney's pre-read): that
  bound is one span for the whole program. It leaves out the spindle
  housing, and a lead may meet a clamp at its own radius or lean that the
  farthest pass clears at another. So Rotary Flow is handed the setup's
  workholding and the gate's stack as Rotary Guided is. Past an end where
  some stands within reach (the same window, a lean adding `top *
  sin(lean)` along the axis), the whole stack, read as one cylinder of its
  widest radius, may stand no farther past the end than it does at the
  lead's own join, under the same pose, where lead-off's plunge and lift
  stand too; within the end, anywhere (`Reach::stack_holds`). It is read
  upright as well as leaned, since a pass that ends short of the model's
  end lets a lead run toward it, and on Rotary Guided too (a radial band's
  re-entry). With no workholding in reach nothing is read there and the
  span bound stands as it was. A fixed box is read upright only where the
  lean turns about the machine's one rotary. Rejected: the housing added
  to the program's span (two radii still pass it); lead-off's body at the
  join everywhere (above). Not read: a clamp beside the part, not past its
  end; the post gate judges it, as for every lead.
  The half circle is not read by this law: its reach is bounded by the
  hop fit, and its program stays main's, bit for bit.
- **No tangent arc or line dives under its join** (the round 2
  pre-review's blocker). Inside the part, a pass that starts or ends on
  the rounded edge of an air gap has a tangent that points in toward the
  axis, and a lead along it goes down: on a parted bar cut from one solid
  R 11.5 bar, a 6 mm line fed 6.47 mm into the stock, 3.39 mm deeper than
  main's deepest half circle there. Stock in a gap is not in the model,
  so no proof reads it. So no move of a tangent arc or line (the lead,
  its plunge or rise, its moves across) may come nearer the axis than
  its join's ball centre, past the float allowance; such a lead is not
  written, the pass keeps its plunge or lift, and the note names the pass
  and the depth (`rotary_lead_reach::floor`). Each straight move is read
  at its own nearest point, not only at its ends: on a groove cut with a
  lateral shift a 20 mm line whose ends both stood over the join passed
  2.8 mm under it in between. A lead along a radial ring, groove or bar
  face is level (a line stands at `hypot(R, s) >= R`, an arc's circle on
  the tool's side of the pass), so the floor does not fire there. It does
  fire where the pass is not level at its end: the groove's passes 2 and
  5, and a faceted ring cut with a lateral shift, where the lead runs
  along the flat's offset plane toward the flat's foot (a 12-flat ring
  with a 1 mm shift: 54 of 120 tangent leads, every lead-in of an arc of
  1 mm or more and of every line, by 0.001 to 0.097 mm). Those passes keep
  their plunge, the lead-off program there, and the note names the
  depth. It reads
  the tangent arc too: the arc rides the half circle's circle, but it is
  written at radii the half circle does not fit (it rises `r`, not `2r`),
  and on the shifted groove a 3 mm arc dipped deeper than any lead main
  writes there. Rejected: the floor on the line only (that loss), and a
  floor that reads the lead's points only (the shifted line above).
  Consequence: on Rotary Guided no tangent lead is written at an air gap
  (the pass meets the gap on its rounded edge); one is written where a
  pass starts or ends on a level face, as at a bar's free end (the ruling
  above).
- **Proof.** Every new shape runs through the same reads as the half
  circle, and the axial reach above: the hop-cylinder fit, the swept-ball proof
  (`rotary_lead::prove`, the `rotary_flow_guard::prove_path` law), the
  tool column (`Body::read`), and the "Do not touch" keep-out. The move
  across and the rise are in the proven chain and the keep-out list. A
  lead that is not proven is not written: the pass keeps its plunge or
  lift, and the note names the pass, the shape and the reason.
- **Stored names.** `tangential` keeps its meaning, the half circle (the
  UI's "Half circle"), so a saved job posts the same program. The new
  shapes are stored as `tangent_arc {radius}` and `tangent_line {length}`.
  The half circle's moves, notes and stamp bytes are unchanged, so no
  stamp salt is added (`stamp_8079.rs` is not needed: no generator output
  changes for an existing setting).
- **UI.** The Rotary Flow and Rotary Guided Lead in / Lead out tab is a
  "Lead in/out" drop-down: None, Tangent arc, Tangent line, Half circle,
  in that order (issue rule 3: the tangent arc is offered first after
  None). A shape picked after another keeps the size set.
- **Flat end mill and bull nose.** Both kinds already refuse any pass lead
  with a flat or bull-nose tool by name (the shaped seats); the new shapes
  are refused the same way, with no new code.
- **Rotary Parallel and Rotary Contour.** Their posed lead
  (`rotary_lead_posed`, #7479 slice A) plans the half circle only, so the
  new shapes are refused at their door by name ("pick Half circle"),
  until #7479 brings them there. Their UI is unchanged.

**Why.** The issue's reporter (a machinist) reads "tangential" as a tangent
arc or a tangent line, not a 180 degree loop that starts over the pass start
and runs backwards. The two shapes follow this codebase's own 2D leads
(`Lead::Arc`, a quarter arc; `Lead::Linear`, a straight line) set into the
rotary lead plane, from general machining practice.

**Dropped / not in this PR.**

- The 2D Contour lead labels (Linear -> Tangent line, Arc -> Tangent arc,
  Tangential -> Half circle, issue rule 6) are left for a separate change:
  they touch a different page, its tests and evidence, and this PR is
  already wide (motion, app, project file, UI). The follow-up is filed
  as #8812.
- Rotary Parallel, Rotary Contour and Rotary Offset get the new shapes with
  #7479.

**Cost to change later.** The shape geometry is one module
(`rotary_lead_shape.rs`); the stored names are additive enum tags, so a
later shape is one more tag.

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
  so the tool first moves across at the plunge cylinder (a rapid, like the
  index's own moves on that cylinder) to stand over the lead's start, and
  comes down along the join's radial. A lead-out that ends off the pass
  end first rises along the join's radial to the retract cylinder, and the
  retract then moves across to its usual point. Rejected: a slanted plunge
  from over the pass start to the lead start (it is not what a machinist
  means, and on a long line it runs a feed diagonally down near the part);
  landing the index over the lead start (it turns the rotary to that
  station, and the lead must hold the join's pose).
- **Proof.** Every new shape runs through the same reads as the half
  circle: the hop-cylinder fit, the swept-ball proof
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
  already wide (motion, app, project file, UI). Follow-up, not filed.
- Rotary Parallel, Rotary Contour and Rotary Offset get the new shapes with
  #7479.

**Cost to change later.** The shape geometry is one module
(`rotary_lead_shape.rs`); the stored names are additive enum tags, so a
later shape is one more tag.

## #4717 - Open sketch contours choose a physical side

**Decision:** Extend the existing per-chain `side` override with `left`
and `right` for an open DXF sketch chain used by 2D Contour. Reuse the
existing field in the page, MCP picks and project files; add no operation
field or crate dependency. Closed chains retain `inside`, `outside` and
their default Auto behavior. Open chains with no side override retain
the existing centerline motion under operation Side Auto. An explicit
Left/Right choice takes precedence over operation Side Inside or Outside
for that chain.

The primitive with the lowest index in the imported drawing that belongs
to an open chain defines its direction. This is import order, not general
DXF file order: direct entities precede expanded INSERTs, and a block's
own items precede its nested INSERTs. Placement and mirroring transform
the primitives before this rule is applied. A chain assembled from
inconsistently directed primitives has no single authored direction; this
rule makes the choice deterministic. Check the drawn endpoints and preview.
The reader's import order stays, and DXF expansion does not change:
inconsistent directions have no unique authored answer, and all side
readers must use the same visible rule.
Keep the canonical
chain identity and its stored walk unchanged; resolve authored direction
separately for the sided ride, then apply the explicit Reverse setting.
Left and Right are measured along that resulting direction. Reverse
therefore changes the physical side;
the operation's climb setting chooses cutting direction without changing
the selected physical side. Resolve the placed chain, apply its explicit
reversal, and call the existing open-run offset helper at cutter radius
plus wall stock. Orient the returned ride for climb, then let the normal
open-chain generator apply the operation's cutting direction.

MCP `list_features` exposes `drawn_start` and `drawn_end` on each sketch
chain row, in world coordinates. They describe the authored open-chain
direction selected by that import rule before Reverse; both are null on
closed chains. Left/Right is
judged from `drawn_start` toward `drawn_end`, then reversed when requested.
Keep the existing `start` and `end` fields in canonical sample order for
older clients. Replacing their meaning would change an established reader
contract and hide the distinction between stable identity and drawing
direction. The new fields supply that distinction without changing IDs,
canonical samples or unset centerline travel.

**Why:** The existing offset helper already owns side construction and
folded-offset refusal. The app needs only world-aware glue for the selected
chain, mounted tool and per-chain setting. Generation and preview share
that glue so they show the same tool-center ride. The UI keeps the ride
lazily in its existing bounded display memo, under the operation and
generation stamp that already includes tool geometry. The chain lookup
uses the region memo's existing fill identity, so outline, fill and chain
lookups share one full stamp read per frame. Still frames reuse the
offset; a tool radius or side change rebuilds it. The selection memo stays
tool-independent because it resolves chain identity and side kind, not
the physical offset. A failed offset names
the sketch chain rather than silently returning to centerline.

Use the existing open-chain generator for levels, leads, entries and
links. When any selected open chain is sided, the walls in this proof are
the selected closed chains and sided open chains; unset open centerlines
are not walls. Prove that each sided chain's main ride, plunge footprint,
leads and extensions clear those walls at cutting depth by cutter radius
plus wall stock. The grazing allowance is the smaller of 0.01 mm and half
that offset, so a small offset still requires positive separation. Also
check the closed chains' final paths against the sided open walls,
including the carried source top when a height uses it. In the same mixed
operation, also check unset open paths against the sided open walls.
Unset paths are not walls and their requested motion is not offset or
rewritten, but a conflicting cut now refuses. Name both chains when
possible, or the closed group and affected sided chain. Operations with
no sided chain retain their previous behavior. Put an intentional
centerline cut through that wall in a separate operation.
Reuse the CL chord walkers and geometry's segment-gap predicate; add no
offset or intersection algorithm. Refuse a sided chain
that self-touches or retraces before constructing its offset. Redundant
collinear vertices that keep moving forward remain usable. Contact tests
may merge near-coincident samples without changing the generated ride:
the existing chainer preserves small gaps between joined primitives, and
sampling retains gaps greater than 1e-9 mm. Conservative padded bounds
may skip provably distant segment pairs before the same segment-gap test;
that shortcut must not change contact or clearance answers.

**Mixed operations:** An earlier draft exempted unset paths in a mixed
operation. They are now checked too: a new sided choice promises a wall,
so every final cutting path in that operation must respect it. The unset
path remains available as a separate operation, and legacy jobs with no
sided choice retain their behavior.

The tiny collinear return join `(0,0), (10,0), (9.9999995,0), (20,0)` does
not establish a bad offset by source trace. Its return segment is contained
in the forward segments, and nearest-segment ties keep the earlier forward
segment. Do not change the offset or remove its ride points on that
evidence alone. The small transverse-gap case keeps its existing refusal. That
roughly 1e-6 mm distinction stays because it is far below what a
cutter can hold; this is not evidence for changing the ride construction.

**Approximation:** The added wall-clearance check reuses sampled geometry,
not exact analytic curve distance. CL arcs use `Move::segments3` at
0.001 mm requested chord sagitta. DXF chain sampling requests
`(tolerance * 0.05).clamp(0.0001, 0.0005)` mm sagitta. Each sampler caps
an arc at 1024 segments; reaching that cap can exceed its requested error.
When both requested errors are achieved, the two chord approximations can
reduce actual clearance by about 0.0015 mm beyond the grazing allowance.
The DXF sampler also floors the angular step at 1e-4 radians and uses a
PI/4 step when sagitta/radius is at most 1e-12. Chords alone therefore
cannot prove a very large wall: at R10000 over half a turn they stand
about 0.0118 mm inside the drawn arc, so a small cutter could cross the
arc and still clear every chord. Each wall carries the error its sample
really achieved (`chord_error`, the placement arithmetic pad from #4649
and 1e-7 mm for endpoints the sampler drops), and each checked move
carries its own arc error. A gap must
exceed the sum of both errors. Any error beyond the requested one also
comes out of the grazing allowance. So the limit of about 0.0015 mm holds
for larger arcs too. Errors within the request keep the existing limit,
to within that 1e-7 mm.
A move's error is the circular sagitta of the chords it really got.
Where an arc's end radii differ, the walker makes its radius linear in
the sweep, so the error is the walker's own bound for that curve at the
chord count it used. It still holds at the 1024 cap. A large fitted arc
whose end radii differ slightly can reach that cap. A vertical entry arc's
end radii may differ by up to 0.0001 mm. Where the walker meets the
requested 0.001 mm, its error stays there, to within rounding. An entry
arc large enough to reach the cap is charged its larger error.
This adds no exact curve kernel and changes no sampler.

Only motion at or below the material top cuts. Straight moves and XY arcs
are clipped there. A vertical (XZ or YZ) arc's chords also stand off the
arc in Z, so the arc can be in the material where its chord is still
above it. Those chords are clipped at the top plus the arc's error. This
can refuse a vertical arc that comes near a wall up to twice that error
above the material. A larger gap above the material is not affected.

A sided open wall whose error leaves no gap that its own ride could prove
is refused by name, in generation and preview; split the curve into
shorter arcs. A closed wall has no such ride, so it isn't refused for its
error alone. It keeps its full error in the checks, and only a sided cut
that comes near it is refused.

A refused path names the wall it enters. It also names the chain being
cut, or says it is a group when several closed loops are cut in one pass.
It marks where the checked chord crosses the wall or comes nearest to it,
at that chord's height, and shows the moves up to the refused one. A
refused nominal ride names both chains and shows any earlier paths, but
has no marker. Skips made before the first generated path keep their notes.
The existing control/wear compensation refusal still applies.
Refuse tabs and source start/exit picks by name on a sided sketch chain:
neither tab support nor source-to-offset pick mapping is added. The
unset centerline in an operation with no sided choice keeps its existing
behavior. Existing open-chain
Helix, Ramp and Arc entry fallbacks keep their named plunge notes. Adding
the chain label uses the existing error-message mapping so a located or
ghosted refusal retains its location and display path.
Only sided open chains receive that prefix; unset-chain refusal text stays
byte-identical, including an all-blocked selection.

**Validation:** Left/Right on a closed chain and Inside/Outside on an open
chain are named refusals at the edit and pick doors, with generation as
the backstop. The Boundary controls still take material-side
Inside/Outside only; a shared enum does not make Left/Right valid there.
A per-chain override remains a 2D Contour control and is refused on other
operation kinds.

Dormant legacy Inside/Outside and Reverse rows that name unselected
chains have no effect. A Left/Right row naming an unselected chain is a
named re-pick refusal on every source, including solid-only sources
loaded from a project; job collection checks it before dispatch. A normal
geometry re-pick or source retarget reconciles inherited rows by removing
unselected Left/Right choices in the same undoable edit and retaining
choices on chains still selected. Explicit MCP replacement rows receive
full validation. Parameter edits validate new or changed rows rather
than rejecting unchanged dormant legacy rows.
If reading the selected chains fails, reconciliation preserves all rows
instead of treating the failed read as an empty selection. A source known
to contain no profile can still discard inherited unselected Left/Right
rows. When generation has a profile and sided rows but the chain read
fails, preserve that read's own error instead of reporting a misleading
unselected-row refusal. Dormant legacy rows keep their prior behavior.

MCP parameter edits must preserve an explicit clear of the side, reversal
or override list when default-valued fields are omitted by serialization.
Keep that normalization in a small child helper and retain the existing
unknown-key validation; clearing a choice is not permission to ignore a
misspelled field.

**Persistence and caches:** Keep the existing project structure and
generator-output version. Preserve the old override digest bytes for
unset, Inside and Outside; give Left and Right distinct new digest values.
Authored direction contributes only when a sided open ride uses it, so an
orientation-only source replacement stales that ride. Canonical chain IDs,
unset motion and old digest values stay unchanged.
Chain IDs round coordinates to 1e-6 mm, so a smaller redraw can keep every
ID and still change a wall verdict. An operation with a Left/Right row
also stamps the existing exact primitive signature of each source drawing,
once per drawing. That covers unset and closed neighbors too. Any other
geometry, layer or order change in those drawings also makes the operation
stale; regenerating is safe. Operations with no Left/Right row keep their
stamps.
Scope the corrected side and wall-room stamp term to operations containing
Left/Right rows, including invalid loaded rows whose earlier cache could
have taken an ordinary solid path. Do not invalidate legacy operations
through the global generator version.
Changing a side parameter makes that operation stale through its existing
input-based stamp. The normal predecessor-path dependency is unchanged:
regenerating a different path can make a following operation stale because
its stock verification consumes that path. Legacy projects with no sided
choice keep their old motion.
A new project
using Left/Right requires a build that knows those enum values; an older
build refuses the unknown value rather than guessing a material side.

**Code shape:** Put the world-aware sketch side door beside the shared
open-ride glue instead of growing the existing selection module. Move
the Boundary draft entry list and its types into a child module to keep
the edited UI files within the size limit. The existing Boundary geometry
helper holds its explicit side-validity check; the split adds no new
stock or offset algorithm.
Keep DXF `list_features` chain and layer views in the private
`features_sketch` child module. Adding drawn endpoints to the existing
oversized feature reader requires this domain split under the 400-line
rule. Reuse its parent helpers for world points, bounds and feature IDs;
the split adds no reader engine or geometry algorithm and changes no
public UI or MCP contract beyond the additive endpoint fields.

**Dropped:** A second side field, a new motion kernel, new wall-pass
planning, path sorting, custom geometric cleanup and any allowance for
a drawn chain to cut a kept part. Existing collision, keep, gouge,
stock and post checks are unchanged.

Preview resolves the same protected items as generation and uses their
emptiness to decide whether to check the nominal ride. This matches
`AvoidSpec::is_empty`, which depends only on its item list. The preview
does not build a second mounted-tool specification or draw the clipped
feeds. Generation keeps its complete existing protection specification
and checks the surviving cutting path after clipping.
In a setup with a tilted work offset, **Do not touch** can still show a
nominal ride that generation refuses. Generation decides.

**Cost to change later:** Supporting tabs or a picked start on an offset
run needs its own geometric mapping and negative pins. More wall passes
must use a separately specified law rather than changing this one-ride
side control. No migration is needed to add further enum values, but
older builds will continue to reject values they do not understand.

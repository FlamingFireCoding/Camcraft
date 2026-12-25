## #8647 - 2D Contour, Inside: the traverse over the carried core

This fixes a loss that the #8398 fix (#8425) brought to `main`.

**What was decided.** On the bore side the rings cut only their bands. Where
no chord fed across the core, the core still stands at the stock's top
(`entry_top`, the carried stock's where one is stated). A traverse across it
now crosses at one plane, `contour_bore_over::over_core`: the stock's top plus the
plunge height, never above the clearance plane and never under the link's
plane `tz`. This is the same plane as #8496's `hop`: `Approach::validate`
refuses a negative plunge height, so the `.max(0.0)` in `over_core` changes
nothing on a valid input. The tool goes
straight up over itself first, crosses, and the arm comes down on the
lead-in's start. The rise runs in four places:

1. The Ramp arm's zig-zag on a lower level (`bore_entry`, the zig branch).
2. The fed stand-in of that arm (`start_plane::lifted_or_fed_over`).
3. A ring after another one at its level (`contour_step::engage_level`,
   `Step::traverse`): the pass link's traverse from the earlier ring's end
   to the next ring's lead-in. This applies on every level, the first
   included, and whatever arm enters the ring. The arm then starts from
   the plane the traverse crossed at (`BoreStep::tz`), so a helix orbit,
   an arc lead or a substituted dive that starts off the lead-in's start
   traverses on at that plane and never comes down across the core in one
   diagonal rapid. `Said::zigged` still reads the level link's plane
   (`BoreStep::link_tz`). The arm's own start plane rises with it, and a
   longer drop may no longer fit. Where the arm from the crossing plane
   states a note that the arm from the link's plane does not (a
   substituted dive, a refusal), the arm keeps the link's plane, as before
   (`contour_bore_over::bore_entry_over`). The wall side keeps its plane.
4. A tabbed level after a zig-zag of the Ramp arm on the same path
   (`Said::zigged`). The flag is set where the zig-zag ran with
   `over_core` over `tz`, also where that level's own traverse did not
   have to rise because a ring-to-ring traverse had already crossed over
   the core. It is sticky: a later arm that does not rise (its chord
   stands, or its link's plane already stands over the core) leaves it
   set. The tabbed rise has no margin: it rises however little the plane
   stands over the tool.

The chord, the first engagement (it comes down from clearance) and the
other arms' own traverses keep their plane (except after a ring-to-ring
rise, place 3).

**Why.** #8425 replaced the straight chord across the uncut core by the
zig-zag on the lead-in and the ring. The chord had fed through that core
and cut it away. The zig-zag cuts only the path, so the core still stands
at the carried top, and the traverses ran at the retract plane under it.
The first round fixed places 1, 2 and 4. An independent pre-review found
place 3: on an island bore the ring-to-ring traverse ran at the retract
plane before the arm, so place 1's rise never fired (42 of 6,000 focused
cases worse than the parent, worst 7.54 mm). On the first level the same
traverse crossed the core in the parent too (4.59 mm). One rule covers
both.

**Evidence.** The pre-review's oracle: the stock height at each 0.1 mm
lattice point is lowered exactly by every earlier cut, and each rapid is
read against it. Each rapid of a case is compared with the base's, sorted
(the k-th deepest against the k-th deepest), not only the deepest one.

| Probe (cases) | vs `main` 4809c54216 | vs parent bba4cfee39 |
|---|---|---|
| Broad (12,000) | 2,476 changed; 0 worse | 3,657 changed; 1 worse (4038, #8409) |
| Islands, Ramp transition, Retract pass link (6,000) | 4,065 changed; 0 worse | 4,234 changed; 0 worse |
| Every transition kind (12,000) | 1,520 changed; 0 worse | 2,634 changed; 1 worse (4038, #8409) |
| Islands, every transition and link (8,000) | 2,342 changed; 0 worse | 2,965 changed; 4 worse (#8409) |
| The first round's verifier (40,000; deepest rapid per case only) | 11,342 changed; 0 worse | 14,057 changed; 0 worse |

On every row there are 0 deeper feeds and 0 posted/refused flips. Every
program that changes against `main` is in the salt's scope. The cases that
are worse than the parent are identical on `main`. They come from #8409
(the tabbed levels' dropped lead-in and lead-out) and are left to their
own issue.

A second independent pre-review counted every rapid on 7 probe sets
(88,000 cases) against `main` 794570ccbb and 4a572670ed: 0 worse, 0
deeper feeds, 0 flips, 0 changes outside the salt. Its two surviving
mutations (a 0.5 mm margin on the tabbed rise; `=` for `|=` on
`Said::zigged`) are now each killed by a pin. Its focused and own probe
sets (26,000 cases) read 0 worse against `main` f454f176f8 as well.

**Staleness.** `stamp_8647` salts every program the rise can
reach: the bore side's Ramp transition arm (`stamp_8398`'s scope), or a
bore-side ring entered by an arm across the hop plane (the pass link is not
Clearance, and the entry or the transition arm is not Plunge). The second
class holds the Ramp entry under a Helix or Plunge transition. Its
first-level ring-to-ring zig-zag sets `Said::zigged`, so the tabbed levels
below rise. Both salts sit on their own lines in `stamp.rs` and `stamp_modules.rs`.

**Dropped.**
- A rise only where `tz` stands under the stock's top, without the plunge
  height. It would change fewer programs, but the pins hold the exact
  plane, and #8496's `hop` takes the plunge height too.
- A ring-to-ring rise only after a zig-zag (`Said::zigged`). It would leave
  the first level's crossing, which the parent had as well.
- Setting `Said::zigged` only where a rise was posted (the pre-review's
  N1). The tabbed levels below a first-level ring-to-ring zig-zag would
  then cross the core at the retract plane (4.59 mm in the pre-review's
  case 5164). The salt was widened instead.
- A rise before the whole arm, and a rise on every tabbed bore level. Both
  would lift the levels whose chord fed the core away.
- A margin on the rise (rise only where the plane stands some distance
  over the tool). Carried stock 0.49 mm over the retract plane still
  meets the tool; each rise has a pin just under its plane.

**Refresh on `main` 906a9b49d0.** Two pre-reads of `0b529fd1d3` found
that after the ring-to-ring rise the arm still got the link's lower plane,
so a Helix, Arc or substituted arm that starts off the lead-in's start
came down across the core in one diagonal rapid (7.21 mm in their case;
not worse than `main`, where the crossing before it was in the stock).
The arm now gets the crossing plane. Giving it the plane alone hid the
zig-zag from the tabbed levels (two pins went red in the pre-read's
trial), so the `zigged` test keeps the link's plane. From the higher plane
an arc that is not centre-cutting refused two probe cases that `main`
posts (its lead room is blocked for the longer drop), so the arm keeps the
link's plane wherever the higher one states a new note.

**Cost to change later.** The plane is one function (`over_core`), read in
four places. A wider rule is a change to that function plus a new salt.

**400-line split.** `over_core` and the zig-zag's rise (`zig_over_core`)
sit in their own module, `contour_bore_over.rs`, and `column_top` moved
to `contour_bore_chord.rs` (the column law it serves), so that
`contour_bore.rs` stays under 400 lines. The pins are split over
`contour_zig_traverse_carried.rs`, `_lifted.rs` and `_rings.rs`. Both
are pure moves: the output is byte-identical to the head before them.

**Not changed (follow-ups, the same in the parent).**
- A level link's traverse from one ring's end to another ring's arm.
  Example: from an island ring to the outer ring's helix under a Helix
  transition.
- A tabbed ring-to-ring move by the pass link's own hop
  (`contour_ring_link::ring_dive`).
- The chord's own traverse to its start (a rise there would come down
  over the chord's start, where the core stands; a pin holds the plane).
- The entry ramp's own zig-zag arm and the named substituted dive, where
  no ring-to-ring traverse rose before them.
- The wall side's ring-to-ring traverse between two part loops.

These still cross at the retract plane where carried stock stands over it.

## #8398 follow-up - 2D Contour, Inside: the zig-zag's traverse never crosses the carried core

Issue number provisional: this fixes a loss that the #8398 fix (#8425)
brought to `main`. It is filed under #8398 until it has an issue of its own.

**What was decided.** On the bore side, where the zig-zag or the fed
stand-in takes a lower level of the Ramp arm instead of the straight chord
(`contour_bore::bore_entry`), the traverse to the lead-in's start rises
first: the tool goes straight up over itself to the stock's top
(`entry_top`, the carried stock's where one is stated) plus the plunge
height, never above the clearance plane and never under the level link's
plane `tz`, crosses there, and comes down on the lead-in's start
(`contour_bore::over_core`). This is the `hop` of #8496, the same formula,
so the two reconcile when #8496 takes `main`. The fed stand-in traverses at the same plane
(`start_plane::lifted_or_fed_over`). After such a zig-zag, a tabbed level
of the same path rises the same way before its axial dive at the lead-in
(`contour_step::engage_level`, flag `Said::zigged`). The chord, a plane at or
over the top plus the plunge height, the first engagement (it comes down
from the clearance plane) and every other arm keep their traverse.

**Why.** #8425 replaced the straight chord across the uncut core by the
zig-zag on the lead-in and the ring. The chord had fed through that core
and cut it away; the zig-zag cuts only the path, so the core still stands
at the carried top. Its traverse ran at the retract plane, under that top.
A probe of 40,000 seeded cases found 488 rapids into carried stock that
the parent `bba4cfee39` did not have (worst 7.72 mm). 475 were the
zig-zag's or the stand-in's traverse; 13 were the tabbed levels' traverse
to their dive, which the chords of the parent had opened by chance.

**The tabbed lead-out (third class).** On the #8425 merge, a tabbed
level's lead-out arc fed 15.19 mm into the same core (the parent's worst
on that case: 3.69). #8409 (#8369), merged after #8425, drops a tabbed
level's lead-out under whole levels by name ("the tool lifts off the wall
there"), so on `main` the case already feeds 3.69. This change keeps that:
a pin holds the case (red on `04c2c9aa25`, green on `main` and here). No
second rule was added.

**Dropped.**
- A rise only where `tz` stands under the stock's top (without the
  plunge height): it changes fewer programs, but it differs from #8496's
  `hop` for the same traverse, and the two would disagree at the refresh.
- A rise before the whole arm (the verifier's trial): it lifted the chord
  levels too and changed 10,341 programs against the parent.
- A rise on every tabbed bore level: the core stands only where a
  zig-zag, not a chord, took the levels above; elsewhere it changes
  programs the parent already posted the same way.

**Effect on other paths.** Probe, 40,000 cases, this branch vs the parent
`bba4cfee39`: 0 rapids deeper into stock, 0 deeper feeds, 0 posted or
refused flips; 4,148 shallower feeds (the #8398 gain, as on `main`) and
2,959 rapids that meet less stock. Against `main`: 8,965 programs change,
every one Inside with a Ramp transition arm and a Retract level link (the
retract plane under the stock's top plus the plunge height); 0 worse on
either measure, 3,273 rapids better (the zig-zag traverses that the parent
had too). The rest only rise higher over air.

**Staleness.** `stamp_8398_traverse` salts the same scope as `stamp_8398`
(the bore side, transition arm Ramp), on its own line in `stamp.rs` and
`mod.rs`: a cache made under #8425 reads Stale once.

**Cost to change later.** The rise is one function (`over_core`) read in
three places; a wider rule (for example #8496's) is a change of that
function plus a new salt.

**Not changed (follow-ups).** The entry ramp's own zig-zag arm (`Entry3D::Ramp`
with a ramp angle over 0) and the named substituted dive still traverse at
`tz`; both are as in the parent, so they are not part of this loss.

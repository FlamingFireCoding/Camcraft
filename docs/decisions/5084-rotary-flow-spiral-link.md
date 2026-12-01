# Rotary Flow spiral link option (#5084)

## #5084 - Rotary Flow: a spiral option that blends the stepover instead of retracting between passes

**What was decided.** The maintainer fixed two of the outline's open
questions; the implementation recorded its own three:

1. **Limited C travel refuses by name** (maintainer, decision 3): a
   Spiral on a machine whose stated C travel is limited is refused at
   `generate`, before a move is planned, naming the travel and the
   `Lift` way back. No unwind workaround in this pass. The check is
   pre-flight and whole-op: the op is refused whenever it turns about
   a machine C whose travel is stated and finite - not per stretch,
   which only the planned path could judge. A per-stretch analysis
   was dropped: the seam-to-seam C span is the chain's own winding,
   known only after generation, and a second refusal after a full
   plan says the same thing later and costs the plan.
2. **No project-version rung** (maintainer, decision 4): the
   `link_style` enum rides the current format additively, serde
   default `lift`, exactly the `GapLinkDto` law. The default
   preserves the moves, so every older file reads unchanged.
3. **The open-chain seam is the straight diagonal** across the
   band's developed `(place, cross)` square, per the outline's
   finding 2: pass k's end to pass k + 1's start, ramping the cross
   fraction one stepover. A developed-closed pair takes the short
   tail ramp at the lap seam instead (the place held, the cross
   ramped). The diagonal re-walks an open chain backwards; the
   alternative - a meridian path off the blend square - would leave
   the band surface the passes are certified on, so it was dropped.
   A seam the ramp cannot certify falls back to the Lift hop, said
   in the notes (the GapLink ladder's law).
4. **The op digest folds the style into the climb byte** (climb |
   spiral<<1): a link-style edit must regenerate, and the digest
   writer's `params/` files sit at the 400-line law - a second byte
   would push `multiaxis.rs` past it. The digest is a staleness key,
   not a format, so old stored digests merely read stale once and
   regenerate.

**What it costs to change later.** A per-stretch C check (or an
unwind story for spirals: rewinding at the between-band clearance
links) can replace the whole-op refusal without touching the kernel;
the seam shape can gain a meridian walk if a band ever needs the
short seam without a closed chain.

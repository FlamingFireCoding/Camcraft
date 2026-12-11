## #6600 - Rotary Flow: no station below the radial drop's touch; the overhang refusal moves from the plunge to the chord

**Decided.** `ball_center` (`rotary_flow_pass.rs`) floors every station at
the radial drop's own touch at that station (`contact`): a radius below the
touch is never a station, even where the unsigned distance clears it. The
march corridor runs to the higher of the seed and the touch plus `PUSH_CAP`
radii, so a buried seed can march out. The chord depth-cap refusal tells a
station JUMP (two neighbouring stations more than a ball radius apart) from
a narrow band: a jump names "material stands over the flow line (an
overhang, or a lobe the guides' blend crosses)" and no longer says "use a
smaller ball".

**Why.** The drop's touch is the outermost touch on the radial. A centre
below it is buried in the solid, or under material that the radial shank
passes through. On a twisted part the guides' blend carried a radius about
2 mm inside a lobe; the unsigned distance read it as clear, the next station
was pushed out through the lobe, and the chord was refused as "use a smaller
ball" - the wrong cause and the wrong advice. On a band that the blend never
buries, each radius that the oracle clears already stands at or above the
touch, so those programs do not change.

**The two overhang pins.** `sweep::a_radial_plunge_through_an_overhang_is_refused_by_name`
and `shift::the_guard_still_refuses_a_plunge_through_an_overhang_with_a_shift`
put one floating facet over the first flow station. On main the station
stood under the facet and the plunge through it was refused. Now the first
station rides over the facet, and the chord from it down to the next
station under the facet's edge is refused at the depth cap. The safety
outcome is the same: refused by name, nothing posted. Each pin keeps each
of its checks:

- it still fails if a path is posted;
- it still asserts "sweeps the ball", and now asserts the overhang words
  ("material stands over the flow line") in place of "plunge", and that the
  text does NOT say "use a smaller ball";
- its location stays under the facet: `8 < x < 13.5` is unchanged. The
  lateral bound goes from `|y| < 1` to `|y| < 0.5 + 1` (the facet's
  half-width plus the ball radius). The refusal now stands at the low
  station of the jump, at the edge of the facet's shadow: measured
  `y = 1.04` (sweep) and `y = 1.09` (shift), `x = 10.95`. The plunge stood
  on the station's own line at `y = 0`. The new bound still says "the
  ball reaches under the facet"; it is the one place where a pin's number
  moves, and this is why.

The new text names the cause (material over the flow line that the radial
tool cannot reach under), where the old text named only the move. The old
plunge refusal caught the overhang only because it stood over the FIRST
station. Over a station inside the pass, main accepted the station under
the overhang, and the kernel's guard judges the ball only, not the radial
shank above it. With the floor that case is refused at the jump too. (This
last point is reasoning from the code; no test shows it end to end.)

**Dropped.**

- Narrow the floor to centres that read inside the solid, by the sign of
  `(q - closest) . normal` over the nearest facets. Tried: the groove
  fixture's floor facets face the axis (the suite's meshes are open
  soups by design: "the kernel reads facets as the gouge oracle ... never
  as a wrap"), so the station under the overhang read inside and the two
  pins changed the same way. The kernel does not trust facet orientation,
  and this fix should not start to.
- Ray parity as the inside test: the open floating facet gives one crossing
  and reads inside, the same misread.
- Edit only the assertions and keep "use a smaller ball": the advice is
  false for a jump.
- A signed `prove_path`: a larger change to the guard of each Rotary Flow
  move, beyond this issue.

**Not shown.** With lead/lag tilt the floor can be conservative (a tilted
tool could reach under a shallow overhang). The latent risk of #6600 (a
whole pass buried deeper than `r + tol`) is closed where the drop's touch
exists at each station; no real part was found that shows the risk.

**Cost to change.** Low: one condition in `ball_center`, the corridor
length, and the depth-cap words (`cap_words`).

## #7794 - V2 2D Pocket: entries, approach settings, picks, pass start and blends (part 1)

**Decided.** Under DEBUGGING V2 PATHS, 2D Pocket now plans the helix pitch
and the pass start side Inside. Each other option of the issue stays
refused by name, with its reason below. This is part 1 of the issue: the
PR says `Refs #7794`, and the options that need a kernel change (a ramp or
a pre-drilled entry into the pocket recipe, the lead settings of the
finish lap, turning-point blends) are left for later parts.

| Option | V2 | Proof or reason |
|---|---|---|
| Helix pitch of the entry (`approach.helix_pitch`, `approach.helix_angle`) | planned, up to the limit | The pitch is `Approach::entry_pitch` (the angle wins over the pitch, at the helix radius r). It enters the first level, and every level with no Helix level transition. It is fitted in whole turns to the V2 drop of the level (each V2 helix starts at the top plus the air, #7786): at most the typed pitch, at least one whole turn, started exactly there. |
| Helix pitch of the level transition (`links.helix_pitch`) | planned, as above | Read only where the page shows the row "Descent helix pitch", which is with a Helix level transition, and then for each level after the first. A stored number of a hidden row neither drives a path nor refuses one, with an island too. |
| A level whose own field is 0 | the V2 law of `main` | The ramp angle of the links (3 degrees by default), also when the other field is set. A job with no shown pitch or angle is byte for byte the path that `main` plans. |
| A helix steeper than the limit | refused by name | One limit for 2D Pocket, 2D Offset, Circular and Bore (`v2_shared::steepest`): 15 degrees, or the tool maker's `max_ramp` where that is less. The angle of a typed pitch is atan(pitch / (2 pi r)). The text names the field, the angle and the most the field may hold (rounded down to 0.001). The 15 degrees are a check of the settings alone, so the stamp sees it; the maker's limit needs the tool and is read by the app adapter. A maker's limit of 0 refuses each typed pitch. |
| Pass start Auto, Inside | planned, one path | The rings of the pocket recipe grow from the helix opening out to the wall. With no island that is the order of Inside: the core first, then out. Auto already planned that order. |
| Pass start Inside with an island | refused: "does not plan the pass start side Inside with an island yet" | Inside starts at the walls of the island (`PassStart::Inside`). V2 clears a pocket with an island by circles along its centre line, from the widest place (#7791, merged after part 1 began). Before, V2 refused each start side but Auto, so no path is lost. |
| A helix pitch, a helix angle or a transition pitch with an island | refused: "does not plan a helix pitch or a helix angle for a pocket with islands yet" | The circles round an island open from a helix of their own, on the ramp angle of the links; it reads no pitch. Without the refusal the pitch of the user would be dropped without a word. Before, V2 refused each pitch, so no path is lost. With no pitch the pocket with an island plans as on `main`. |
| Pass start Outside | refused: "does not plan the pass start side Outside" | Its first ring runs at the wall. In a closed pocket of solid stock that ring cuts a slot of the full tool width, over the load limit that the rings are read against. No V2 stage proves that slot. |
| Pre-drilled entry (`approach.predrilled`) | refused by name: "does not plan a pre-drilled entry yet" | First in the #3750 entry order. The pocket recipe accepts only a helix centred on its seed (`recipe_pocket::chain::centred`, `RECIPE_ENTRY_OFF_SEED`): a hole entry needs that recipe stage to change. Before, it was refused with the other approach settings; now by its own name. |
| Plunge, Ramp and Arc entries | refused: "enters by a helix only" | #3750 order: a cleared column needs credit for earlier cuts (V2 reads the stock as solid, `7786-v2-pocket.md`); a closed pocket has no air path; a ramp of the user needs the recipe to open its rings from a ramp, not a helix; a plunge into solid stock is never planned. |
| Start and exit picks | refused (unchanged) | The old 2D Pocket seats them since #3325. The V2 rings open from their own helix, so a start pick needs the recipe stage that the pre-drilled entry waits for too: a later part. |
| Other Lead in / Lead out approach settings (helix sense, minimum radius, lead-out, extensions, overlap, entry feeds, ...) | refused (unchanged) | The finish lap's leads are fixed numbers of #7786; mapping them is a later part. |
| Turning-point blends (`blend_turns`) | refused (unchanged) | The kernel has no blend stage (only the polar blend of the spiral guide); the links between rings are proved stay-down lines. A blend needs its own proof. |

**The pins of #3752 on this issue.**
- Pin 1 (the start side changes only the order): on the round pocket, Inside
  plans the path of Auto move for move, so the same rings; Outside is
  refused. The pocket of the pin (a square with a round island) is refused
  by V2: the square's sharp corners (#7792), and Inside and Outside with an
  island. The pin as worded can run under V2 only after those.
- Pin 2 (no ramp along a pass into a dead end): each descent in the stock
  of the Inside path is a helix arc of the helix radius or a straight
  plunge into cleared stock (the finish laps); no descending line runs
  along a pass.
- Pin 3 (the #3750 entry order): the helix of the user enters each level;
  a pre-drilled entry, a plunge, a ramp and an arc are refused by name;
  nothing plunges into solid stock: a helix steeper than the limit is
  refused, and each one takes at least one whole turn of its drop.

**2D Offset (#4884) follows.** It is the rings of the 2D Pocket (`offset_v2`
has no geometry and no setting check of its own), so the same pitches and
Inside are planned there, with the same laws, and the same refusals speak in
its own name. This replaces "Start side: Auto only" of
the 2D Offset decision (#4884) for an area with no island.

**Dropped.**
- The pitch read in the helix of the islands: its helix is made smaller
  where the widest place is narrow, so the pitch and its limit need their own
  proof at that radius.
- Outside as the reversed ring order from the helix opening: the outer
  ring would be cut first after a bore at the centre, a full slot through
  solid stock, with no proof of the load.
- Planning a pre-drilled entry as a helix seeded at the hole: it would fly
  a helix where the user asked for a plunge down the hole, with no hole
  proof.
- A per-issue stamp salt: V2 output of the settings that it planned before
  does not change. A pocket with a pitch or Inside is now planned by V2,
  so the stamp of #8181 (`settings_planned`) already marks its v1 path
  Stale under V2, as for #7793 and #7796.

**Laws.**
- `machining2d::pocket_v2::entry_settings::tests::each_helix_descends_by_the_pitch_that_the_page_shows_for_its_level`
- `machining2d::pocket_v2::entry_settings::tests::limit::a_helix_over_15_degrees_is_refused_by_name`
- `machining2d::pocket_v2::entry_settings::tests::limit::the_limit_of_the_tool_maker_is_said_with_the_most_it_allows`
- `machining2d::pocket_v2::entry_settings::tests::limit::a_hidden_transition_pitch_does_not_count`
- `machining2d::pocket_v2::entry_settings::tests::limit::a_thin_last_level_is_planned_at_the_typed_pitch`
- `machining2d::pocket_v2::entry_settings::tests::limit::a_grid_of_jobs_on_a_helix_of_0_2_keeps_the_limits`
- `machining2d::pocket_v2::entry_settings::tests::limit::a_grid_of_jobs_on_a_helix_of_0_9_keeps_the_limits`
- `machining2d::pocket_v2::entry_settings::tests::limit::a_grid_of_jobs_on_a_helix_of_1_5_keeps_the_limits`
- `machining2d::pocket_v2::entry_settings::tests::limit::a_grid_of_jobs_on_a_helix_of_4_5_keeps_the_limits`
- `machining2d::pocket_v2::entry_settings::tests::the_fitted_pitch_gives_the_kernel_whole_turns_from_the_top_plus_the_air`
- `machining2d::pocket_v2::entry_settings::tests::a_pre_drilled_entry_and_each_other_approach_setting_are_refused_by_name`
- `machining2d::pocket_v2::entry_settings::tests::a_pitch_or_an_angle_with_an_island_is_refused_by_name`
- `view_prefs::planner_compare::pocket::entry::v2_pocket_plans_the_inside_start_side_as_auto_and_refuses_outside_by_name`
- `view_prefs::planner_compare::pocket::entry::v2_pocket_helix_descends_by_the_typed_pitch_of_each_level`
- `view_prefs::planner_compare::pocket::entry::v2_refuses_a_helix_over_the_limit_by_name`
- `view_prefs::planner_compare::pocket::entry::v2_pocket_enters_by_the_entry_order_or_refuses_by_name`
- `view_prefs::planner_compare::pocket::entry::v2_with_an_island_refuses_inside_and_each_pitch_by_name`
- `view_prefs::planner_compare::pocket::offset::v2_offset_plans_inside_and_the_helix_pitch_as_the_pocket`

**Mutations.** Each one turned a law red and was put back: the limit check
removed; a hidden transition pitch counted; a field at 0 read as 2 r a turn;
whole turns rounded down; the tool maker's limit not passed by the app.

**Replaced: the old planner's cap of a steep pitch (#8786).** An earlier
head capped the typed pitch as the old planner caps it (one whole turn of
its own drop), then fitted that cap to the V2 drop. It is gone, because it
was no upper limit of the angle (a 10 mm level at 89 degrees went down at
48, a radius of 0.05 mm at 70), it read the transition's pitch while its row
was hidden, it took 2 r a turn for a field at 0 (17.7 degrees) where `main`
takes the ramp angle, and on a last level of 0.01 mm it asked for more half
turns than the kernel takes. V2 no longer follows the old planner's pitch.
With the limit, one fit of the typed pitch is enough:

    fitted = d / max(1, ceil(d / pitch))   d: (top - level) + air

fitted is raised by 1e-12 of itself, so that the kernel's half-turns,
rounded up, come out at exactly twice the turns and not one more. The kernel
takes 2048 half turns, so a typed pitch under 1/1024 of a level's drop is
refused by the kernel's own text; `main` refuses every typed pitch.

**Not bound by the limit.** The ramp angle of the links drives a level with
no pitch of its own as on `main`, whatever it is set to and whatever the tool
maker states.

**With the bound of #8896** (`8896-v2-helix-clearance.md`: no helix starts
above the clearance plane, and a lowered one is said in a note). Each level
first asks for its own angle, then `under_clearance` reads it. A pitch is
already fitted to start exactly at the top plus the air, which is never above
the plane, so only levels on the ramp angle of the links are lowered. The
note compares each level with the angle that this level asked
(`helix_start::flattest`), not with one angle for the pocket: a pitch flatter
than the ramp angle is not a lowered helix.

**Air time of a fine pitch.** Each V2 level's helix descends from the top
plus the air through each level already cleared (#7786), at the fitted
pitch: a fine pitch adds plunge-feed time in air. It follows the #7786
design, and is left as it is.

**Cost to change later.** Low: one module (`pocket_v2_entry.rs`), one
function of the app adapter (`pass_start_refusal`) and one call there for the
tool maker's limit.

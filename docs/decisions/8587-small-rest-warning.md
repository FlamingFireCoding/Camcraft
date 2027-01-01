## #8587 - a small grip that remains gives a warning that names its length

**Decided.**

- A grip of at most `SMALL_GRIP` (1.0 mm) that is still in the stock gives one
  warning, `Level::Unchecked`, kind `fixture_grip_small`. It names the length.
  It does not hold the post. The three probes of the issue (0.5 mm in the jaws
  of a chuck, 0.05 mm between the jaws of a vise, 0.8 mm of a block under the
  stock) each get their word.
- **A length is read from the material at the steel**, in the frame of the jaw
  or of the top, never from the outermost faces of the section. A gap or a
  groove is no hold. The pieces of one contact are summed.
- **From the real edges, not from a lattice** (pre-reads of #9489, comments
  8210650673 and 8214851773). An uncut stock has its own surface. The facets
  of it are clipped to the box where the steel meets it
  (`crates/app/src/held_stock_near.rs`). Between two neighbour corners nothing
  begins and nothing ends, so one read at the middle stands for the whole
  length. A contact has no least width, and its place on the jaw changes
  nothing. The rows of the pre-read (a stem of 0.20 mm at x 0.02, a leg of
  0.20 mm at x 10.02, a comb moved by 0.125 mm) and a rib of 0.025 mm each say
  their own length.
- **A length that cannot be read is said too.** A vise, a chuck or a top that
  touches the stock, and no length found: the warning says that the length is
  not known. It names no number. The limits below name what is still silent.
- **Each jaw is read at its own face.** The worst jaw speaks. A wide body
  between the jaws, or at the other jaw, holds nothing at this one.
- **A top** says the smaller of its two directions; of the feet of one top the
  best one counts. Where another top at the same height carries more than the
  limit, the small one says nothing. Where a holder holds the part, no top
  says it.
- **A chuck** says its worst jaw. A jaw has what stands at it anywhere over its
  width, so a narrow keyway takes nothing from it.
- **The line of a round side is no small grip.** The width that a film of it
  has is a number of the film: an upright bar of 6 mm said `only 0.914 mm`. A
  contact is such a line when it draws back from the steel over most of its
  width, a round of 1.0 mm fits in the stock there, and no wide body stands
  close behind it. A thin round leg (0.25, 0.6, 0.9 mm) and a flat with bevelled
  corners are no such line and say their length. A
  lying bar on a top says that it touches in a line (#8305), and not both
  words; at a setup's own stock, where the line word is not said, the small
  grip is.
- **A block at an angle** that the jaws hold by its corners is no small rest
  either. It has its own answer ("a jaw meets an edge of the stock and no flat
  face"), and the seat check stays as it was for it. Only the corner of a wide
  body counts: a straight wedge of a right angle or more, 1 mm deep.
- The small grip is said also where the user's word confirms a hang.
- **It is one more word and takes no other word away** (pre-read of #9489,
  comment 8269104278). An own stock that is read to a grid cell (a model in two
  pieces) is judged a second time at 0.02 mm, and a gap found there is said
  unless the fixture has a finding already. The small grip does not count as
  one: the vise says its gap of 0.500 mm, as on `main`, and its small grip. All
  other kinds count as before. To let only a hold count was dropped: a spare
  vise, which has a note, would then get a gap of its own.
- `SeatFixture` on a fixture with a small grip only answers as on `main`: it
  "stands at its stock already". The seat is known; the grip is small.
- **No piece counts twice.** On a cut stock, the way back from a contact stops
  at the piece before it. Two ribs of 0.459 and 0.400 mm with 0.004 mm of air
  were read as 1.322 mm and had no word. Air under 0.01 mm can still be read as
  stock (0.863 in place of 0.859 mm).
- **Together with the spare pair of #9536** (`main` with #9731). The two rules
  meet in one place, `judge` in `seat_check_vise.rs`. The pair that carries
  gives the height of the seat, and the grip is read at that height. A higher
  spare pair was a false hold; with a small grip beside it the post now goes on,
  and the word on the small grip is there. A pair that reaches only 0.5 mm under
  the stock is not spare: it holds the post by its height, also where the grip in
  the jaws is small. A spare pair off its floor is held, and a gap of an own stock
  that is read to a cell keeps its word. `grip_and_spare.rs` pins the four. The
  merge takes no other warning or refusal of `main` away: the rules that wait for
  a finding (`stray_jaw`, `real_bed`, `beside`) ask for a hold, and a small grip
  is none.
- **An empty range has no contact**, also one whose end is no number: the length
  is then "not known". The insert of a fixture refuses a nest that misses its
  jaw, so no job is known that gives such a range.
- The limit is one absolute number for all fixtures. A stop that keeps 1.5 mm
  of its block stays silent.

**Limits, named.**

- **A stock that an operation cut** has no list of edges. There a lattice of
  0.25 mm, then of 0.03125 mm, looks for the contact, and each end is read
  exactly. What it finds is there. A contact under 0.03125 mm can be stepped
  over: when nothing else is found, the warning says that the length is not
  known; beside a wider contact it is left out of the sum. The film law of the
  carried stock drops a sliver under one cell before this check sees it, and
  the vise then holds the post ("holds nothing"). A block under such a sliver
  is not seen under the part at all, and nothing is said: this silence was
  there before, and it is a row of #9505.
- **An open model stock** (a facet is missing) has no inside. Its surface at
  the steel is read. More than the limit is silent; less is "not known".
- **A wide keyway at a jaw** (4 mm at a 20 mm bar) leaves that jaw no steel to
  touch, and the post is held as before ("a jaw stands 0.201 mm off the
  stock"). A real jaw can hold at the two shoulders.
- **A steel plate thinner than 1.0 mm on its edge** says its own thickness.
  That is all that the stock stands on. Kept.
- A contact on a top is read once along and once across. A tube corner or a
  bar at 45 degrees over the whole foot reads as wide. The height of the stock
  in the jaws, plain soft jaws and the blocks of a mod vise have no such
  warning. These are in #9505.

**Dropped.**

- A finer lattice: it moves the failure to narrower contacts.
- A relative limit (a share of the jaw width): one share would flag a sound
  chuck grip or miss a sliver in a vise.
- A larger limit (2 mm): it would speak over the stop of 1.5 mm.
- `Level::Hold`: the issue asks for a warning, and a hold would change the post
  of setups that run today.
- The rule that each chord is silent: it silenced a thin round leg too.

**Cost to change later.** Small. The limit, the texts and the rules are in
`crates/app/src/seat_check_grip.rs`, with one call for each kind of holder.

## #3646 - Multi-seat cutters: the last two items (file format, holder collision)

**What was decided.**
- The project-file item is done on `main`. No code change is made for it.
  The rows `milling` (cutter body facts) and `running` (the insert's tool
  material and cutting rows) are written and read by
  `crates/app/src/project/component_wire.rs` (`MillingDto`, `RunningDto`,
  `component_to_dto`, `component_from_dto`). The test
  `multi_seat_rows_and_insert_running_data_save_and_reopen_identically`
  pins the round trip and a byte-stable save. The test
  `a_cutter_fact_on_the_wrong_row_or_an_unknown_key_refuses_the_file` pins
  the refusals. The component library (#3645) refuses rows with these
  fields by design: only the project file keeps them.
- The holder collision item gets one operation-level test in the existing
  `tool_library_holders/multi_seat.rs` suite. A fixture post stands beside
  the path of the assembled Ø50 face mill, in the height of the widest band
  of its judged holder profile. Inside the reach of that band, the
  operation gets a `FixtureHit` on the holder and the verification gate
  names the operation and the holder, so the post is blocked. The same post
  3 mm past the widest band is clear.

**Why.** The test reads the band from the profile that the assembly gave
the tool, not from fixed numbers. Thus it pins that the fixture laws sweep
the assembled holder and body of a multi-seat cutter, and it stays correct
if the fixture data of the test changes.

**Dropped.** A new top-level test binary (AGENTS.md "New tests join a
directory suite"). A test in `tool_body.rs`, which is over 400 lines.

**Cost to change.** One test function and one helper.

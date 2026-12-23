## #8351 - Turning rides cut the way the insert leads

**Decided.** Profile Rough, Profile Finish, Multi-Pass, Chamfer, Taper
and Bore read the tool's lathe orientation and cut the way its nose
leads. An orientation that presents the -Z contact (2, 3, and the codes
that present both Z sides: 6, 7, 8, 9) cuts toward the chuck; one that
presents only +Z (1, 4, 5) cuts away from it, the old walk. The default
insert (2) and the default boring bar (3) now cut toward the chuck.

- Toward the chuck, where the part ends at the window's top, the nose
  rapids to a station in front of the bar's free end (the bar's end, or
  the part's when no bar runs past it, plus the nose radius and the
  tolerance), comes down in free air to the first ride radius, and feeds
  along that radius onto the ride. Past the part's end there is no part
  to gouge. Where the part runs on past the window's top, the lead is
  radial at the plunge feed: the time reverse of the #229 exit. The ride
  leaves the window's bottom radially at the plunge feed: the time
  reverse of the old plunge.
- A bore toward the chuck rapids down the axis to the window's top only,
  leads out onto the wall at the plunge feed, descends, comes off the
  wall at the bottom by a radial rapid (as the old ride did at the top),
  and retracts along the axis. The radial rapid keeps the bore's exit
  pick working: it needs a feed followed by a radial rapid.
- The post reads the path itself: a feed that runs along Z and does not
  move off the material (outward on an OD ride, toward the axis in a
  bore) leads with that Z side, and a lead the orientation cannot
  present is refused by name with the orientations that fit. A feed in
  air is not read: outside, at or beyond the setup stock's swept radius
  plus the nose radius (the rapids' radius where it is less, or where
  the setup states no stock); in a bore, on the centred bar's route. So
  the air feeds of start and exit picks above the bar post as on main.
  Facing keeps its own contacts. Known holes of the lead check, none a
  loss against main (which has no lead check): a feed that moves
  outward is exempt as a lift-off, so a +Z cut up a cone that grows
  toward the free end is not read; and a path with no rapid reads every
  feed as air.
- A ride toward the chuck answers for the exit it no longer makes. The
  old walk left each rung radially at the window's top, and where the
  bar does not run on past that top (`Exit::Rapid`) that move is a
  rapid: the rapid law convicts it (`RapidInStock`) when uncut stock
  stands there, as for a finish posted ahead of its rough (#159) or a
  one-pass ride over a raw bar. The ride toward the chuck has no move
  that crosses that ring at rapid, so a law in the app's turning rapids
  (`judge_lost_exits`) judges a move that is not in the program: for
  each rung, the radial segment from the ride's top point out to the
  rapids radius at the same station. It uses the same test as every
  turned rapid, against the stock less the program ahead and less this
  path's own cuts up to the end of that rung, which is the state in
  which the old walk judged its exit. The cuts are the same as the old
  walk's: a rung's radial lead is left out (the old walk had no such
  feed), and a front entry feed is kept, as it runs in air in front of
  the bar's end. It counts only where the old walk's exit was a rapid
  (`Exit::inside`, read from the same setup stock), and it skips the
  last rung when an exit pick is set, because the pick replaces that
  exit on the old walk. A conviction is `RapidInStock` on the rapid that
  brings the nose to that rung, so the post refuses in the same words
  as on main ("rapid move N travels through stock"). The old walk's
  first approach is lost the same way: it rapids from the opening point
  down the rapids radius to the first rung's bottom before any cut,
  which convicts it where that radius stands inside a bar no wider than
  the part. The ride toward the chuck stops that rapid in front of the
  bar, so the law judges that segment too, with none of the path's own
  cuts, as move 0 (the old walk's number for it), unless a start pick
  replaces it. The old walk's later approaches run along the rapids
  radius over rungs already cut, and the real rapids back to the next
  rung's entry retrace them. The program does not change; only the
  verdict. This refuses some programs whose own moves are clear (the
  ride toward the chuck never makes those rapids); that is main's
  decision kept, not a new one. Why: putting the old exit rapid back in
  front of each rung convicts every roughing rung (the band below the
  previous rung is still uncut when the entry is judged), and leaving
  it out loses the #159 refusal for every default OD tool. This law
  keeps parity with main's `RapidInStock`: a parity probe over the
  lathe catalog and the app test fixtures found no case that main
  refuses and the head posts.
- The generation stamp gets a byte only for a ride cut toward the chuck.
  Each ride stored before this change was cut away from the chuck, so a
  stored ride of a tool that leads with -Z (the defaults) reads stale
  and a Generate all regenerates it; a stored ride of a tool that leads
  with +Z keeps its stamp, and its path is still right. An orientation
  edit that flips the way marks the ride stale; one that keeps it (2 to
  6) does not, as #630 pinned.

**Why.** The issue's numbers: orientation 2 rode 480 mm toward the free
end and 0 mm toward the chuck, with the trailing side of the insert.
Machine-tool practice starts a turning pass in front of the free end and
feeds toward the chuck; the orientation chart says which side leads.

**Considered and dropped.**
- A byte only for the way away from the chuck, so that no stored stamp
  moves. A stored ride of the old walk would then read current: Generate
  all would skip it, and only the post's lead check would refuse it. The
  stale state is the true one, and the four committed turning examples
  are rebuilt here anyway.
- A field on each kernel's params struct. It touches 80 test literals
  for no reader; the kernels take the way through `*_way` functions, and
  the old entry points keep the walk away from the chuck.
- Judging the lead in the verifier. The post is where the orientation is
  checked today (#630); the lead check sits next to it.

**Open.** A lead-in at the window's top where the part runs on past it,
and a ride whose bar runs past the window's top on the old walk, still
move radially through bar beside the nose (#229).

With the default insert and the default boring bar, some picks that main
accepts are now refused by name when the operation is generated: an
exit past the free end ("runs along the surface that the pass cut"), an
exit in front of the face such as (Z 5, r 10) ("crosses the part or its
stock to leave"), and the bore picks of the `final_picks` cases ("must
align with the bore ride" / "outside the centred axial approach"). These
are visible refusals, not losses. A stored project with such a pick on a
default-insert ride reads stale (the stamp byte), and Generate all then
fails on it by name; the user moves or clears the pick, or sets an
orientation that cuts away from the chuck.

**Cost to change.** The way is one enum (`turning::CutWay`) chosen in one
function (`posting::nose::cut_way`); the lead check is one function
(`posting::nose::checked_lead`).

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

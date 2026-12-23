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
  present is refused by name with the orientations that fit. Facing
  keeps its own contacts.
- The generation stamp gets a byte only for a ride cut away from the
  chuck. An orientation edit that flips the way marks the ride stale;
  one that keeps it (2 to 6) does not, as #630 pinned. No stored stamp
  of the default way moves.

**Why.** The issue's numbers: orientation 2 rode 480 mm toward the free
end and 0 mm toward the chuck, with the trailing side of the insert.
Machine-tool practice starts a turning pass in front of the free end and
feeds toward the chuck; the orientation chart says which side leads.

**Considered and dropped.**
- Marking every stored default-way ride stale (a byte for "toward the
  chuck"). It would churn every stored lathe stamp. A stored ride of the
  old walk is refused at the post by the lead check, with "generate the
  operation again", so no wrong-way program posts either way.
- A field on each kernel's params struct. It touches 80 test literals
  for no reader; the kernels take the way through `*_way` functions, and
  the old entry points keep the walk away from the chuck.
- Judging the lead in the verifier. The post is where the orientation is
  checked today (#630); the lead check sits next to it.

**Open.** A lead-in at the window's top where the part runs on past it,
and a ride whose bar runs past the window's top on the old walk, still
move radially through bar beside the nose (#229). A start or exit pick
that feeds along Z toward the side the tool does not lead, without
lifting off, is refused by the lead check.

**Cost to change.** The way is one enum (`turning::CutWay`) chosen in one
function (`posting::nose::cut_way`); the lead check is one function
(`posting::nose::checked_lead`).

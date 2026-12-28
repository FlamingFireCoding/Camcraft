## #9391 - Thread: the arcs into and out of the thread have a feed of their own

**What was decided.** The stated feed of a Thread is the feed of the tooth in
the wall. That holds on the arcs in and out now, as it did on the helix. The
planner programs the tool centre on such an arc at a share of the stated feed:

| Feature | Radius of the arc | Tooth from the middle of the arc | Share |
|---|---|---|---|
| Boss | `r`, the radius of the mill | `2 r` | 0.5 |
| Hole | `rho / 2`, half the centre circle | `rho / 2 + r` | `rho / (rho + 2 r)` |

**Why.** The arcs had the feed of the helix. On a boss that is more than the
stated feed, because the centre rides the larger circle there. On the arc the
tool bends the other way, and the tooth goes two times as fast as the centre.
An M8 boss with a 6 mm mill moved the tooth at 3.9 times the stated feed, in
the full depth of the pass. In a small hole it was 1.8 times.

**The whole arc has one feed.** The share is the same at each point of the arc,
also where the tooth is not in the wall yet. A faster start of the arc needs
one more block for a short distance.

**Dropped.**

- A limit at the stated feed for the centre: the tooth on a boss still goes two
  times as fast.
- A refusal or a note: the right feed is known, so the program can have it.
- The feed of the helix is not changed. It is right for the tooth at the wall.

**Saved projects.** Each Thread takes a new scoped salt in its stamp
(`stamp_9391.rs`). Its saved path reads Stale one time and does not post until
it is generated again. The example `2d/hole-work` is built again: its arcs in
and out of the M8 thread are slower, and no position moved.

**V2.** The V2 Thread of #8937 has the same shares in its own `passes`.

**Cost to change later.** Low: one line in `thread_mill.rs`
(`HolePlan::of`). A change of the share needs a new salt and new goldens.

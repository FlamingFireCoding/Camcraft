# The setup probe goes over all the stock that stands (#8908)

**Decision.** The clearance of the probe of "Probe work offset" is 25 over the
highest stock that stands in its setup. Before, it was 25 over the own block of the
setup, or over the stock at the probe point. Higher stock can stand beside both.
The posted program goes down to that clearance where the setup before it ended, and
then across at that height. So both rapids could be in the stock.

`setup_probe_aim.rs` takes the highest of these:

- the own block, as before;
- the grid of the program simulation (`rest/standing.rs`), all of it;
- the grid of the carried stock, all of it and not only its middle;
- a block that stands round a model. A clip to a stock from a model leaves the model
  as what stands (#8911), so the block round it is in no grid. It is read uncut.

**The post states that height too.** Each post goes down to the `ClearancePlane` of
the section, and across at it. That plane was from the heights of the operation and
not from the path, so the path alone changed nothing in the first rapid: it stayed at
Z45 in a stock of 50. It also stayed at a low clearance of the user, where the path was
raised before this change. `posted_heights` (`commands/setup_probe.rs`) states the start
of the path of the setup probe. Each other operation has the heights that it had.

The touch point, and so the height that the work offset gets, does not change.

**No new refusal.** The heights are known in each of these cases, so the probe goes
higher. A stock that can not be read had its refusal before.

**Stamp.** A path from before this change can have its clearance in the stock. So such
a probe reads Stale one time, and the post is held until it is generated again:

- in a setup with a block of its own: when a block on the way is higher than it;
- on a carried stock: when a cut or a clip stands before it. A status query does not
  simulate, so it can not know if the middle is the highest point.

Each other probe keeps its stamp. The block round a model is in the stamp too.

**Dropped.**
- To take the highest block of all setups: blocks that are off the machine would
  raise the probe.
- To refuse the probe beside higher stock: a safe path is known.

**Not in this change.**
- The heights page shows the clearance that the operation has, not the raised one.
- An empty setup before the first operation of the program. The simulation starts
  after it, so its block is not on the machine for the simulation, the rest or the
  probe.
- Each other operation in a setup with a small block of its own. Its clearance is
  from that block, and it can post a rapid in the stock beside it (measured in the
  issue with a Drill). A probe that a user made is one of them.
- The body of the probe on its way down to the touch, against the stock beside it.

**Cost to change later.** Small: one function and one line of the stamp.

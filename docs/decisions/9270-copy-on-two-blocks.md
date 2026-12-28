## #9270 - A copy between two blocks is read against the two of them

**Decided:** A copy of a pattern folder that stands on the plate of the first place also meets each block beside that plate. Past the edge of the plate, the columns that such a block fills are kept. The other columns past the edge stay air.

- A block stands at each place that is at least as far away as the stock is wide along one axis. That is the rule of #9212, and it does not change here.
- After an earlier setup that cut the stock, the uncut width proves nothing (#9319). Then each place that is not proved to be on the part of the first one shows a block (`rest::one_part`). Such a part can stand where the first one was cut away. So what the earlier setup cut beside a copy does not count for that copy.
- The places are the enabled copies of the folder, and the copies of each operation ahead that is in the program with a path (`rest/others.rs`). So a Slot with a copy 3 shows its block to a Drill that has copies 1 and 2 only.
- That is more than the operations that get credit for a cut. A T-slot cutter gets none (`rest/credit.rs`), and an operation with copy 1 off gets none here (#9101). Their blocks stand all the same. What they cut still counts as standing. The first form of this change left them out, and a [pre-read](https://github.com/NeoTech/Camcraft/pull/9284#issuecomment-8110128101) found it.
- What an operation ahead cuts in that block is counted, because its path is already read at each of its places. So a slot at each copy still clears each copy, and the job posts as before.
- The height that a Face proves for the whole part that a copy sees (`PriorPlan::proved`) must now cover the box round the plate and the blocks beside it. A Face over the first block only does not lower the second one.
- The stamp of a member with such copies now has the places of each operation ahead of a different folder, also of one that cuts all the copies in the same way: that one can have a place more, with a block. The mark of the stamp is new. A path that was saved with the reading of #9212 is out of date, and the post holds the job until it is generated again.
- When one copy only is not cut as the first one, the refusal has its number ("copy 2 of pattern folder ..."). With more such copies it says "one of the N copies", as before.

**Why:** the Prime Directive. The drill went at rapid into the second block, 18 mm under its top, and the program posted.

**Considered and dropped:**

- To read a copy between two blocks as one with a block of its own. That is three lines less, but it holds a clear hop through the air between two blocks that do not touch.
- To use one plate only when each copy of the folder stands on it. It has the same fault for the copies near the first place, where past the edge of the plate there is air. It also does not see a block that only a different folder shows.

**Limits:**

- Each place that is far from the first one counts as one with a block, also when two of them are nearer to each other than one block (#9271 has the low hop of that case). This can hold a job that is clear.
- An operation of the same folder is counted at the copy itself, and not in the block of another copy. This can hold a job that is clear.
- A block that only an operation later in the program shows is not known.
- This is the stock inside the edge of the first block. A path that goes past that edge is read by `operation/rapid_stack.rs` and `operation/rapid_copies.rs`, which know the blocks of the own copies only. A block that only a different folder shows is not known there, and such a job posts. It has an issue of its own.

**Cost to change later:** one module (`rest::plate`) and one part of the stamp. No stored field and no file format changes.

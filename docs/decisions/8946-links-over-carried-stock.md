## #8946 - The links of the 2D Pocket family cross over carried stock

**What was decided.**
- The hop plane of a 2D ladder (`Motion::hop_z`) is raised over carried stock when the ladder is made (`Motion::over_carried`): stock top plus plunge height, never over the clearance plane, never under the retract plane. This is the rule that #8810 made for some traverses (`motion_hop`), now for each pass link and level link of 2D Pocket, 2D Offset, 2D Adaptive (Spiral), Rest and Circular. The hops of the Trochoidal method use the same rule.
- A dive's rapid stops at the plunge height over the carried stock. It was held under the retract plane, so it stopped on the stock itself. The same holds for the ring-to-ring dive of a 2D Contour.
- A Circular with a Ramp entry starts its ramp 0.1 mm over the stock (#1807). Its links clear the stock by the user's own plunge height.
- A pass start in material plans its entry from the raised plane. Where that entry does not fit, but the one from the retract plane does, and its start is over a column that the path already cut, the tool feeds down that column and makes the asked entry (`push_restart`).
- The application asks for the carried top also where a traverse crosses under it (`carry_need_linked`). Before, only a dive that rapids into the stock asked, so a plunge height of zero hid the stock from the generator.
- A scoped #3704 salt (`stamp_8946`) covers 2D Pocket, 2D Adaptive, 2D Offset, Circular, and a 2D Contour with an Auto feed start and a plunge height over zero - only where the highest material that the setup can have is over the operation's retract plane. All other operations keep their stamp.

**Why.**
- Stock that an earlier operation left can stand over the retract plane. A link at the retract plane then crosses that stock by a rapid.
- The plane is raised in one place, so a link, the drop after it and the fed retract all read the same height.
- With no stock over the retract plane, no path changes.

**What was considered and dropped.**
- To send each such link to the clearance plane: dropped, because it makes long air moves where the stock stands only a little over the retract plane.
- To keep the entry from the retract plane in every case: dropped. Where its start is over uncut stock, the tool must get down to it through that stock, by a rapid or by an axial dive that the user did not ask for. The operation then takes the named stand-in or the refusal by name that it takes when the user sets the retract plane over the stock by hand.
- To salt every operation of these kinds: dropped, because most have no stock over the retract plane and would be Stale for nothing.

- To read the carried top outside the operation's region too (a link over the gap of a U crosses stock that is not in the pocket): not done here. The post holds such a program, as before. The wider read would also change programs that post now.

**Cost to change later.**
- Small. The plane is in `start_plane.rs`; the callers are `axial_entry.rs`, `adaptive_troch.rs` and `contour_ring_link.rs`. A new kind that gets a carried top must also be added to `stamp_8946`.

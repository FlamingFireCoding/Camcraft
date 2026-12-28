## #9743 - Jaws that touch the stock on two edges only hold the post

**Decided:** The seat check reads where along the jaws the stock touches each jaw, within its own contact of 0.02 mm. To turn the stock, the far end of one contact is pressed against the near end of the other. The distance between these ends is the lever. The stock is held when a turn each way has a lever of 0.2 mm or more. If not, the vise is a hold ("the jaws have no flat face of the stock, only two edges ..."), and `seat_fixture` refuses by name. The word that a part hangs, or that a person looked at the machine, does not cover it. The rule is the same for the plain jaws, plain soft jaws, a vise on parallels, a stock that a setup takes over, and a vise beside the stock that the seat would bring to it.

**Why:** The check compared only the width between the outermost points with the opening. Two corners of a turned block have that width too. The hold after a turn was only "a jaw stands in the stock", so the seat closed the jaws on the corners and the hold was gone.

- The contact decides, not an angle. A true round touches on two lines that are opposite each other, and has a lever of 0.9 mm at 10 mm diameter. A flat face over a point is held too, because a turn opens the jaws.
- A block of 100 mm along the jaws is held from about 0.023 degrees: there it is 0.04 mm out of square, two times the contact. A shorter block is held from a larger angle. This is the measure that the check has for each other gap.
- A round from a mesh has flats, and its two contacts can miss each other. It is a round when the contacts are opposite within a friction of 0.16, and the stock falls away on both sides as slowly as a round with 20 flats or more. The edges of a hexagon and an octagon bar do not.

**The stock of the shape Box in the issue:** `turn_part` does not turn such a stock. It stays square to the setup and becomes larger round the turned part (#561): 100 x 60 mm becomes 115.972 x 108.100 mm at 37 degrees. The jaws then have flat faces of the stock of the document, and the program faces the larger block. This job stays accepted. The fault of the issue is there with a stock from a model, which turns with its part, with the same openings (108.100, 68.487 and 60.870 mm).

**Considered and dropped:**

- A limit on the angle of the turn: a round can have each angle, and a hexagon bar has a flat at each 60 degrees.
- A refusal in `seat_fixture` only: the same state comes from a vise that is moved by hand, and from a saved project.
- A least width of the contact: 0.5 degrees on a block gives 2.3 mm, more than a round of 60 mm has.
- A hold on a Box stock whose part is turned by an odd angle: its faces are flat in the document, so the contact rule has nothing to say there.

**Not covered:** the nest of a soft jaw, a stock that is tipped about the length of the jaws, a pair of mod vise blocks on a plate, and a chuck.

**Cost to change later:** The rule is one file, `seat_check_contact.rs`, with four numbers. No stored field and no project format changes.

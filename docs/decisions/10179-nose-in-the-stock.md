## #10179 - the spindle nose against the stock while the tool cuts

**What was decided**

- **A new live law**, `operation::nose_in_stock`, reads the spindle nose against the stock on
  each move of an upright operation, the rapids included. The nose is the one of #10026: a
  cylinder with the stated size of the spindle body, on the top of the assembly
  (`verify::way_out`). What it meets holds the post as `Warning::NoseInStock`.
- **The stock is the one that stands.** It is the stock after the cuts ahead in the program
  that posts (`rest::posted_plan`), with the stock of an earlier setup in the same hold
  (`rest::standing_stock`). The own cuts of the operation go out of it move by move
  (`verify::Nose::read`), because a path that clears a wide floor makes room for its nose.
- **A hit is sure, and a clear read is sure.** A column whose centre is under the nose is a
  hit. A column that only its cell reaches is near, and then the cell is halved, up to three
  times or to 0.1 mm. Where the nose is still near, the post is held with its own words.
- **The text gives a length that is enough.** The depth is the largest one on the path,
  rounded up. A tool that is longer by it posts.
- **What is not read is named** in `not_judged` and in the collision row of the Checks tab,
  by its reason and its operations: no stated nose, a stated nose with a wider head over it,
  a tool that leans or a part that turns, a mill-turn, a stock ahead that cannot be read, a
  copy of a pattern folder. The line is there only when the top of the assembly goes under
  the top of the stock. It holds no post.
- **A leaning tool with a body of no stated width** (no stated nose, or a wider head over a
  stated one) is named as long as some width can reach the stock: when a corner of the stock is
  past the plane of the face of that body (`verify::Nose::any_width_leans_into`). The middle of the face
  over the stock is no proof, because the low side of a leaning face is lower. For an upright
  tool this is the same rule as "the face goes under the top of the stock".
- **A stock from the setup before that cannot be read** is named here too. The carry law holds
  that post with its own text.
- **Live, not kept with the path.** A saved job is read when it is opened, and no stamp or
  program changes.

**Why.** A 70 mm tool in a channel 60 mm wide and 92 mm deep took a nose of 90 mm 22 mm into
the two walls, and the job posted with no finding.

**Second places.** A closed pocket and a drilled hole go through the same read and are held.
A 3+2 cut and a continuous 4 or 5 axis cut do not: the height field has one direction, and a
nose that leans in it needs the solid of the stock after the cuts. They are named, not read.

**Considered and dropped**

- To hold each job that cannot be read. It holds right jobs on each machine that states no
  spindle body.
- A usual nose size for a machine that states none. No law assumes one (#5775).
- The nose as one more part of the shank and holder laws. They run when the path is made and
  are kept with it, so a machine that is changed later would not be read. They also read the
  shank in the kerf of the tool, which is not the question for the nose.
- To hold for the copies of a pattern folder. The grid that is read there is the highest
  stock of all copies, so it can clear a copy but cannot convict one.

**Limits**

- A fin that is thinner than a cell and stands between the centres of the cells is not seen.
  A clear read counts at once only where the grid that keeps each cell which is cut in part
  is clear too (`simulate_sure`). Else it is read again with a cell of a quarter of the size:
  1/32 of the radius of the tool (0.16 mm for a tool of 10 mm), and not under 1/1023 of the
  length of the stock. A fin that is thinner than that cell can stay unseen.
- A gap at the side of the nose that is smaller than about 0.7 of the finest cell holds the
  post. On stock over 100 mm the finest cell is 1/1023 of its length.
- The part is not read on its own. A part that stands out of its stock is not seen here.
- Above the stated body nothing is known, except where the machine says that it states the
  nose only.
- The first rapid of an operation is read at its end: where it comes from is not known.
- The columns that the cutter itself is over on a feed are left to the laws of the shank.

**Cost to change later:** low. One module in `sim`, one in `app`, one kind of finding.

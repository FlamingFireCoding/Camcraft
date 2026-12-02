## #4500 - the simulation turns the tilt chain's joint angles

**What was decided.** The joint solve is ONE shared function,
`cl::tilt_chain::Chain::solve` (moved verbatim out of
`post::machine::tilt_solve`, where #4417 had it; `lattice_angle` moved
with it and `post::post::cnc::lattice_angle` now delegates). The module
sits next to the pose law it solves for, so the post's prelude
(`chainAngles`), the machine travel check (`post::machine::tilt_chain`,
now a facade over the cl type: `of_machine`, `joint_angles`,
`JointTrack`, `path_joints` - every public path and the host call
unchanged) and the simulation call the same solve on the same held
state.

The replay (`sim::script`) feeds each move's walk letters (`step.to`,
the #5013 one walk) into that solve, alongside the strokes it already
reads, and turns the RESULT:

- the rotary leg time divides the joint change (`move_legs`'s word
  delta), never the letter change;
- each `Seg` carries `rot`, the joint words it starts and ends with
  (the pose letters stay in `abc`, so the tool axis law reads the
  commanded pose exactly as before), and `Frame::rot` interpolates
  them on the rotary clock;
- the transport readout states the frame's joint words where a chain
  solved them, and keeps the stage-G letter reading everywhere else.

**The degenerate law.** A machine without an A/B pair, a machine whose
rotaries state no nest (the solve refuses), and every pose whose
letters ARE the joint angles (a B-carrying letters nest, a one-turn
pose, the upright return) keep the letters bit for bit: the timeline,
the totals and the readout string are the stage-G law, unchanged.
`Traverse::from_machine` reads the chain from the same mirror rotaries
the strokes ride in (`kinematics.static.rotaries`; `cl::tilt_chain`'s
`tilting` now accepts the mirror's `letter` key next to the script's
`name`). A raw `.mch` tree, whose rotaries the mirror does not restate,
keeps the letters - the app feeds the sim the mirror, as
`posting::machine_value` always has.

**Why.** The post and the travel check turn and judge the joint angles
the chain solve gives (#4499); the replay turned the letters, so its
time estimate and its rotary readout showed a motion the machine does
not make on a tilt-head where A carries B. One solve, shared, is the
same rule the branch law took (#5013): the words the post writes, the
words the check judges and the words the replay turns are one choice.

**What was considered and dropped.** A `sim -> post` dependency
(calling `post::machine::tilt_chain` straight from the sim) was dropped:
it would add a crate edge between two peer domains for one entry point,
where the solver itself is a machine-kinematics fact that `cl` - which
both crates already depend on - hosts next to the pose law. The
`serde_json` dependency `cl` gains with it is the workspace's existing
one, for the rotaries' own read.

**Cost to change later.** Small and local: the solve in
`cl::tilt_chain`, the facade's thin wrappers, and the replay's per-move
solve call. A new nest rule or a third rotary joins the shared module;
the replay follows the post with no second implementation to keep in
step.

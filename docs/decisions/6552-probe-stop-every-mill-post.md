## #6552 - The probe spindle-stop pin reads every mill post off its manifest

**What was decided.** The #574 pin
(`crates/post/tests/script_probe/probe_spindle_stop.rs`) no longer has a
hand list of seven mill posts. It reads `assets/posts/*.cps` and keeps
each script whose manifest declares the mill kind, by the rule that the
app uses for a script it cannot name (`posting_serves.rs`):

1. A stated `serves` decides: a mill post names `mill`.
2. Else `wireEdm = true` is a wire EDM post.
3. Else the `capabilities` mask decides: the turning bit is a lathe post,
   the milling bit a mill post. A script that states none of these fails
   the pin by name.

The Tormach plasma post was the one shipped post that stated no kind (the
app judges a shipped post by its registry name, `PLASMA_POSTS`). It now
states `serves = ["plasma"];`. This changes no output: the app still
judges it by name. The #1266 pin (`crates/app/tests/post_serves_plasma.rs`)
made its "undeclared user copy" from the shipped text; it now removes
the `serves` line from that copy.

The derived list has 18 mill posts. Two refuse a touch-probe section and
are pinned by name with their refusal words: Heidenhain Klartext
("unsupported tool kind touch probe") and RichAuto ("invalid spindle
rpm"). The other 16 must write `M5` after the probe's tool change and
before the first axis move, and a second probe section that keeps the
tool must write `M5` before its first move. Before this change seven
posts failed: Mach3, Carvera, grblHAL, Sinumerik 810M and TinyG wrote no
`M5` after `T<n> M6`; Grbl and FluidNC wrote no `M5` at all.

The fix is the #6510 / #6525 order:

- Mach3, Carvera, grblHAL, Sinumerik 810M, TinyG: `M5` right after the
  tool-change block, before `G43` / `D<n>` / the `M0` pause and any
  move.
- grblHAL and TinyG, when the tool stays loaded (#3445, no `M6`): `M5`
  before the Z lift.
- Grbl and FluidNC write no tool-change word (a manual change is an `M0`
  pause, or a note before the start): `M5` right after the section's
  safe-start block, before the Z lift and before the operator loads the
  probe. The pin opens such a section at its work-offset block.

**Why.** #574 says that every mill post states a probe's spindle stopped
before its first move. The hand list missed doosan-dnm (#1035), LinuxCNC
(#6525) and the posts above. A list read off the manifests cannot miss a
new post. Mach3 M6 macros are written by the user and often do not stop
the spindle.

**Dropped.**
- Reading the kind from the registry (`post_serves` in the app crate):
  the pin is in the post crate, which does not depend on the app.
- Excluding the plasma post by name: the manifest can say it, so it does.
- Fixing Mach4's refusal of a plain `G01` in a touch-probe section (its
  `probeSection` is set but its feed guard does not read it). It is not
  the stop law. The pin's probe section now only rapids; Mach4's `M5` is
  already in the correct place.

**Cost.** One conditional `M5` block in each of seven preambles. A probe
program on these posts is one line longer. No shipped golden changed.

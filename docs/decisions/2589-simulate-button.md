## #2589 - a Simulate button opens the posted program in camcraft-sim

**Recommended default, taken unattended** (AGENTS.md "Autonomous Work
Law"). The maintainer can overturn each point below.

- **The binary is `camcraft-sim-window`.** The issue names
  `camcraft-sim --job <job> <file.nc>`. That program has no window, and it
  takes no arguments without a subcommand. The window (#2587) is a second
  binary of `camcraft-simview`, and it takes the arguments of
  `camcraft-sim check` without the word `check`. The missing message names
  this binary, because it is the file that the user must add.
- **Command line:** `--job <folder>/job --post <folder>/post/<name>.cps
  <folder>/nc/<program>`. The simulator refuses a command line with no post
  and no dialect, which the issue does not state. It reads the dialect from
  the file name of the post, so the script goes along under its own name.
  A post whose name is no dialect that the simulator knows is refused by the
  simulator, in its window.
- **Not passed:** a machine file, `--start`, `--wcs` and `--comp`. The
  window names travel limits and the first move as not judged, and it refuses
  a G41/G42 program by name. A later slice can pass them.
- **Packaging is a separate step.** No release package holds the window
  binary, so the button is greyed in each release until the maintainer adds
  it. This change does not touch the release scripts, `.github` or `xtask`.
- **Where the binary is looked for:** only beside the running CamCraft,
  never on `PATH`. The button looks again in each frame that shows it (one
  file check), so an installed simulator works without a restart.
- **A missing binary:** the button is greyed. Its tooltip and its accessible
  description name the path. A press on the greyed button writes the same
  sentence on the status line. Dropped: the sentence after each post. No
  package holds the binary yet, so each user would read it each time.
- **One place:** the header of the G-code viewer, which each post opens.
  Dropped: the "posted" row of the Jobs tab, because the Issues card shows
  jobs only while one runs or waits. Dropped: the status toast. The kit's
  toast has no greyed action button, and a local copy of it is not allowed.
- **The shown text is simulated, not a new post.** The gate let that text
  out. The button refuses by name when the document changed after the post,
  or when the last post was refused: the job then describes another document
  than the program, and such a check can pass falsely.
- **One setup.** A sim job holds one setup (#2588). A program of more setups
  is refused by name. With one file per operation or per machine, the
  viewer's file is simulated with its own setup and post.
- **Reasons.** A refusal shows the state word on the status line and its
  reason in the Issues card ("Simulate: ..."), as the UI rules say (#6006).
- **Files.** Each launch has a new folder under the system's temporary
  folder. The simulator reads the program again after its check, so the
  folder stays until the simulator ends. When CamCraft closes first, the
  simulator stays open and the folder stays on the disk.
- **A simulator that fails after its start** (exit code not 0, 2 or 3) is
  named in the Issues card, from its error output. The codes 0, 2 and 3 are
  verdicts that its window showed.
- **No command.** The launch changes no document state, so it is not
  undoable. The agent surface is `export_sim_job`.
- **Not in the browser build:** a page cannot start a program.
- **The accessible name** is "Simulate in camcraft-sim". The ribbon has a
  "Simulate" button, which plays the paths in the view.

Cost to change later: small. The files and the command line are in
`camcraft_app::sim_launch`, the button and the process in
`egui_app/sim_door.rs`.

Provenance: our own launch over our own command line; `std::process`.

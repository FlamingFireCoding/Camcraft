## #9589 - WebGL2 keeps the uncut sheet and the window says so

**Decided:** When the stock eye cannot be built because the device binds no storage buffer to a fragment shader, the three shells keep the uncut sheet and call `say_sheet_stands`. The status line is `the cut stock cannot be drawn, the uncut stock shows: <the device error>`, the same sentence a failed `prepare` already uses. The console warning stays.

**Why:** On a WebGL2 browser the simulation plays, the stock stays an uncut box, and only the browser console has the refusal. The eye law already says the shell says so. A second composite path that samples the trace frame without a storage buffer is a new shader.

**Dropped:**
- A WebGL2 composite that draws the cut stock without storage buffers. That is a new shader and larger than this fix.
- A new sentence. The prepare failure already tells the user the cut stock cannot be drawn.

**Not covered:**
- The browser shell was not started. The wasm call site shares `say_sheet_stands` with the native shells.
- The native window pictures (status `ready`, then the sentence) are evidence for the PR. They are not a pixel golden.

**Cost / Change later:** one function in `view_pass`. A later shader that draws the cut stock on WebGL2 can stop calling it when the eye builds.

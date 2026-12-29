## #9589 - WebGL2 keeps the uncut sheet and the window says so

**Decided:** When the stock eye cannot be built, or a later prepare fails, the shells keep the uncut sheet and call `say_sheet_stands`. The sentence stays on its own toast while a simulation or Deviate is open, in each project tab. The status line still says it once, and the next command replaces that line; the toast does not. A browser says to use the desktop program to examine the cut stock. A native window says the simulation still runs, because the user is already in the desktop program. The console warning stays. The toast goes when the cut stock is drawn.

**Why:** On a WebGL2 browser the simulation plays and the stock stays an uncut box. The first fix put the sentence on the status line only. That line is replaced by the next command (`opened ...`, `regenerated n operation(s)`) and the status toast ends after a few seconds. After that the window was silent again. The browser sentence names the workaround the issue asks for.

**One rule (rework after review 6544541298):** the refusal belongs to the window and its device, not to one document. `swap_application` carries the sentence and the browser flag to each project tab. `after_frame` clears the sentence only when the cut stock is drawn, or when a working eye is asked for no cut stock; a refusal that was said before keeps it. `shown` paints it only where a cut stock is expected: a simulation or Deviate is open, the stock is not hidden, and the display draws faces.

**Dropped:**
- A WebGL2 composite that draws the cut stock without storage buffers. That is a new shader and larger than this fix.
- The toast from start-up on an empty document. It has no close, and it says nothing useful before a simulation.
- One sentence for every shell. The desktop program is not a solution for someone already using it.

**Not covered:**
- The browser shell was not started. The wasm call site sets `stock_notice_browser` and shares `land_stock_eye` with the native shells. A test reads that call. The native window test sends a refused eye through `Shell::take_eye`.
- The window pictures are evidence, not a pixel golden.

**Cost / Change later:** a lasting field on `State` and one toast. A later shader that draws the cut stock on WebGL2 can stop calling it when the eye builds.

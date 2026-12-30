# camcraft-pathkernel

The path kernel (V2): one planner for tool paths, in stages (region, guide
curves, load control, order, link, entry and exit). It is experimental: an
operation uses it only when the V2 planner is on, and the post refuses its
paths.

## Do you want to use it in a different program?

The path kernel is in development, and its interfaces change without notice.
If you want to use it outside CamCraft, please open an issue first and tell
us what you plan. This is a request, not a condition: the license is
Apache-2.0 (see [`LICENSE`](../../LICENSE)).

For multi-axis work, read [`EXPORT.md`](../../EXPORT.md).

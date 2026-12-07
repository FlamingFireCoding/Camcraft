# 5989: the FOOTPRINT_ONLY test seam is thread-local and guarded

Chosen: the seam is a thread-local Cell, set through FootprintOnlyGuard.
The guard's Drop turns it off, so a panic in a guarded test leaves it off.
generate reads the seam on the calling thread (no spawn in generate.rs).

Dropped: a plain static with a drop guard. It keeps the parallel-test
leak: another test on another thread sees the flag while it is set.

Pinned by the_footprint_only_seam_is_off_after_a_panic_and_per_thread.

---
name: turbodot-move-no-loss
description: "Moving FanRust code into TurboDot/gogo must not lose speed, allocations or ergonomics; measure before and after, every piece"
metadata:
  node_type: memory
  type: feedback
  originSessionId: 39c9b67a-6942-42b6-bd70-5148b97707d8
  modified: 2026-11-29T23:07:54.708Z
---

User, 2026-11-22, while FanRust's host code was moving into TurboDot:
"FanRust is the perf optimized, carefully done part. I don't want to lose
performance, allocs or ergonomics - just stay the same or gain, due to move
to TurboDot. careful with moving stuff - double check from the above points
of view". On Android: "there's very special driver casing etc code in
FanRust that I spent months fixing and tweaking, for fast perf and compat
... preserve the logic".

**Why:** FanRust's speed and its phone/driver rules cost the user months;
a move that reshapes them can lose them without any test going red.

**How to apply:**
- Every piece that moves (and every change inside gogo made for the move)
  is compared before and after on three things: speed (measured; on the
  phones when the piece runs on a phone), allocations (counted), what a
  caller writes (lines side by side). Losing on one = do not move it in
  that shape. Tracker gate: FanRust/docs/todo-storvald.md SV24.
- "No allocation" is not enough: my first no-list hit test in gogo made no
  allocation but was 25 % SLOWER (7.2 to 9.0 microseconds); only timing it
  showed that. Time the before FIRST, then change.
- Driver, backend and phone rules move line for line, never rewritten in
  the move; each piece is checked on the phones before FanRust's copy goes.
- The suites passing is not a perf answer. Say plainly when a moved piece
  was not measured on a phone (SV25 owes this for the page stack).
- A mean over 300 frames hides a single slow frame (2026-11-23): I said
  "no loss" for the page slides from block means, while the frame after
  the picker opens took 22 to 33 ms; the user asked about it. One frame
  of 30 ms adds 0.1 ms to a block. How to apply: for a page move, also
  read the `FANRUST_PERF slow frame` lines (added that day in
  `crates/shell/src/debug_overlay.rs`: any frame over 20 ms prints its
  own stages), and compare against the build from BEFORE the whole
  move, not only against the step before (D133 was compared with D132
  and looked equal). Frames around a tap, on any old build:
  `scratchpad\phone_pages\open_run.sh` + `open_read.py` (Android's
  `dumpsys SurfaceFlinger --latency`). A phone that ran tests for an
  hour reads 0.03 ms higher: A/B two builds back to back, alternating.

Scope (user, 2026-11-29): measure before and after where the change
likely runs; for paths it unlikely touches, once or not at all, and a
full measure at regular intervals ([[perf-measure-by-roi]]).

Related: [[fanrust-on-turbodot]], [[fanrust-perf-release-builds]],
[[green-only-counts-ran]].

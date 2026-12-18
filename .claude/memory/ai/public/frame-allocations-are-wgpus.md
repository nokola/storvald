---
name: frame-allocations-are-wgpus
description: "A drawn frame's ~100 allocations on a GL phone are all inside wgpu's calls (2026-12-07 count); gogo, TurboDot and FanRust pages make 0; how the sites were found"
metadata:
  node_type: memory
  type: project
  modified: 2026-12-08T01:56:12.913Z
---

Counted 2026-12-07 for SV117's check 4 (FanRust `docs/todo-storvald.md` SV56, SV38), on FanRust `16495bca4`:

- OnePlus, `FANRUST_PERF alloc split`: a language picker pan frame 100 allocations, a brush list scroll frame 111. App state 0, pages frame 0. Named spans: `ui upload` 8 (the quad buffer's `Queue::write_buffer`), `present submit` 66 to 77. About 26 more sit outside the three spans: surface texture, its view, present.
- PC, GL backend, a TurboDot window whose list moves every frame: 96 a frame, every one under a wgpu call: `Queue::submit` 29, `CommandEncoder::finish` 26, `Queue::present` 17, `Queue::write_buffer` 8, `get_current_texture` 4, `create_view` 3, pass begin, record and end 9. By crate: wgpu-core 65, wgpu-hal's GL code 29, wgpu 2. By kind: lists grown 26, a box per object 21, trackers sized per command buffer 20, label text 13, lists collected 11, hash tables 5.
- An effect page slider drag (110): the same, plus 12 in `ui atlas` (two `write_texture` of the gradient table, the slider's fill) and 2 in the page's frame (the slider's number text, Claude's reading).
- Cost: about 0.02 ms a frame on the OnePlus (BENCHMARKS.md B2 plus the counter's 95 ns each).

**Why:** SV56 and SV38 said "source not found"; the user asked for the count before any fix. The user ruled 2026-12-07: "1 - leave" (D243): wgpu's allocations stay; what is held at 0 is the app's state and the pages' frame. Claude's reason for recommending it: the fork's changes are all in the GL backend today, and wgpu-core changes make every wgpu merge harder.

**How to apply:** a frame count near 100 on a GL phone is wgpu's floor, not a leak in a page: read the split's `app state` and `pages frame` numbers, which must be 0 in a steady frame. To name sites again: a scratch crate with a `#[global_allocator]` that, between two frame numbers, records `backtrace::trace` instruction pointers per allocation (a thread-local guard against its own allocations), resolved at the end; the program is a TurboDot window with `App::needs_frames` true, a page that writes `host.ui.set_scroll` every frame, `StartOptions { backends: Some(Backends::GL), .. }`, and a page file with `theme { font = "res://assets/<file>.ttf" }`. The session's copy was in its scratchpad (`check4\alloc_sites`), which a cleanup removes. Related: [[fanrust-alloc-split-line]], [[turbogpu-release]], [[perf-regression-suite]].

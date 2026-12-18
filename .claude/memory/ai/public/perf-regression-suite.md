---
name: perf-regression-suite
description: "The perf suite agreed 2026-11-23: counts on GitHub for Storvald (branch perf-data), phone runs for FanRust (scripts\\perf.ps1, FanRust/perf/); how to accept a moved count"
metadata:
  node_type: memory
  type: project
  modified: 2026-12-02T07:32:39.433Z
---

User, 2026-11-23: wants perf numbers "reliable, consistent, and traceable
without affecting runtime perf", tracked over time, measured by GitHub
daily where possible; results "visible somewhere, maybe on github ... the
fanrust ones can go in its own repo, as long as visible and machine
readable versions exist". Said yes to: Set 1 first, then the phone
script; a test-only dependency for instruction counts; measuring the
counting allocator's cost.

**What exists (decision record: FanRust/docs/DECISIONS.md D136):**
- Storvald repo, `perf/` (package `storvald-perf`, not published): a small
  TurboDot program and 16 scenarios. Exact counts (allocations, nodes
  placed, nodes measured) are held by a test to `perf/expected_counts.txt`.
  A count that moves on purpose: `cargo run -p storvald-perf --
  write-expected`, commit the file with the change.
- `.github/workflows/perf.yml`: every push to main + daily + by hand.
  Counts instructions under Valgrind (called directly; I did NOT take
  `iai-callgrind`: same tool underneath, no version-matched runner).
  Results on branch `perf-data`: `README.md` (page) and `history.csv`.
  Two runs of the same code differed by 0.013 % at most; "moved" = past
  0.2 %. The job fails when a number moved on the same compiler and
  machine image.
- FanRust: `scripts\perf.ps1` (+ `perf_phone.py`) drives the dev app on
  an attached phone, restores the phone's own picture and settings after;
  rows in `FanRust/perf/history.csv`, page `FanRust/perf/README.md`. The
  suite's fixed picture and settings: `FanRust/build/perf_fixture/<model>`
  (not in git). OnePlus only so far; a new phone needs tap places in
  `PROFILES`.
- No times on GitHub's machines (shared, no GPU, no phone). The Fantasia
  repo is on Azure DevOps, so GitHub covers Storvald only.

**How to apply:** a change in the Storvald clone that turns
`every_count_is_the_expected_one` red is a perf change: say which numbers
moved and why before writing the file again. After a FanRust change that
can cost time on a phone, run `scripts\perf.ps1 -Apk <release apk>` and
read the "Moved" column. Reading GitHub's results without `gh`: the
public API (`/repos/nokola/storvald/actions/runs`, contents with
`?ref=perf-data`); raw.githubusercontent.com lags by minutes.

A Storvald push that moves an instruction count past 0.2 % turns the
`perf` job red once, a drop too (seen at `66da7cc`, 2026-11-23); tell
the user in the same report. Phone scenarios: `warm_start`,
`paint_strokes`, `page_slides`, `picker_open`, `picker_pan` (about nine
minutes); a before/after pair is `-Installed <old apk name>` then
`-Apk <new>`.

The OnePlus is a 32-bit phone: build its APK with `scripts\build.ps1
-AllAbi` (the plain build is 64-bit only), then copy it to
`build\perf_<commit>.apk`. Found 2026-11-24 (D142): on the OnePlus
`first_gpu_frame_ms` and paint strokes' `frames_over_20_ms` follow where
the code sits in the binary, by about 50 ms and 5 frames between builds
of code that does the same work. A difference of that size is checked
with a second build of the same code plus a do-nothing block (not
committed), and against GitHub's instruction counts, before calling it
a loss. Work a frame and allocations a frame do not have this spread.

Found 2026-11-24 (D143): paint strokes' `work_ms` did differ between two
builds, by 0.1 to 0.25 ms of 5. To see where a difference sits, read the
app's own split after a run: `adb logcat -d` holds lines `FANRUST_PERF
split over 300 frames` (pages' work, UI prepare, canvas show, flush,
present submit). gogo's parts are about 0.2 + 0.08 ms of a paint frame;
the rest is the GPU's hand-over, which moves from block to block. In a
launcher line, two scenario names need quotes: `-Only
'paint_strokes,warm_start'`. Storvald's perf job on GitHub counts a
still frame at about 3150 instructions, so 7 more per frame fail it:
put no per-page work into a frame that lays nothing out.

Found 2026-11-24 (D145, D146), what moved GitHub's counts by 0.2 to 0.5 %
with no real work added, and how each was found:
- A new property word in the MIDDLE of `PropKey`/`WORDS` (gogo-ui
  `page.rs`): a page's compile +0.28 %. New words go last, before `Other`.
- `PropKey::word` (an error-message helper) folded into the per-row check
  of a list (`runtime::item_fits`): one more word in the table changed
  that check's code, a list's open +0.3 to 0.4 %. It is `#[cold]
  #[inline(never)]` now.
- New rare work written inline in TurboDot's `Program::frame`: a still
  frame +15 instructions. Rare work goes in a `#[cold] #[inline(never)]`
  function (`do_what_layouts_left`).
- Method, since this PC has no Valgrind and no WSL: (1) read
  `history.csv` from raw.githubusercontent.com/nokola/storvald/perf-data
  and diff commits by scenario; (2) `git archive <commit> | tar -x` two
  commits into the scratchpad and `cargo rustc --release -p <crate>
  --lib -- --emit asm -C codegen-units=1` in each, then compare
  instruction counts per function (script kept as
  scratchpad `asm/diff_funcs.py`; the measured program's generic code is
  in `storvald-perf`'s LIB asm); (3) a throwaway call counter printed
  around `counted()` in `perf/src/counts.rs`.
- NOT found (open, D145): a frame after a change counts 0.1 to 0.2 %
  more than at Storvald `9f9cf42` though gogo's source on that path is
  the same. No list exists for commits before `7a72309`.

Since 2026-11-24 (user said yes; Storvald `7a72309`) the job also keeps
`functions/<scenario>.txt` on `perf-data`: instructions by function, a
function's own code only. After a rise, compare two commits with
scratchpad `surface/lists_compare.py <before7> <after7> [scenario ...]`
(kept in the session scratchpad; it reads GitHub's public API, finds
the `perf-data` commit by its message "Counts of <sha7>", and matches
`X_by_id` to `X`). In the repo: `cargo run -p storvald-perf --
functions-moved --before <file> --after <file>`. What the lists found
the same day:
- Code added to the MEASURED crate (`perf/src/lib.rs` and its modules)
  moves counts with no change to gogo: that crate holds the copies of
  TurboDot's generic code. The job's own tools live in the bin
  (`perf/src/main.rs`, `history.rs`, `functions.rs`) since `e2b0aa7`.
- A public gogo function made generic with its code in it is compiled
  in the CALLING crate, where gogo's private helpers are calls
  (`is_hook_playing`: a slide frame +23). A generic public call only
  hands over to a non-generic `<name>_by_id` (the `NodeName` calls,
  Storvald `656b7cd`); done that way the counts did not move at all.
- Seen by luck, not taken: `Resolved::written_from` folded into
  `Resolved::inherited` made a scroll step 0.41 % and the list's draw
  list 0.52 % cheaper. An `#[inline]` there is a possible gain.

Since 2026-11-25 (D149, Storvald 84e0743): a frame compares only the nodes
the resolve names (ResolveChanges lists); a node that did not change costs
about 2 ns (hidden) to 10 ns (shown) a changing frame on the PC, was 67 to
79. A debug build reads every node and panics where one changed unnamed:
a new place that writes the look in a resolve must add its node to the
lists. To see a page's own work during a drag on the phone, read the
`main pages` number of the `FANRUST_PERF split over 300 frames` lines
(crop drag: 0.50 ms on the OnePlus). A drop past 0.2 % also turns
GitHub's perf job red once.

Found 2026-11-25 (D154): "main up" has the two bands too, about 20 ms
apart (615 against 634 ms), with the first frame 40 to 50 ms apart;
the stages before "ui ready" do not move. Four builds that day fell
fast, slow, fast, slow with no boot code changed. Five launches of
`perf.ps1` cannot tell a band from the phone's spread: time two builds
in turns, 16 launches each, with scratchpad `handler_names/boot_ab.py
<serial> 2 <apk A> <apk B>` (it prints each boot stage's median). The
phone also runs slower after long runs (strokes 4.76 ms in the morning,
5.0 in the afternoon on one build): compare builds in turns, never a
morning number against an afternoon one. `perf.ps1` stamps a row with
the repo's HEAD, not the APK's commit: the `apk` column says which
build a row is.

Since 2026-11-26 (D160, user: "let's record lib size if easy/fast"):
every `perf.ps1` run adds `app_size` rows (the APK and each ABI's
`libfanrust.so`, MB of a million bytes), read from the APK file; a size
is "moved" at 1 %. With `-Installed <name>` the file is `build\<name>`
when it exists.

Since 2026-12-01 (D195): `warm_start` is ONE counted launch (after one not counted), its page compares it with the five runs before; launches wait for the app's own log lines and a still screen (no fixed 9 s); a phone check's APK is armv7 only (`build.ps1 -Armv7`), so its run has no `apk_mb` row, only the library's. Phone checks go through `scripts\phone.ps1 -Perf <scenarios>` ([[phone-run-lean-shape]]).

Found 2026-12-06 (D237): after EVERY Storvald push read the perf run's conclusion AND its failed step (`/actions/runs/<id>/jobs`). A red run whose failed step is the build keeps NO count: six pushes (`f2faddf` to `8a6b63f`) went uncounted because GitHub's Linux machines lacked fontconfig's build files after gogo-text moved to parley (SV120; the jobs install `libfontconfig1-dev` since `f0178e4`), and a rise from SV116 hid there. A job's log needs a sign-in: only step names are public. The `test` job is red on Linux and macOS for reasons not known (SV119).

Same day: a new part on a page's `Host` costs instructions at EVERY call into a page (the language's two tags and the device looked up at each call: a still frame +14, a slide frame +41). A host part holds one pointer and looks up at the read (`DeviceRef`, `Language { pick }`, Storvald `8a4dd16`). A still frame counts about 3508 instructions now (3477 before SV116 and SV16).

Related: [[turbodot-move-no-loss]], [[fanrust-on-turbodot]], [[green-only-counts-ran]].

Found 2026-12-07 (SV118, SV120, D238): (1) a red perf run can be the C library alone: after `gogo-text`'s link set changed (SV120, Storvald `bf4544a`) every scenario moved by the same few instructions in `memcmp`, with no gogo function in the list. Read `functions/` before hunting. (2) A new fact on a page's `Host` must reuse a pointer the host already holds: SV118's screen, safe edges and clock first came as one more pointer plus a second size compare in `Program::frame` (a still frame +13, the job red at `73675ce`); behind the device's pointer (`DeviceRef { facts: &ProgramFacts }`, `18701fe`) the cost is 0. A still frame is 3512 instructions, a slide frame 4206, at Storvald `0756c8a`.

Since 2026-12-07 (D239, user: "5. Yes"): the boot line is `FANRUST_BOOT app up at N ms` and the history's metric is `app_up_ms` (the 144 older `main_up_ms` rows were renamed in place). `scripts/perf_phone.py` reads `app up` or `main up`, so a `-Before` build of an older commit still measures. Older records (PERF.md, DECISIONS.md, notes above) say `main up`: the same line.

Found 2026-12-08 (SV134): `page_slides` read 3.5 ms and 123 allocations a frame up to FanRust `0c6ca1bcb` and 4.5 ms and 188 from `1c489f450` (2026-12-06) on, with no loss: before, the app drew 59 frames a second through the whole test, still frames between slides included (89 allocations each), and from `1c489f450` it draws the slides alone. The sign: the scenario's count of blocks ("25 samples" against "7 samples") and the app's `FANRUST_PERF frame` lines, one per 300 frames, 5 s apart against 15 s. Before reading a moved per-frame number as a loss, compare the count of samples. To time a scenario over kept builds: a script that calls `perf.ps1 -Apk build/perf_<commit>.apk -Serial <serial> -Only <scenario>` per commit with `adb logcat -c` before and `adb logcat -d -v time fanrust:I *:S` after (about 2.5 minutes a build; older builds install over the dev app with no downgrade error, all are one version code).

**A property read costs about 270 instructions (2026-12-08, D262):** one more `res.prop` / `TextFit::read` per Label in the draw walk or in `clips` turned the job red (+0.40 % a text change, +0.29 % a first frame). Read once and pass it on (`clips_knowing`). To name the function that rose: diff `functions/<scenario>.txt` of the two `origin/perf-data` commits.

**Which function grew (2026-12-09, D269):** branch `perf-data` holds each scenario's instructions by function in `functions/<scenario>.txt`, one commit per counted push. After a red run: `git fetch -q origin perf-data`, `git show origin/perf-data:functions/<scenario>.txt` and the same at `origin/perf-data~1`, then sort the per-function differences (lines are `<count> <function>`; the session's `sv65` script did it in 12 lines of Python). It named the cause at once: a second hash of every text (`sip::Hasher::write` +28k), a layout moved out and back (`memcpy` +20k), parley's `break_next` +11k. In `gogo-text`: a copy of parley's `Layout` kept per text is about 20 allocations a text (a list page's first frame 1,009 to 3,034), and `OverflowWrap` other than `Normal` makes the line breaker note a break before every letter, 2 % of a page's first frame for labels that never wrap. GitHub's `test` workflow is red on Linux and macOS since before 2026-12-06 (SV119, the user: ignore for now): read its Windows job and the `packages` job.

**The perf program measures texts and draws none (2026-12-11, D287):** work moved from a text's draw into its measure shows on GitHub only as a cost (Storvald `2c51e17`: a list page's first frame +3.4 %, red), never as the draw's gain; time the draw on the PC harness too. Found by the `functions/` diff the same day: `parley`'s `line.items()` scans a line's clusters at each call (walk a line's runs once), and a second hash of each text cost +69K a list page; one `layout_key` per call, other keys made of it with `key_with`.

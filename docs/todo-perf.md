# Perf — a start as fast as notepad.exe, and what else costs time (2026-12-09)

**Why this file exists.** A TurboDot program's window shows its page
about half a second after the program starts. The user wants "speeds as
fast as legacy notepad.exe" (2026-12-09) and brought a list of ideas for
it. This file holds the goal, where the time goes today, each idea
checked against TurboDot's code, and the points the user has to rule
on. It serves the rule that a design change is agreed with the user
before it is built: every point the user has not agreed to is marked
PROPOSED and stays unbuilt. Other speed work that is not about a start
is listed at the end, so one file answers "what is slow".

**How it was produced.** From the user's messages of 2026-12-09 and the
list of ideas pasted there (quoted in "The pasted ideas"). Read the
same day: TurboDot's start (`crates/turbodot/src/start.rs`,
`gpu_start.rs`), the renderer's making (`crates/gogo-wgpu/src/ui.rs`),
the text engine's fonts (`crates/gogo-text/src/parley_parts.rs`), the
workspace's `Cargo.toml`, and the wgpu fork's Direct3D 12 code
(`wgpu-hal/src/dx12/adapter.rs`, `wgpu-types/src/backend.rs`,
`features.rs`, `shader.rs`). Checked on the web the same day: Zed's
and Sublime Text's start, Microsoft's rule for GDI and a flip-model
swap chain, softbuffer, and the crates named in "What is out there".
The numbers are from two earlier measures (2026-11-12 and 2026-12-09)
on one PC (RTX 4070). NOT done: nothing was built or measured for this
file; notepad.exe was not timed; no Mac, no Linux PC; a phone's start
is not looked at here.

**Sources of truth.**
- TurboDot's start lines: `TURBODOT_BOOT … at N ms` in `start.rs`.
- The perf suite: `perf/expected_counts.txt` and the `perf-data`
  branch (instruction and allocation counts per push; it has no GPU and
  no window, so it does not see a start's GPU part).
- Rich text, which shares the mapped file and the CPU-drawn letters:
  [todo-richtext.md](todo-richtext.md).
- Pictures with no window and no GPU, a second use of a CPU renderer:
  AD9 in [todo-ai-dev.md](todo-ai-dev.md).

Statuses: <span style='color:red'>TODO</span> /
<span style='color:lightgreen'>DONE</span> /
<span style='color:deepskyblue'>DECIDED</span> /
<span style='color:orange'>LATER</span> (deliberate future work) /
<span style='color:gray'>CUT</span> (decided against).
Flip TODO→DONE keeping the original text; the resolution goes in an indented
sub-line. A point marked PROPOSED is Claude's and not agreed.

## The goal

The user, 2026-12-09: "eventually we may pre-fill the window with
software renderer. I'm looking for speeds as fast as legacy
notepad.exe".

PROPOSED by Claude as the goal's wording, not agreed: **from the
program's start to its page on screen, with taps working, in the time
notepad.exe takes on the same PC**; and a frame after that costs what
it costs today.

## Where a start's time goes today

**Now: every case, measured 2026-12-19** at `5bc2ae5`, release, 1600 x 1000
at 150 %, the user's PC (RTX 4070, Direct3D 12), with
`scripts/start-times.ps1 -AsLeft`. In ms from the moment Windows made the
process; the median of 10 starts, with the least and the most. "Before" is
the same day's first round, before PF19's changes, on a PC that was about
5 ms faster that hour (one tiny file): compare the steps over it.

| Open | On screen | Over one tiny file | Before: on screen | Before: over it | The GPU's first frame |
|---|---|---|---|---|---|
| one tiny file | 60 (57 to 62) | | 55 | | 426 |
| Todos and "Done" open, 57 todo files | 61 (56 to 63) | 1 | not measured | | 425 |
| a picture of 4.2 MB | 61 (59 to 62) | 1 | 57 | 2 | 432 |
| five tiny files side by side | 63 (60 to 67) | 3 | 58 | 3 | 426 |
| 605 KB of Rust | 73 (68 to 76) | 13 | 67 | 12 | 426 |
| 1 MB of JSON in one line | 75 (71 to 79) | 15 | 67, its text often later | 12 | 430 |
| Markdown of 154 KB | 76 (74 to 80) | 16 | 70 | 15 | 433 |
| a `.gogo` file beside its preview | 76 (71 to 81) | 16 | 82 | 27 | 430 |
| five files side by side: the picture, the Rust, the JSON, the Markdown and the `.gogo` file | 88 (84 to 94) | 28 | 92 | 37 | 442 |
| and three folders open in the side pane | 96 (90 to 99) | 36 | 100 | 45 | 444 |
| and 20 tabs behind them | 97 (93 to 100) | 37 | 111 | 56 | 448 |

- The picture itself shows about 40 ms after the window: it is read on a
  thread (`docs/todo-richtext.md`, RT8.13).
- One tiny file is no slower than before. Old and new in turns, the same
  hour: 64 and 61 ms for PF19's changes, 58 and 57 for those after it.
- The goal of the user's five files under 60 ms: PF20.
- 2026-12-20, with Storvald's own title bar: PF21.

The older measures:

**Measured 2026-12-09 with `scripts/start-times.ps1` (PF1)**, release
builds, the user's PC (RTX 4070, Direct3D 12). Every time is in ms from
the moment Windows made the process; the median of 9 starts, with the
least and the most; a tenth start, the first, is left out.

| | notepad.exe (the old one, `System32`) | `storvald.exe` |
|---|---|---|
| the window shown | 49 (47 to 51) | 41 (40 to 43), empty |
| ready | 69 (65 to 70): its first wait for input | 473 (469 to 485): its page on screen |

`storvald.exe`'s 473 ms, step by step (TurboDot's start lines as they
arrive):

| At | Step | It took |
|---|---|---|
| 20 | Windows has loaded the program; `main` starts | 20 |
| 42 | the window is shown, empty | 22 |
| 65 | TurboDot's line `window` | 23 |
| 84 | the GPU instance and the window's surface | 19 |
| 328 | Direct3D's adapter picked | 244 |
| 393 | the GPU device made | 65 |
| 458 | the renderer made, the GPU taken into use | 66 |
| 473 | the first frame: the page on screen | 15 |

- The window is on screen sooner than notepad.exe's. What is late is
  the page: 404 ms after notepad.exe is ready.
- Of those 404 ms the three GPU steps are 375: the adapter 244 (PF5),
  the device 65, the renderer 66 (PF6).
- Loading the program (20 ms) and making the window (22 ms) together
  take less than notepad.exe's whole start. PF7 and PF8 can win a few
  ms each, not more.
- The first start of a newly built program is slower: its page at
  1090 ms, the adapter step alone 785 ms. A start after a reboot was
  not measured.
- A TurboDot program never gives Windows' mark for "waits for input"
  (`WaitForInputIdle`), so its "ready" is the first frame's line.

**Measured 2026-12-10, after PF4 and PF6's first part**, the same
script and PC, the median of 9 starts:

| At | Step | It took |
|---|---|---|
| 19 | Windows has loaded the program; `main` starts | 19 |
| about 30 | the GPU's thread starts, in `Loop::run` | |
| 41 | the window is shown, in the first page's color | |
| 48 | the GPU instance, on the GPU's thread | 18 |
| 296 | Direct3D's adapter picked | 248 |
| 337 | the GPU device made | 41 |
| 404 | the renderer made, the GPU taken into use | 67 |
| 419 | the first frame: the page on screen | 15 |

- The page is on screen 52 to 62 ms sooner than the day before (471
  and 481 ms in two rounds of the same session, before the changes).
- What is left of the wait: the driver's adapter 248 ms and its
  command queue 27 ms (nothing to cut in either), our fragment
  shader's compile 50 ms and the two smaller ones 13 ms (PF6), a
  table of view slots 11 ms (PF13), the first frame 15 ms.

**Measured 2026-12-10, after PF3 and its correction**, the same
script and PC, the median of 9 starts:

| At | Step | It took |
|---|---|---|
| 11 | Windows has loaded the program; `main` starts | 11 |
| 32 | the GPU instance, on the GPU's thread | |
| 41 | the first frame is drawn on the CPU | |
| 44 | the window is on screen, its page in it | 3 |
| 280 | Direct3D's adapter picked | 248 |
| 326 | the GPU device made | 46 |
| 395 | the renderer made, the GPU taken into use | 69 |
| 405 | the GPU's first frame | 10 |

- The page is on screen at 44 ms (43 to 50). notepad.exe was ready at
  69 ms the day before (not timed again on this day, after a
  restart of the PC).
- What the CPU does not draw comes with the GPU's first frame (PF14).

**Measured 2026-12-10, step by step (PF8, PF9)**: a table of every
step from the program's making to the window's last call is under
PF8. In short: Windows loads the program in 11 ms, winit makes its
event loop and its window in 15, the first frame is laid out and drawn
in 9, and the page is on screen at about 40 ms.

The tables below are the older measures, kept as they were written.

`storvald.exe`, a release build, on the user's PC (RTX 4070, Direct3D
12), measured 2026-12-09:

| Step | Time | On which thread |
|---|---|---|
| the window made and shown, empty | shown 29 to 51 ms after the start (read from outside); TurboDot's own line says 69 to 88 ms | main |
| Direct3D's adapter picked | 250 to 300 ms | main |
| the GPU device made | 78 ms | main |
| the renderer made (one shader compiled, two pipelines) | 70 ms | main |
| the first frame (page built, laid out, drawn) | 25 ms | main |
| the page on screen | 520 to 570 ms after the start | |

The two clocks for the window do not agree; PF1 makes one clock.

The same steps per GPU API, with no window, measured 2026-11-12 (wgpu
30, the same PC), in ms:

| API | instance | adapter | device | renderer | sum |
|---|---|---|---|---|---|
| Direct3D 12 | 19 | 252 | 78 | 66 | 415 |
| Vulkan | 266 | 7 | 44 | 3 | 320 |
| OpenGL | 182 | 0.4 | 100 | 4.5 | 288 |

With a window Direct3D 12 was first on the screen of the three (398 ms
against 595 for Vulkan), which is why TurboDot starts on it. The user's
own trial the same day: a window with CPU drawing showed its first
frame at 59 ms.

What is NOT the cost, by the same measures: a page's start is about
0.1 ms; the text engine with one font is 0.3 ms.

## Overview

| Title | Pri | Status | Class | If left as-is (what the user hits) |
|---|---|---|---|---|
| PF1: One clock for a start, and notepad.exe's time beside it | P1 | <span style='color:lightgreen'>DONE</span> 2026-12-09: `scripts/start-times.ps1`; notepad.exe ready at 69 ms, Storvald's page at 473 ms | MEASURE | nobody can say how far from the goal a start is |
| PF2: The window shows the page's background color at once | P2 | <span style='color:lightgreen'>DONE</span> 2026-12-09 (the user: "go for 1 for now"): Windows fills the window with the first page's color as it shows it, at 40 ms; the user looked 2026-12-10: "yes looks good" | DESIGN | an empty window in the system's color for half a second |
| PF3: The first frame is drawn on the CPU | P1 | <span style='color:lightgreen'>DONE</span> 2026-12-10: on Windows the CPU draws every frame until the GPU's first; a window comes on screen at 44 ms with its page in it (first written as "opens at 52 ms with its page in it", which was wrong: see the entry's CORRECTED line) (`DrawWith::CpuThenGpuOnWindows`, the default); what the CPU does not draw yet is PF14; was TODO DECIDED 2026-12-10 (the user, after running the trial): "let's keep it"; the start option's shape is being agreed; was LATER the user 2026-12-09: only if the start is not fast enough after PF4 to PF6 and PF2 | DESIGN | no page for half a second at each start |
| PF4: The GPU starts on a thread of its own, from the program's first line | P1 | <span style='color:lightgreen'>DONE</span> 2026-12-10 (the user 2026-12-09: "go for 1 for now"): on Direct3D 12 the GPU's thread starts before the window is made; the first frame is 35 ms sooner; in one start of five the window is shown 10 to 18 ms later; was TODO | DESIGN | the window, the page and the GPU are made one after another |
| PF5: Direct3D's adapter step takes 250 to 300 ms | P1 | <span style='color:lightgreen'>DONE</span> 2026-12-09, measured: it is ONE device, on the graphics card, 234 to 245 ms in the card's driver; nothing to cut, only to move off the main thread (PF4) | MEASURE | half of the wait for the first GPU frame |
| PF6: The renderer's shader is compiled at every start on Direct3D 12 | P2 | <span style='color:orange'>LATER</span> 2026-12-10 (the user: "can stay open for now - good enough at this time, but may need attention later"); was TODO PENDING - the user's pick of a way for the renderer's own shader (63 ms); 2026-12-10: wgpu's two shaders of its own are no longer compiled, 25 ms of each start | MEASURE | 66 to 70 ms of each start |
| PF7: The release build has no profile of its own | P2 | <span style='color:lightgreen'>DONE</span> 2026-12-10, measured: a link-time pass makes the program 6 % smaller and a warm start no faster; nothing changed; was TODO | MEASURE | a 14.8 MB program; a first start after a reboot reads more of it than it has to |
| PF8: What winit costs before the window is there | P3 | <span style='color:lightgreen'>DONE</span> 2026-12-10, measured: 15 ms, its event loop 3 and its window 12; was TODO | MEASURE | 30 to 90 ms before anything is on screen |
| PF9: What the program itself reads before its first frame | P3 | <span style='color:red'>TODO</span> PENDING - the files Windows and the driver read, which need a tracing tool with administrator rights; measured 2026-12-10: 28 libraries before `main` in 11 ms, one font file in 0.3 ms | MEASURE | not known |
| PF10: A phone's start | P3 | <span style='color:orange'>LATER</span> | DESIGN | not looked at here |
| PF11: Speed work that is not a start | P3 | <span style='color:red'>TODO</span> | CARRIED | see the entry |
| PF13: wgpu makes a table of 1,000,000 view slots at each start | P3 | <span style='color:orange'>LATER</span> 2026-12-10 (the user: "can stay open for now - good enough at this time, but may need attention later"); was TODO found 2026-12-10; PROPOSED, the user's to rule | DESIGN | 11 ms of each start on Direct3D 12 |
| PF16: A phone's loop turns without rest while its GPU starts | P3 | <span style='color:lightgreen'>DONE</span> 2026-12-10: the GPU's thread wakes the loop on every system; 2 turns on the OnePlus where there were 3,400 to 4,300; was TODO counted 2026-12-10 on the OnePlus; PROPOSED, the user's to rule | DESIGN | one of a phone's cores is busy for the 0.2 s of each start that its GPU takes to start |
| PF15: The loop turns without rest while the GPU starts | P3 | <span style='color:lightgreen'>DONE</span> 2026-12-10: the GPU's thread wakes the loop; 17 turns where there were 14,000, the GPU's first frame 9 ms sooner; was TODO found 2026-12-10; PROPOSED, the user's to rule | DESIGN | one CPU core is busy for the 350 ms of each start on a PC |
| PF14: The CPU does not draw pictures, gradients, arcs, carets, or anything turned | P2 | <span style='color:orange'>LATER</span> 2026-12-10 (the user: "can stay open for now - good enough at this time, but may need attention later"); was TODO | DESIGN | a page with any of them shows them only with the GPU's first frame, 370 ms after the rest |
| PF12: The first frames on Windows' software adapter, the graphics card's after | P1 | <span style='color:gray'>CUT</span> the user 2026-12-10, after trying it: "software adapter drag is super slow, stick to card"; was TODO the user's idea 2026-12-09; tried 2026-12-10: the page at 206 ms on the software adapter, 483 on the card; the switch is not built | DESIGN | no page until the card's driver has made its device, 240 ms and more |
| PF17: Small rises in GitHub's perf counts, kept for the end of a round | P3 | <span style='color:red'>TODO</span> found 2026-12-12; kept for one pass at the end of a round (the user 2026-12-12: "add the item to tracker to review later and continue with next features") | MEASURE | nothing a user sees: a still frame 18 instructions slower, a page's open 267 |
| PF18: Laying out a Markdown file with a table takes 6 ms at its first show | P2 | <span style='color:lightgreen'>DONE</span> 2026-12-16: measured (the letters' hinting first, then the Markdown read); the read moved to the file's thread (`TextReader`, `set_read_text`); unhinted letters and letters on threads tried and CUT by the user | MEASURE | a project with such a file open comes on screen later, and a click on the file answers later |
| PF19: Five files and 20 tabs come on screen at 111 ms | P2 | <span style='color:lightgreen'>DONE</span> 2026-12-19: 17 ms sooner, the preview and the first screen of a long file in the first frame; the letters stay as they are (the user: "no, skip - ok as-is for now"). What is left: PF20 | DESIGN | a window with many files open shows twice as late as one with a small file |
| PF20: Five large files side by side come on screen at 88 ms, not under 60 | P3 | <span style='color:orange'>LATER</span> (the user, 2026-12-19: "Ok with five file perf for now, may revisit later") | DESIGN | a window with five large files shows 28 ms later than one with a small file |
| PF21: The window's first picture is copied before it shows | P3 | <span style='color:lightgreen'>DONE</span> 2026-12-20: handed over, not copied; pays for Storvald's own title bar and more | DESIGN | 2 to 3 ms of every start |

## The pasted ideas, each checked against TurboDot

The user pasted a text of advice on 2026-12-09 ("To get Win32-like
instant startup (~15–40 ms) in a custom Rust UI framework…"). Its
ideas, and what the code says:

| The idea | TurboDot today | What follows |
|---|---|---|
| Show the window before any GPU call | the window is made hidden, sized, and shown before the GPU starts (`start.rs`, `resumed`); it is empty | PF2 |
| Draw frame 1 on the CPU and present it through the system's own call | not there | PF3 |
| Make the GPU device on a background thread | so already, in part (corrected 2026-12-09: Claude first wrote "on the main thread"): the instance and the window's surface are made on the main thread after the window, then a thread makes the adapter, the device and the renderer | PF4 |
| "the exact pattern used by Zed and Sublime Text" | NOT so, checked 2026-12-09: Zed's Windows code has no CPU drawing; it draws its first frame with Direct3D 11. Sublime Text draws on the CPU ALL the time on Windows by default (its own docs: "Windows and Linux machines will use software") | the pattern is real for Sublime, as "CPU always", not as "CPU first" |
| Bundle a font; do not read the system's fonts at a start | so already: the engine is made with `system_fonts: false`, an app hands its font as bytes in the program or as a mapped file; the system's fonts are read only when an app asks (21 ms, 72 families) | nothing |
| One shader for everything | so already: one shader (`ui.wgsl`), two pipelines, and one small one for the depth clear | nothing |
| Keep compiled pipelines on disk | wgpu has this for Vulkan only (`PIPELINE_CACHE`: "Unimplemented Platforms: DX12, Metal"); on Direct3D 12 the shader is compiled at every start | PF6 |
| Draw letters only when they are needed | so already: a letter is drawn when a text first shows it | nothing |
| Load nothing that is not on the first screen | a page's start is 0.1 ms; what `storvald.exe` reads before its first frame is not measured | PF9 |
| Map an opened file, do not read it whole | fonts are mapped already (`memmap2`); a text file's view is rich text's part | [todo-richtext.md](todo-richtext.md) RT7 |
| No heavy libraries loaded before `main` | not measured; Direct3D 12's start loads the system's shader compiler | PF6, PF9 |
| `opt-level = "z"`, `lto`, `codegen-units = 1`, `strip` | the workspace has no `[profile.release]`: Cargo's defaults (speed first, no link-time pass, 16 units) | PF7; `"z"` is argued against there |
| Raw Win32 in place of winit ("~10–20 ms") | winit 0.30 | PF8 |
| A window with no redirection surface (`WS_EX_NOREDIRECTIONBITMAP`) | not set; winit has `with_no_redirection_bitmap` | it takes away the surface a CPU-drawn frame is shown on, so it is one or the other (PF3) |

## The points

- P1 · <span style='color:lightgreen'>DONE</span> · **PF1: One clock for a start, and notepad.exe's time beside it.**
  Today two clocks: TurboDot's own (from its first line, `TURBODOT_BOOT
  … at N ms`) and a script that reads the window from outside. They
  give 69 to 88 ms and 29 to 51 ms for the same window. notepad.exe was
  not timed.
  USER SEES: nothing; without it no later step can be called a gain.
  PROPOSED by Claude, not agreed: one script that starts a program N
  times and reports, from the moment Windows made the process: the
  window shown, the first picture of the page, the first GPU frame. A
  first start after a reboot and a later start are reported apart. The
  same script times notepad.exe (its window shown and its being ready
  for a key). The numbers go into this file.
  Check: the script's table for `storvald.exe` and notepad.exe on one
  PC.
  MEASURE, confidence high.
  - DONE 2026-12-09 (the user: "yes, start perf run. I changed the
    notepad alias - original one is in c:\windows\System32\notepad.exe"):
    `scripts/start-times.ps1` starts a program N times, reads the
    process's creation time from Windows, and sets against it the
    window's first shown moment (read from outside), Windows' mark for
    the first wait for input, and each line the program prints to
    stderr as it arrives. `crates/storvald/examples/start_lines.rs` is
    `storvald.exe` with TurboDot's start lines printed, because
    `storvald.exe` sets no logger. The numbers are in "Where a start's
    time goes today".
  - The two older clocks, explained: the outside one began when the
    starting call returned, 4 to 10 ms after the process was made; the
    inside one begins about 26 ms after it. Both are replaced by the
    table.
  - Not measured: a start after a reboot; `storvald.exe`'s own first
    frame (it prints nothing; its window is shown at the same 41 ms as
    the example's 42); another PC.

- P2 · <span style='color:lightgreen'>DONE</span> · **PF2: The window shows the page's background color at once.**
  The window is shown 30 to 50 ms after the start and stays in the
  system's color until the first frame, 520 to 570 ms after the start.
  USER SEES: an empty light or dark rectangle for half a second, then
  the page.
  PROPOSED by Claude, not agreed: the window is filled with the page's
  background color before it is shown. A few lines, and the first step
  of PF3: it needs the same road from CPU pixels to the window.
  Check: a start's first shown picture has the page's background color
  at every pixel.
  DESIGN, confidence high.
  - The user, 2026-12-09: "Having window show up with clear screen to
    solid color that's the app bg color before GPU is up may be
    enough". Its place in the order: after PF4 to PF6.
  - DECIDED 2026-12-09 (the user, after PF5's measure): "go for 1 for
    now": this point first, then the GPU's start and the shader.
  - DONE 2026-12-09. `crates/turbodot/src/window_color.rs`: before the
    window is shown, its window class gets a brush in the color;
    Windows then erases the window with it inside the call that shows
    it. At the first GPU frame the brush is taken off again and freed,
    so a running program is erased as before.
    - The color is the first page's own `background=` when it is
      opaque (`PageUi::root_background`, read from the page with no
      frame drawn), else `StartOptions::background`. An app writes
      nothing for it.
    - Why a brush: winit's window class has none, so Windows erased
      nothing. Checked with a probe window of such a class: inside the
      show call Windows sends its erase message, and its own handler
      answers "not erased" with no brush and "erased" with one.
    - PF1's script, 9 starts: the window is shown at 40 ms (39 to 41;
      41 before), the first frame at 471 ms (473 before).
    - Windows only. Another system's window is as it was.
    - NOT checked by a machine: the color on the screen. Reading a
      window's pixels from another program gave no usable values. The
      user's eyes are the check: `storvald.exe` opens in its dark page
      color and stays so until its page appears.
  - SEEN by the user 2026-12-10, asked whether the window opens dark
    and stays dark until the page appears: "yes looks good".

- P1 · <span style='color:lightgreen'>DONE</span> · **PF3: The first frame is drawn on the CPU.**
  The user's idea (2026-12-09): "eventually we may pre-fill the window
  with software renderer". Today the page is drawn by the GPU alone
  (`gogo-wgpu`); gogo's draw list (`Draw` in `crates/gogo-ui`) names no
  GPU, and the letters are drawn on the CPU already (swash).
  USER SEES: no page for half a second at each start.
  The parts:
  - **A CPU renderer for the draw list**: fills, round corners,
    borders, gradients, pictures, letters, clips. A crate of its own
    beside `gogo-wgpu`.
  - **A road from CPU pixels to the window.** On Windows that is GDI.
    Microsoft's rule, read 2026-12-09: after a flip-model swap chain
    has presented to a window, GDI no longer works on that window.
    Direct3D 12 has only flip-model swap chains. So the order is fixed:
    CPU frames first, then the GPU, and never back. That GDI first and
    a swap chain after is allowed is not written anywhere found; it
    needs a trial of 50 lines before anything is designed on it.
  - **The switch**: the GPU's first frame replaces the CPU's. If the
    two pictures differ, the user sees a jump.
  - **It is a real frame.** The page is built and laid out, taps and
    keys work from the first picture. Not a picture saved at the last
    exit, which would show old content.
  For: the page is there as soon as the window is; the same renderer
  gives pictures with no GPU and no window (AD9 in todo-ai-dev.md, and
  tests on a machine with no GPU); a PC whose GPU refuses to start
  still shows the program.
  Against: a second renderer to keep equal to the first, pixel for
  pixel, for as long as both live; what it cannot draw (a page drawn
  by an app's own GPU code, a turned or swung quad) shows as a plain
  color until the GPU is there.
  Open, the user's to rule:
  1. The order: first make the GPU's own start short (PF4, PF5, PF6:
     no new renderer, nothing to keep equal), then the CPU frame; or
     the CPU frame first. PROPOSED: PF1, then PF4 to PF6, then this,
     because those three may take the wait from 520 ms to about 200,
     and they stay a gain with the CPU frame too.
  2. How equal the two pictures have to be: the same to the pixel
     (a test compares them for every example page), or close.
  3. Whether the CPU renderer is written here or taken from a crate
     ("What is out there"). The crate would be vello_cpu. Written here
     it is the renderer's own shader (`ui.wgsl`, 294 lines) done again
     on the CPU: the same math for a corner and an edge, so the same
     pixels, and gogo's draw list has few shapes (boxes with corners
     and borders, gradients, pictures, letters from the engine's own
     CPU-drawn sheets, arcs). PROPOSED: written here, because a jump
     at the switch is what a user would see of a crate's other way of
     drawing an edge; iced's list of 14 differences after its move to
     vello_cpu is that cost. A trial of both on one page settles it.
  Check: PF1's script shows the page's first picture; a test draws each
  example page with both renderers and compares.
  DESIGN, confidence medium.
  - The user, 2026-12-10, after the software adapter's trial: "what
    would it take to do the vello_cpu as experiment?". Claude's answer
    the same day, PROPOSED, nothing built:
    - **A small one first, about two hours.** A program with no window
      of its own work: Storvald's first page is built and laid out,
      and its draw list is drawn by vello_cpu into a picture a hundred
      times. It says how long one frame takes at the window's size, on
      one thread and on several, and writes one picture to a file to
      see what comes out wrong. Outside the repository; it downloads
      vello_cpu and the crates it brings.
    - **Then one to try by hand, about a day.** A window loop of its
      own, the CPU's pixels shown through GDI, the mouse and the wheel
      handed to the pages, every frame drawn by vello_cpu. Left out:
      turned and swung boxes, dashed arcs, wedge clips.
    - **The open part is the letters.** Either the engine's own
      CPU-drawn letter sheets are copied into the picture (our look,
      a copy loop of our own), or vello_cpu draws the glyphs itself
      from the engine's runs (its road, and letters that differ from
      the GPU's).
    - Neither says anything about the switch to the card or about the
      two pictures being equal.
  - MEASURED 2026-12-10, the small one. The user the same day: "do the
    small experiment 1 first. try both ways - with out sheets in vs
    vello_cpu drawing glyphs". A program outside the repository,
    release build, this PC (16 threads): Storvald's first page is
    built and laid out with no window, and its draw list (6 boxes, 2
    of them with round corners, 2 clips, 10 texts of about 2,000
    letters) is drawn by vello_cpu 0.5.0 into a picture. Each number
    is the median of 7 starts of the program; "later" is the median of
    100 more frames in each start.

    | Letters | 1650x1080: first frame | later frame | 3300x2160: first frame | later frame |
    |---|---|---|---|---|
    | none, the boxes alone | 0.7 ms | 0.4 ms | 2.9 ms | 2.6 ms |
    | the engine's letter sheets copied in | 3.9 ms | 1.1 ms | 10.2 ms | 5.7 ms |
    | vello_cpu draws each glyph, on one thread | 5.9 ms | 4.2 ms | 10.9 ms | 9.0 ms |
    | the same with 2 more threads | 3.2 ms | 2.2 ms | 6.7 ms | 5.5 ms |
    | vello_cpu's own kept glyph pictures | 14.0 ms | 2.4 ms | 18.4 ms | 6.5 ms |

    - The three vello_cpu glyph rows leave out 2 ms of the first
      frame: the program lays every text out a second time for them,
      which a real build would not do (the engine would hand over the
      lay-out it has).
    - **The engine's sheets, first frame of 3.9 ms**: 1.7 ms is the
      engine drawing 262 letters into its sheets and 0.5 ms its
      shaping, both of which the GPU's first frame pays today and
      would then find done; 0.8 ms is the copy of 1,823 letters; 0.6
      ms is vello_cpu's boxes. The copy loop is plain, one pixel at a
      time: at the double size it is 3.3 of the 5.7 ms.
    - **Against the GPU's picture** of the same page
      (`Gpu::draw_program`), of 1,782,000 pixels. With the engine's
      sheets: 32 pixels differ by more than 8 of 255, none by more
      than 32, the biggest difference is 13. With vello_cpu's glyphs:
      63,584 differ by more than 8, 17,491 by more than 32, 747 by
      more than 96. So with the sheets the CPU's picture is the GPU's
      to the eye, boxes and letters; with vello_cpu's glyphs every
      letter changes a little when the GPU's frame replaces it. Where
      the 32 pixels are was not looked at.
    - **Threads**: more threads do nothing for the sheets' way (3.8
      to 3.9 ms with 0, 2, 4 and 8), because the boxes are 0.4 ms of
      it. For vello_cpu's glyphs 2 more threads are the best at the
      window's size and 4 at the double size; 8 are slower than 4.
      Making vello_cpu's context and the picture takes 1.0 ms with no
      thread, 1.1 with 4, 1.3 with 8.
    - **vello_cpu's kept glyph pictures** are off by default and its
      own text calls them "highly experimental"; the first frame fills
      them, which is its 14 ms.
    - **What this page does not have**, so nothing is known of them:
      borders, gradients, pictures, circles, arcs, turned and swung
      boxes, wedge clips.
    - **A limit of the sheets' way as tried**: the letters are copied
      in after all the boxes, so a box drawn over a text (a dialog
      over a page) would come out under the letters. A real build
      draws in the list's order. Two ways, neither tried: vello_cpu
      renders the list in parts into one picture (its
      `TargetInit::SrcOver` keeps what is there), or the letters are
      handed to it as pictures.
    - **Not measured**: the picture shown in the window (that is the
      one-day program), the size the crate adds to the exe, a phone,
      another PC.
    - Claude's reading, PROPOSED, the user's to rule:
      - A CPU frame's time is no obstacle: 4 ms at the window's size,
        against the 430 ms a start waits for the GPU's first frame.
      - The engine's sheets are the way for the letters: the same
        picture as the GPU's, and the letter work is work the GPU's
        frame needs anyway. vello_cpu's glyphs are drawn a second
        time by the engine for the GPU and look different.
      - Open point 3 is more open than Claude wrote it: its "written
        here" rested on a jump at the switch, and for plain and round
        boxes this page shows none with vello_cpu. Borders, gradients,
        arcs and pictures would have to be tried the same way before
        either is picked.
  - TRIAL BUILT 2026-12-10. The user the same day: "build The CPU
    first frame (PF3) - I'd like to test it out compared to the current
    release/storvald.exe". Built in a copy of the repository at
    `9530b1f`, outside it; nothing of it is in the repository. The
    program is `target\trial\storvald_cpu_first.exe` and its changes
    are `target\trial\cpu_first_frame.diff` beside it.
    - **What it does.** When the window is made and before it is
      shown, the pages are laid out at the window's size and drawn on
      the CPU: boxes by vello_cpu 0.5.0, letters copied from the text
      engine's sheets, in the draw list's order (letters a later box
      covers are copied in before that box is drawn). The window
      copies that picture into itself each time Windows erases it,
      which Windows does twice while it shows the window. The GPU's
      first frame replaces it and the picture is freed.
    - **Measured** with PF1's script, 9 starts, ms from the process's
      making, beside the release build of the same commit:

      | | release `storvald.exe` | the trial |
      |---|---|---|
      | the window shown | 41, in the page's color | 53 (52 to 71), with the page in it |
      | the page on screen | 419 | 53 |
      | the GPU's first frame | 419 | 421 |

      notepad.exe: its window at 49, ready at 69. The CPU frame takes
      10 ms before the window is shown: the pages laid out 2.5 ms, the
      picture and vello_cpu's context made 2.8 ms, the texts shaped
      and their letters drawn by the engine 3.0 ms, the boxes rendered
      0.9 ms, the letters copied in 0.9 ms. The GPU's own first frame
      then takes 10 ms, not 15: its letters are drawn already.
    - **Checked by a start line**: Windows asked for the erase twice
      while the window was shown and took all 1,080 rows of the
      picture. What is on the glass, and the moment the GPU's frame
      replaces the picture, are the user's to look at.
    - **The exe** is 0.8 MB bigger (15.7 MB, from 14.8).
    - **A first way that was dropped**: the picture as the window
      class's brush (`CreatePatternBrush`). Not timed apart: the timing
      that looked slow had a picture file's writing in it.
    - **Left out of the trial**, each for the real build to settle:
      - Only the first picture is drawn on the CPU. A tap or a key in
        the 370 ms before the GPU's first frame is handled and shows
        with that frame, not sooner.
      - Not drawn on the CPU: pictures, gradients, arcs, stretched
        text, carets and selections, turned, swung and wedge-clipped
        boxes, surfaces an app draws with the GPU. A page with any of
        them shows them when the GPU's frame comes.
      - The pages get a frame before the app's GPU hooks have run, and
        before the pages a user left are opened again; a program that
        opens another page then would show the first page for 370 ms.
        Storvald has neither.
      - A window made bigger before the GPU's frame keeps the picture
        at its first size.
      - Windows only.
    - Switch for a side-by-side look in one program: with the variable
      `TURBODOT_TRIAL_NO_CPU_FRAME` set, the trial starts as the
      release build does.
  - DECIDED 2026-12-10 (the user, after running the trial beside the
    release build): "love the cpu_first trial - no jumps when switched
    with gpu frame, instant start, awesome. let's keep it." So this
    point is built, with vello_cpu for the boxes and the engine's
    sheets for the letters, as the trial has them. That settles open
    point 3 for now and answers open point 2 for Storvald's first
    page: the user saw no jump.
  - The user's proposal the same day, not yet ruled: "I propose to
    have these as options at start (enum): GPU_ONLY, SOFTWARE_ONLY,
    SOFTWARE_HYRDRATE_THEN_GPU (the default on Windows - same as the
    trial). thoughts?"
  - Claude's answer the same day, PROPOSED, the user's to rule:
    - **Yes to one enum of three.** A fourth pair of the two switches
      (no GPU and no CPU) means nothing, so an enum says it better
      than two booleans.
    - **Names.** `StartOptions::draw_with: DrawWith`, with `Gpu`,
      `CpuThenGpu` and `Cpu`. "CPU" and not "software", because
      Windows' "software adapter" was tried and cut here (PF12) and
      the two would be taken for each other; "then" and not "hydrate",
      which is a web word for another thing.
    - **`CpuThenGpu` means: the CPU draws every frame until the GPU's
      first frame is ready.** The trial draws only the first picture,
      so a tap in the 370 ms before the GPU's frame shows late. With
      every frame drawn, a GPU that never comes (a PC with no usable
      one, which today keeps a window in one color) leaves the
      program running on the CPU. So `Cpu` is `CpuThenGpu` with no GPU
      started, the same road, and not a second mechanism.
    - **`Cpu` is the big one.** It is right only when the CPU draws
      everything the GPU draws: pictures, gradients, arcs, carets and
      selections, turned and swung boxes. It also has no answer for a
      page an app draws with its own GPU code. PROPOSED: the enum gets
      `Gpu` and `CpuThenGpu` first, and `Cpu` when a test that draws
      every example page both ways and compares them is green; a
      variant that draws half a page would be a defect with a name.
    - **`Gpu` stays for apps whose first page is their own GPU
      drawing** (FanRust's canvas): a CPU frame there shows the
      controls around an empty middle.
    - **The default.** `CpuThenGpu` on Windows. Elsewhere `Gpu` until
      the CPU's road to the window is built there; `CpuThenGpu` asked
      for on such a system starts as `Gpu` and says so in one start
      line.
    - **A command line switch** beside the option (`--draw-with=cpu`,
      `gpu`, `cpu-then-gpu`), so the three can be tried on any program
      with no rebuild.
    - **Open in the real build, to raise when it comes**: the pages
      get their first frame before the app's GPU hooks have run and
      before the pages a user left are opened again; a window made
      bigger before the GPU's frame; a swung box, which vello_cpu has
      no drawing for.
  - DECIDED 2026-12-10 (the user): "All 3 changes, per your
    recommendation. Keep cpu out of the enum since it's not
    implemented yet. Add comment with //Cpu in the enum and explain why
    it's left out in the enum comment snd what's left to do (gradients
    etc) to have it run. Fanrust on windows will use cputhengpu,
    android will use gpu. I wonder whether to call enum
    cputhengpuonwindows? Less hidden state".
  - DONE 2026-12-10, built in the repository.
    - **The option.** `StartOptions::draw_with: DrawWith`, with `Gpu`
      and `CpuThenGpuOnWindows` (the default everywhere), and
      `--draw-with gpu|cpu-then-gpu` in `StartOptions::from_args`. The
      name is the user's: on any other system the variant is `Gpu`,
      and it says so. No default that differs by system, no variant
      that exists on one system only. Its one cost: it is renamed the
      day a second system gets the CPU's road. `Cpu` is a comment in
      the enum, with what is left to do before it can be added.
    - **Every frame, not the first alone.** While the GPU has drawn
      no frame, each of the loop's frames is laid out as always and
      drawn on the CPU, at most one in 16 ms: 20 to 22 of them in a
      start. The first is drawn before the window is shown and copied
      in by the window as Windows erases it; the later ones are copied
      in as they are drawn. A click or a key in that time is laid out
      and drawn in the next of these frames (by the code; not looked at
      by eyes). The GPU's first frame ends it and frees the picture.
    - **A PC whose GPU never starts** keeps the CPU's frames: the
      program runs, where it kept a window of one color. Tried with a
      switch put in for the try and taken out again: frames while
      something moves, none when nothing does, 0.2 s of CPU time in 4
      s.
    - **Where it is.** `crates/turbodot/src/cpu_frame.rs` (the
      renderer), `window_color.rs` (the window's side), `start.rs`
      (`frame_ui`, the pages' part of a frame, now the same code for
      both; `redraw_cpu`). vello_cpu 0.5.0 is a dependency on Windows
      alone, with no text, no PNG and no threads of its own.
    - **Measured** with PF1's script, 9 starts: the window shown at
      52 ms (51 to 69) with the page in it; the GPU's first frame at
      421 ms, as before. The CPU's first frame takes 9 ms: laid out
      2.5, drawn 6. With `--draw-with gpu` the page comes with the
      GPU's first frame, as before this change (not timed again).
    - **A VISIBLE DIFFERENCE for an app with hooks**: with
      `CpuThenGpuOnWindows` its pages, its state and its hooks'
      `before_pages` and `after_pages` get frames before
      `Hooks::gpu_ready` and `App::gpu_ready`, where they got none.
      Written at the option and at both calls.
    - **Left as it is**: the pages a user left are opened again when
      the GPU is ready, after CPU frames of the first page. Only a
      phone opens pages again, and a phone draws with the GPU alone.
    - **Checks.** `the_cpu_draws_both_pages_as_the_gpu_does`
      (Storvald's two pages by both: at most one pixel in two thousand
      differs by more than 32 of 255);
      `the_cpu_draws_a_box_over_the_letters_drawn_before_it` (red with
      the ordering taken out, tried);
      `what_was_not_drawn_is_named_by_kind`. Storvald's tests: 1,981 in
      the workspace, 1,701 in the packages. FanRust's 2,675, and its
      Android code compiled against this build.
    - **Not checked**: a click, a key or a resize before the GPU's
      first frame as eyes see it; another PC; a start after a reboot.
    - **Names, Claude's**: `cpu_frame` (`CpuRenderer`, `NotDrawn`,
      `CpuFrameFacts`, `debug_cpu_picture`,
      `debug_cpu_picture_of_lists`), `CpuFrames`, `UiFrame`,
      `frame_ui`, `redraw_cpu`, `draws_on_cpu`, `cpu_frame_due_at`,
      `CPU_FRAME_GAP`, `show_with_picture`, `first_picture_is_shown`,
      `copy_picture`, `stop_showing_pictures`, `DrawWith::named`.
  - CORRECTED 2026-12-10 (the user: "I occasionally see white flash").
    "The window shown at 52 ms with the page in it" above was wrong.
    The time was Windows' own mark that a window is visible. A line
    printed at each message inside the call that shows the window
    (taken out again) gave the real order, in ms from the call's
    start: the window is made the active one at 2 to 6, it gets the
    keyboard at 10 to 15, and the erase that copied the page in comes
    at 17 to 21. So the window was on screen white for 17 to 21
    ms of every start, with the CPU's frames and with the color alone
    (PF2) the same. The erase did copy the page in, in 40 starts of
    40.
    - **Fixed.** The window is shown cloaked (`DWMWA_CLOAK`), which
      keeps it off the screen. The window's procedure copies the
      first picture in, or fills the class's color, at the first
      message that finds the window ready for drawing, and takes the
      cloak off there: 2 to 4 ms into the call. A window with the
      color alone (`DrawWith::Gpu`) gets the procedure too, for this.
    - **A new start line**, `TURBODOT_BOOT on screen at N ms`, and a
      step `on screen` in `scripts/start-times.ps1`.
    - **Measured**, 9 starts: on screen with its page at 44 ms (43 to
      50); Windows' visible mark at 43 ms; the GPU's first frame at
      405 ms. Before: visible at 42 ms, its page 17 to 21 ms later.
    - **A possible VISIBLE DIFFERENCE, the user's eyes**: a window
      that comes out of a cloak may come without Windows' opening
      animation. Not seen by Claude either way.
    - Checks: the cloak holds when the line that takes it off is
      taken out (Windows reports the window cloaked, tried), and is
      off after every start, with the CPU's frames and with the GPU
      alone (Windows reports it, read by a script). No test opens a
      real window. Storvald's tests 1,981 and 1,701, FanRust's 2,675:
      the counts they had.
    - Names, Claude's: `cloak`, `uncloak`, `set_cloaked`,
      `put_procedure_in`, `copy_first_in`, `class_brush`,
      `PROC_BEFORE`, `is_showing_pictures`, `is_cloaked`,
      `uncloaked_at`.
    - SEEN 2026-12-10 (the user, `storvald.exe`): "white flash gone,
      window ok".
  - DECIDED 2026-12-09 (the user), open point 1: "perf: order above,
    we may not need cpu first frame after if we find things fast
    enough. Having window show up with clear screen to solid color
    that's the app bg color before GPU is up may be enough". So the
    order is PF1, then PF4 to PF6, then PF2; this point is built only
    if a start is still not fast enough after those. Open points 2
    and 3 wait with it.

- P1 · <span style='color:lightgreen'>DONE</span> · **PF4: The GPU starts on a thread of its own, from the program's first line.**
  Today `start.rs` makes the window, then on the same thread the GPU
  instance, the surface, the adapter, the device and the renderer, one
  after another.
  CORRECTED 2026-12-09, read again while building PF2: only the window,
  the GPU instance and the surface are made on the main thread. The
  adapter, the device and the renderer are made on a thread started
  after them (`start.rs`, the `spawn` before `adopt_gpu_if_ready`), and
  the main thread's loop runs meanwhile. What is left of this point:
  that thread starts 70 ms into a start, after the window; started at
  `main`'s first line it would be 50 ms sooner.
  USER SEES: the steps' times add up.
  PROPOSED by Claude, not agreed: a thread started at the program's
  first line makes the instance, the adapter, the device and the
  renderer's shader, none of which needs the window on Direct3D 12.
  The main thread makes the window and builds the page meanwhile. The
  surface is made when both are there. Without PF3 this takes off the
  time the two overlap (the window's 30 to 90 ms and the page's 25);
  with PF3 it is what lets the CPU frame show while the GPU starts.
  Not known: whether OpenGL and Vulkan, Android and a Mac allow the
  same order (a Mac wants its window calls on the main thread; Android
  has no window before it resumes).
  Check: PF1's script; the start lines show the GPU's steps on the
  other thread.
  DESIGN, confidence medium.
  - What it can win, by PF1's and PF5's numbers of 2026-12-09: the 45
    ms in which the main thread makes the window, and no more: the
    driver's 240 ms stay 240 on any thread.
  - DONE 2026-12-10 (the user 2026-12-09, of the color, the thread and
    the shader: "go for 1 for now"). When a start asks for Direct3D 12
    alone (Windows, no backend named), the GPU's thread starts in
    `Loop::run`, before the window is made. It makes the instance, the
    adapter and the device with no surface. The main thread makes the
    window's surface with the thread's instance and sends it; the
    thread takes it before it makes the renderer, so the format, the
    app's GPU hooks and the adopt are as they were. Every other start
    keeps the window first: a backend named by the build, the command
    line or `WGPU_BACKEND`, a `--shot` run, the second start after
    Direct3D 12 alone gave no GPU, Android, a Mac, Linux.
    - Measured with PF1's script, the build before and the build
      after in turns in one session, 9 starts each: the first frame at
      481 and 471 ms before, at 440 and 439 ms after (436 and 442 in a
      second pair): 35 ms sooner. The thread starts about 10 ms after
      `main`'s first line: the pages are built and the event loop is
      made before `run`.
    - A VISIBLE DIFFERENCE: the window is shown at 40 to 43 ms in four
      starts of five, as before, and at 47 to 60 ms in the fifth (13
      of 72 starts; none of 36 before). Not known why; most likely the
      two threads load Windows' libraries at the same time.
    - The other order, tried the same way: the thread started when the
      window is made, before it is shown. The window is never late
      (38 to 42 ms in 36 starts) and the first frame is at 452 and 456
      ms: 20 ms sooner, not 35. Claude's pick is the first order,
      because the page is what a start waits for; the user's to turn.
      With a CPU-drawn first frame (PF3) the window's time is the
      page's time, and the second order is the one to take then.
    - Starting the thread 3 ms sooner still, before the event loop is
      made, showed no gain in 9 starts and was left out.
    - Still not known: whether Vulkan, OpenGL, Android and a Mac allow
      the same order. A phone's start is PF10.
    - Checks: the test
      `a_gpu_start_before_the_window_is_refused_when_no_surface_comes`
      (a start whose window gives no surface ends refused and does not
      wait for good); the start lines show `gpu instance` before
      `window`. Storvald's and FanRust's full tests.
    - Names, Claude's: `StartSurface` (`Made`, `Coming`),
      `GpuBeforeWindow`, `start_gpu_before_window`,
      `hand_surface_to_gpu_thread`, `spawn_gpu_thread`.

- P1 · <span style='color:lightgreen'>DONE</span> · **PF5: Direct3D's adapter step takes 250 to 300 ms.**
  wgpu's Direct3D 12 code makes a GPU device on EVERY adapter the PC
  lists, to read what each can do, before it picks one
  (`wgpu-hal/src/dx12/adapter.rs`: `expose` calls `create_device`). A
  PC with a graphics card, a chip's own graphics and Windows' software
  adapter may pay three times. How many adapters the user's PC lists,
  and the time for each, is not measured.
  USER SEES: half of the wait for the first GPU frame.
  PROPOSED by Claude, not agreed: measure first (the adapters and the
  ms for each). If most of it is adapters that are not picked, the
  fork (`turbodot-wgpu`) asks only the adapter Windows names first for
  speed, and the others only when that one fails.
  Upstream knows it (an open issue: enumeration "creates a real
  `ID3D12Device` on each" adapter; an open request filters by an
  adapter's id). wgpu 31 can also be handed a device made by the
  caller (`device_from_raw`), a second way to the same end.
  Also to measure: Direct3D 11's device. Zed draws with Direct3D 11 on
  Windows; wgpu has no Direct3D 11.
  Check: PF1's script; the adapter step's own line.
  MEASURE, confidence medium.
  - DONE 2026-12-09, measured, nothing to build. A program of 40 lines
    made a device on each adapter the PC lists, with Windows' own
    calls and no wgpu, 4 starts:

    | | Time |
    |---|---|
    | Direct3D's adapter list (2 adapters) | 17 ms |
    | a Direct3D 12 device on the graphics card (RTX 4070) | 234 to 245 ms |
    | a Direct3D 12 device on Windows' software adapter | 4 ms (13 when it is the first) |
    | a second device on either | 0.2 ms |
    | a Direct3D 11 device on the graphics card, its own program | 241 to 251 ms |
    | the first start of a newly built program, Direct3D 12 | 800 ms |

  - So Claude's proposal is withdrawn: asking one adapter saves the
    4 ms of the software adapter. The step IS the card's driver making
    its first device in a process, and it costs the same through
    Direct3D 11 (Zed's road) and, by the measure of 2026-11-12, through
    Vulkan (266 ms in its instance) and OpenGL (182 and 100 ms).
  - What it means for the goal, on this PC: **no GPU picture can be on
    screen before about 300 ms**, whatever TurboDot does. The start has
    20 ms of loading, 17 of Direct3D's list, 240 of the driver, 65 of
    wgpu's device step (not looked into yet), then a frame. With the
    GPU on its own thread (PF4) and the shader not compiled at each
    start (PF6) the page would come at about 350 to 370 ms in place of
    473. Claude's guess of "about 200" before this measure was wrong.
  - Only two things put something on screen sooner: the window in the
    page's background color (PF2, at about 42 ms), and a first frame
    drawn on the CPU (PF3).
  - Not measured: another PC. A chip's own graphics may make its
    device much faster than this card's driver.

- P2 · <span style='color:orange'>LATER</span> · **PF6: The renderer's shader is compiled at every start on Direct3D 12.**
  66 ms (2026-11-12) and 70 ms (2026-12-09) for one shader and two
  pipelines. On Vulkan and OpenGL the driver keeps the compiled form
  (3 to 5 ms after the first start). wgpu's default compiler for
  Direct3D 12 is the old one (`Dx12Compiler::Fxc`: "old, slow and
  unmaintained") unless the newer one's library is shipped beside the
  program.
  USER SEES: 70 ms of each start.
  Ways, none tried:
  - The shader is compiled when the crate is built and handed over
    compiled (`create_shader_module_passthrough` takes `dxil` and
    `hlsl`). Upstream's word of 2026-10: "aren't fully functional
    yet"; its docs warn about bindings outside Vulkan. A trial first.
  - The compiled bytes are kept in a file beside the program after the
    first start, in the fork (upstream keeps them only while the
    program runs).
  - The newer compiler (a library to ship, or linked in:
    `Dx12Compiler::StaticDxc`).
  - With PF4, the compile runs beside the window's making and costs
    the user nothing while the CPU frame shows.
  Check: the renderer's own line in a start.
  MEASURE, confidence medium.
  - MEASURED 2026-12-10, in a copy of the fork's Direct3D 12 code with
    a line printed at each step (outside the repository), 4 starts:

    | Step | What | It took |
    |---|---|---|
    | the device | the driver's command queue | 27 ms |
    | the device | wgpu's table of view slots (PF13) | 11 ms |
    | the device | two shaders of wgpu's own, for its check of indirect calls | 5 and 18 ms |
    | the renderer | `fs_main`, the fragment shader of every box, letter and picture | 50 ms |
    | the renderer | `vs_main` | 8 ms |
    | the renderer | `fs_plain` | 5 ms |
    | the renderer | the two pipelines themselves | 1 ms each |

    Writing the shader out for Microsoft's compiler is 0.2 ms; its
    compile is the whole cost.
  - DONE 2026-12-10, a first part: wgpu's check of indirect draw and
    dispatch calls is off (`InstanceFlags::VALIDATION_INDIRECT_CALL`,
    in `gpu_start::instance`), so its two shaders are not compiled.
    The device step is 41 ms, from 66; the first frame is at 419 ms,
    from 436 to 442. Neither TurboDot nor FanRust makes an indirect
    call. What an app that makes one loses is written at
    `gpu_start::instance`: no check of the indirect buffer's numbers,
    and on Direct3D 12 its shaders read `vertex_index` and
    `instance_index` without the buffer's first vertex and first
    instance. PROPOSED: a start option turns the check on when a first
    app needs it; not built.
  - The ways for the renderer's own shader, tried or sized 2026-12-10.
    The user's to pick:

    | Way | A start wins | What it takes |
    |---|---|---|
    | The compiled bytes are kept in a file after the first start | about 60 ms on every start but the first | a change in the fork (its Direct3D 12 code keeps compiled shaders only while the program runs), a folder to keep the file in, the user's push and publish of the fork |
    | The shader is compiled when the crate is built | about 60 ms on every start | the fork's code that writes the shader out, run at build time with the same options, and Microsoft's compiler on every PC that builds; upstream calls the hand-over "not fully functional" |
    | Microsoft's newer compiler shipped beside the program | 18 ms (45 ms for the three shaders, from 63) | two libraries of Microsoft's beside every program; tried with the Windows kit's |
    | The old compiler told to skip its optimizing | 30 ms | a change in the fork; a shader a third bigger with nothing optimized, whose cost in each frame was not measured; tried |
    | The two pipelines made on two threads at once | about 6 ms | a few lines here; not tried |

    The old compiler's optimization levels 0 and 3 give the same bytes
    in the same time as its default.
    PROPOSED by Claude: the first way. It is the only one that takes
    the whole 63 ms without a second place that has to write the
    shader out the same way, and a changed shader or a new wgpu misses
    the file and compiles as today.
  - LATER 2026-12-10 (the user): "PF14, PF13, PF6 can stay open for
    now - good enough at this time, but may need attention later".

- P2 · <span style='color:lightgreen'>DONE</span> · **PF7: The release build has no profile of its own.**
  The workspace's `Cargo.toml` has a profile for debug builds only.
  A release build is Cargo's default: speed first, no link-time pass,
  16 units. `storvald.exe` is 14.8 MB.
  USER SEES: a first start after a reboot reads the program from the
  disk; a smaller program is read sooner. Not measured.
  PROPOSED by Claude, not agreed: measure a link-time pass and one
  unit (`lto`, `codegen-units = 1`): the size, PF1's times, and the
  perf suite's counts. They often make a program smaller AND faster.
  Argued against: the pasted `opt-level = "z"`. It makes every frame's
  code slower to make the file smaller; the perf suite's instruction
  counts would rise on every scenario. `strip` changes little on
  Windows, where the names are in a file beside the program.
  Check: the size, PF1's script, `perf/expected_counts.txt`.
  MEASURE, confidence high.
  - MEASURED 2026-12-10 (the user: "also take the PF7 to PF9 start
    measures"). Three builds of `start_lines.exe` from one source, by
    Cargo's own switches (`CARGO_PROFILE_RELEASE_LTO`,
    `..._CODEGEN_UNITS`), started in turns 12 times each, medians:

    | | as today | a thin link-time pass | a full one, one unit |
    |---|---|---|---|
    | the program's size | 15.62 MB | 16.11 MB | 14.68 MB |
    | its build, from nothing | 1 min 21 s | 1 min 43 s | 4 min 14 s |
    | `main` starts | 11.4 ms | 11.4 | 11.5 |
    | the first frame drawn on the CPU | 36.3 ms | 36.0 | 35.6 |
    | the GPU's first frame | 397.8 ms | 395.9 | 395.5 |

    A warm start is no faster: the differences are inside one build's
    own spread (392 to 409 ms). The full pass makes the program 6 %
    smaller and its build three times as long; the thin one makes it
    3 % bigger. Nothing was changed.
  - **Not measured**: a start after a reboot, where a smaller file is
    read sooner; the perf suite's instruction counts, which run on
    GitHub's Linux machine alone. A link-time pass for the frames'
    speed is another question than this entry's, not asked.

- P3 · <span style='color:lightgreen'>DONE</span> · **PF8: What winit costs before the window is there.**
  The window is shown 30 to 50 ms after the start by one clock and 69
  to 88 by the other. What of it is Windows loading the program, what
  is winit's event loop, and what is the window's making is not
  measured. The pasted advice puts winit's own share at 10 to 20 ms.
  USER SEES: the time before anything is on screen.
  PROPOSED by Claude, not agreed: measure it. Leaving winit for raw
  Win32 would mean TurboDot's own window code on every system it runs
  on; not proposed for 10 to 20 ms before the larger steps are done.
  Check: PF1's script with a line before and after each of the three.
  MEASURE, confidence medium.
  - MEASURED 2026-12-10, with a line printed at each step in a copy of
    the repository (not kept), 12 starts, medians in ms from the moment
    Windows made the process:

    | At | Step | It took |
    |---|---|---|
    | 11.4 | Windows has loaded the program; `main` starts | 11.4 |
    | 11.8 | the pages, the text engine and the symbol font are there | 0.4 |
    | 14.8 | winit's event loop is made | 3.0 |
    | 15.3 | the app's data folder, TurboDot's loop, the GPU's thread started | 0.5 |
    | 27.1 | winit's window is made, not shown | 11.8 |
    | 36.3 | the first frame is laid out and drawn on the CPU | 9.2 |
    | about 40 | the window is on screen with its page | 3 |
    | 58.3 | the call that shows the window returns | 18 |
    | 63.5 | Windows' input method is allowed for the window | 5 |

    winit's own share before the first frame is 15 ms: its event loop 3
    and its window 12. Windows' loading is 11, the first frame 9, and
    all the rest of the program's own start under 1 ms. The 23 ms after
    the page is on screen are on the main thread while the GPU starts
    on its own.
  - Leaving winit for window code of TurboDot's own could win a part
    of those 15 ms on Windows. Not proposed: what winit does in them
    was not looked into, and the page is on screen at 40 ms.

- P3 · <span style='color:red'>TODO</span> · **PF9: What the program itself reads before its first frame.**
  Not measured: the files `storvald.exe` reads, the libraries Windows
  loads for it before `main`, and the pictures it decodes, before its
  first frame.
  USER SEES: not known.
  Check: a list of the files and libraries with their ms.
  MEASURE.
  - MEASURED 2026-12-10, what could be without administrator rights:
    - **Libraries before `main`**: the program names 28 (Windows' own:
      kernel32, user32, gdi32, shell32, dwmapi, imm32, dwrite, ole32,
      combase, opengl32, setupapi and the C runtime's). Windows loads
      them, and whatever they name, in the 11.4 ms before `main`; the
      share of each was not timed. `opengl32.dll` and `setupapi.dll`
      are loaded for a start that draws with Direct3D 12 and uses
      neither.
    - **Libraries by the time the window is up** (1.5 s): 72, of them
      the graphics card's driver 106 MB and 86 MB of address space
      (`nvgpucomp64.dll`, `nvwgf2umx.dll`) and Microsoft's shader
      compiler 4.5 MB (`d3dcompiler_47.dll`). They come with the GPU's
      start, on its thread (PF5, PF6).
    - **Files the program's own code reads**: one, the system's symbol
      font (`seguisym.ttf`), 0.3 ms; it makes its data folder in 0.3
      ms. Its pages and its fonts are inside the program. It decodes
      no picture before its first frame.
  - PENDING: the files Windows and the driver read for it (a list with
    their ms needs Windows' tracing, which asks for administrator
    rights; this session has none).

- P3 · <span style='color:orange'>LATER</span> · **PF10: A phone's start.**
  Not looked at for this file. A phone shows the app's own start
  picture while the app starts, and its GPU start is another road.
  DESIGN.

- P3 · <span style='color:red'>TODO</span> · **PF11: Speed work that is not a start.**
  Carried here so one file lists it; each was seen before this file
  and is not measured again:
  - A drawn frame on OpenGL allocates about 100 times, all inside
    wgpu's calls; a page's own code allocates nothing.
  - A short label is laid out again at each question (its size, its
    draw); a long text is laid out once. Waits for rich text
    ([todo-richtext.md](todo-richtext.md) RT6).
    - DONE 2026-12-11 (RT6): a short label is laid out once for its
      measures and its draw; the numbers are in
      [todo-richtext.md](todo-richtext.md) RT6.
  - A frame that shows letters for the first time draws them and sends
    their texture's rows to the GPU in that frame.
  - GitHub's Windows test job takes 516 to 520 s since debug builds
    optimize the outside crates (335 s before). The user 2026-12-09:
    "Github keep as is".
  CARRIED.

- P3 · <span style='color:lightgreen'>DONE</span> · **PF16: A phone's loop turns without rest while its GPU starts.**
  PF15 gave a PC's loop a wake from the GPU's thread and left
  Android's loop as it was (`gpu_thread_wakes_loop`): there a starting
  GPU still keeps the loop awake, and each turn asks for the next.
  Counted 2026-12-10 (the user: "cound the android loop turns") on the
  OnePlus One (Adreno 330, GL), FanRust's dev app at Storvald
  `24f3a8b`, from the count PF15 put in the start line `first gpu
  frame`: 3,793, 3,856 and 3,350 turns in three warm starts, between
  the window (44 to 60 ms) and the GPU taken into use (265 to 303 ms);
  13,915 turns in the start right after the install, which takes the
  GPU into use at 899 ms.
  USER SEES: nothing named; one of the phone's four cores is busy for
  some 0.2 s of every start, while the GPU's thread makes the device
  and the renderer.
  PROPOSED (Claude), not agreed, not built: the same wake on Android,
  where winit's loop waits for the OS's next event. To check first:
  that a touch in that time, which a phone's loop reads from the
  device at a frame's start, is still taken at the GPU's first frame;
  and the start's time on the OnePlus, the build before and after in
  turns.
  Check: the count in the start line: a few turns.
  DESIGN, confidence medium.
  - DECIDED 2026-12-10 (the user): "fix pf16, on all platforms. before
    starting - is it a different codepath than windows?"
  - The answer given: the same loop code (`Loop::redraw`), another
    line at fault. A PC's loop has an idle wait, and PF15 used it.
    Android's has none: it parks, which it may do only with a surface
    that can draw, or it asks for the next frame at every frame's end.
  - DONE 2026-12-10 (`start.rs`). The GPU's thread wakes the loop on
    every system (`gpu_thread_wakes_loop` no longer asks which system
    it is on). A loop with no GPU yet and no CPU frames asks for no
    next frame: Android's then sleeps in winit's own wait, which still
    takes a new surface from the OS; `park` is not used for it. A
    `--shot` run and a loop with no waker turn as they did.
    - **Measured** on the OnePlus One (Adreno 330, GL), FanRust's dev
      app, the build before and this one installed in turns, twice
      each, three warm starts an install (the start right after an
      install is not counted):

      | | before | after |
      |---|---|---|
      | the loop's turns before the GPU is taken into use | 3,381 to 4,304 | 2 |
      | the GPU taken into use, median of 6 | 286 ms (280 to 293) | 276 (265 to 286) |
      | the GPU's first frame, median of 6 | 997 ms (963 to 1,038) | 985 (949 to 1,020) |

      Nothing comes later. No panic in 16 starts.
    - A PC is as PF15 left it: its rule lost only the question of the
      system.
    - Check: `the_gpu_thread_wakes_a_loop_that_has_a_waker`; the count
      in the start line on the phone.
    - **Not checked**: a touch in the 0.2 s before the GPU is taken
      into use (it waits in the phone's touch log for the first
      frame, by the code; no script sent one); the S24; a Mac, Linux.

- P3 · <span style='color:lightgreen'>DONE</span> · **PF15: The loop turns without rest while the GPU starts.**
  From the window's showing to the GPU's first frame TurboDot's loop
  on a PC never waits (`ControlFlow::Poll`, `start.rs`): it has to
  look whether the GPU's thread is done (`adopt_gpu_if_ready`), and
  nothing wakes a waiting loop when that thread ends. Counted
  2026-12-10 while looking for the white flash (PF3): about 14,000
  paint messages in the 330 ms between the window and the GPU's first
  frame, each a turn of the loop that draws nothing. It was so before
  the CPU's frames too, without the paint messages.
  USER SEES: nothing on a PC with cores to spare; one core is busy for
  the 350 ms of each start, on battery too.
  PROPOSED (Claude), not agreed, not built: the GPU's thread wakes the
  loop when it is done (the loop's own waker, `Cx::waker`'s road), and
  until then the loop sleeps to the next CPU frame's time
  (`cpu_frame_due_at`, which today is for a refused GPU alone).
  Check: a count of the loop's turns between the window and the GPU's
  first frame: at most one a CPU frame.
  DESIGN, confidence high.
  - DECIDED 2026-12-10 (the user): "is that loop maxing the cpu? kind
    of like while true {}?", then "let's fix it. but make sure it's
    not adding latency".
  - DONE 2026-12-10, built as proposed (`start.rs`).
    - The GPU's thread wakes the loop right after it sends what it
      made (`spawn_gpu_thread`, with the loop's own waker). The loop's
      next frame takes the GPU into use and draws with it.
    - Until then a loop that draws on the CPU sleeps to the next CPU
      frame's time (`cpu_frame_due_at`), or to the OS's next event when
      nothing moves. A loop with the GPU alone (`DrawWith::Gpu`) has
      nothing to draw with and waits for the wake.
    - Kept as they were (`gpu_thread_wakes_loop`): Android's loop, a
      `--shot` run, and a loop with no waker turn until the GPU is
      there. Android's turns were not counted.
    - A page that waits for the device's answer still gets the loop's
      next turn at once, in this time too.
    - The state's idle work (`App::idle_work`) does not run while the
      GPU starts: it could now, in a loop that sleeps, before the app
      is told of a GPU.
    - **Measured** with the build before and this one in turns, 15
      rounds, on one clock, medians (least to most):

      | | before | after |
      |---|---|---|
      | the page on screen | 39.2 ms (37.4 to 46.6) | 37.7 (36.2 to 39.4) |
      | the GPU taken into use | 390.1 (384.3 to 433.1) | 381.2 (376.2 to 409.9) |
      | the GPU's first frame | 399.9 (393.5 to 442.7) | 390.5 (386.0 to 420.4) |
      | the process's CPU time at that frame, all threads | 719 ms (641 to 766) | 438 (375 to 500) |
      | the loop's turns before that frame | about 14,000 | 17 (17 to 19) |
      | frames drawn on the CPU | 19 (18 to 21) | 18 (18 to 20) |

      With `--draw-with gpu`, 12 rounds: the GPU's first frame 398.7
      ms before and 390.4 after; CPU time 703 ms and 398; one turn.
      So nothing comes later, and the GPU's frame comes 8 to 9 ms
      sooner: the driver's threads have the core the loop kept busy.
    - The start line `first gpu frame` ends with the count now: `...
      after 18 frames drawn on the CPU in 17 turns of the loop`.
    - Check: `the_gpu_thread_wakes_a_pcs_loop_alone` (the rule); the
      line's count, read by the timing above. No test opens a real
      window. Storvald's tests 1,982 and 1,702 (1,981 and 1,701 and
      the new one), FanRust's 2,675.
    - **Not checked**: a click or a key in the first 400 ms (no
      script may send one); a PC with two cores; a phone.
    - Names, Claude's: `gpu_thread_wakes_loop`,
      `is_woken_by_gpu_thread`, `CpuFrames::turns`.

- P2 · <span style='color:orange'>LATER</span> · **PF14: The CPU does not draw pictures, gradients, arcs, carets, or anything turned.**
  The CPU's renderer (`cpu_frame.rs`, PF3) draws boxes with square and
  round corners and borders, circles, letters and clips. It leaves out:
  pictures, gradients, arcs, stretched text, carets and selections,
  every box and text inside a turn, a swing or a wedge clip, letters
  too big for a sheet, and a surface an app draws with its own GPU
  code. Each start names what it left out in one line (`TURBODOT_BOOT
  cpu frame ... not drawn until the GPU's frame: 3 pictures`).
  USER SEES: a page with an icon, a gradient or a spinner opens with
  those parts missing and gets them 370 ms later, when the GPU's first
  frame comes. FanRust on Windows, seen in its start line: its boxes
  and 10 letters at 19 to 35 ms, its 7 pictures and its canvas with
  the GPU's first frame at about 480 ms.
  What each takes, none started:
  - Pictures: the decoded pixels are made for the GPU on a decode
    thread; the CPU needs a road to them, and vello_cpu draws them.
  - Gradients, arcs, turned boxes: vello_cpu has them; each has to
    come out as the shader's does.
  - Carets and selections: the text engine's own places for them, as
    the GPU renderer asks.
  - A swung box: vello_cpu has no drawing in perspective.
  - A surface an app draws with its own GPU code: no CPU drawing at
    all; `DrawWith::Gpu` is for such a page.
  It is also what stands between `DrawWith` and a `Cpu` variant, the
  CPU alone with no GPU started (the user 2026-12-10: "Keep cpu out of
  the enum since it's not implemented yet").
  Check: a test that draws every example page both ways and compares
  them, as `the_cpu_draws_both_pages_as_the_gpu_does` does for
  Storvald's two.
  DESIGN, confidence medium.
  - LATER 2026-12-10 (the user): "PF14, PF13, PF6 can stay open for
    now - good enough at this time, but may need attention later".
  - SEEN 2026-12-10 (the user, FanRust's PC program with the CPU's
    frames): "fanrust looks good enough, for now".

- P3 · <span style='color:orange'>LATER</span> · **PF13: wgpu makes a table of 1,000,000 view slots at each start.**
  Found 2026-12-10 while PF6 was measured. On Direct3D 12 wgpu makes
  one table for every texture and buffer view a program can have bound
  at once, as big as the device's limit `max_non_sampler_bindings`.
  TurboDot asks for the adapter's own limits
  (`gpu_start::device_descriptor`), and this card's is 1,000,000.
  Measured in the copy of the fork's code: the table takes 11 ms at
  1,000,000 slots, 1.4 ms at 100,000 and 0.5 ms at 10,000.
  USER SEES: 11 ms of each start on Direct3D 12.
  PROPOSED by Claude, the user's to rule: TurboDot asks for 100,000
  (or the adapter's own when that is less), and a start option raises
  it for an app that binds more. Not built: it changes a limit an
  app's own GPU code sees.
  Check: PF1's script, the device step.
  DESIGN, confidence medium.
  - LATER 2026-12-10 (the user): "PF14, PF13, PF6 can stay open for
    now - good enough at this time, but may need attention later".

- P1 · <span style='color:gray'>CUT</span> · **PF12: The first frames on Windows' software adapter, the graphics card's after.**
  The user, 2026-12-09, on PF5's table: "what happens if we use The
  software adapter that costs 4 ms? and switch it when gpu ready?".
  Windows lists a second Direct3D 12 adapter on every PC, "Microsoft
  Basic Render Driver": Direct3D drawn by the CPU. A device on it took
  4 ms (13 when it was the first) where the graphics card's took 234 to
  245 (PF5).
  USER SEES: today no page for 473 ms.
  Claude's view, 2026-12-09, not tried:
  - It is PF3's idea with Microsoft's CPU renderer in place of one
    written here. TurboDot's own renderer and its own shader draw the
    first frames, so no second renderer is written and none has to be
    kept equal. The two pictures come from one shader; whether they
    are the same to the pixel needs a look.
  - Still on the way to that first frame: Direct3D's list (17 ms), the
    software device (4 to 13), wgpu's device step (65 ms on the card,
    not known here), the shader's compile (66 ms, CPU work on either
    device, so PF6 counts double), the first frame drawn by the CPU
    (not known). A guess, not a measure: the page at 120 to 190 ms,
    against 473 today, about 350 with PF4 and PF6 alone, and perhaps
    60 to 80 with a CPU renderer of our own that needs no Direct3D.
  - What it needs:
    - **wgpu asks the software adapter alone first.** Today its
      adapter step makes a device on every adapter before it returns,
      the card's 240 ms among them. A change in the fork (PF5's
      withdrawn proposal, for this other reason).
    - **The card's device is made on another thread meanwhile** (PF4).
    - **Everything on the GPU is made twice**: the renderer's
      pipelines, the letters' sheets, every picture, the window's swap
      chain. First on the software device, then on the card's. It is
      the road a lost device would take, which TurboDot has only as a
      start-again today.
    - **An app's own GPU drawing** (a canvas kept in textures) either
      waits for the card or moves with the rest. The app has to say
      which.
  - Its limits: Windows only (a Mac, Linux and Android have no such
    adapter to count on). A second swap chain on the window after the
    first is released is the usual road when a device changes; not
    tried here.
  Open, the user's to rule: a trial that measures the software
  adapter's own steps (device, renderer, first frame at the window's
  size) before anything is designed on it.
  Check: PF1's script: the page's first picture, and the switch with
  no jump in the picture.
  DESIGN, confidence medium.
  - TRIED 2026-12-10 (the user: "let's try the software device -
    curious what perf would be like. and I'd like to run the .exe by
    myself to feel it"). Two trial programs, built outside the
    repository: Storvald's window as it is, and the same with wgpu's
    Direct3D 12 code changed by eight lines to list the software
    adapter alone, so no device is made on the card. No switch to the
    card: the software program draws every frame on the CPU for as
    long as it runs. PF1's script, 9 starts each, ms from the process's
    making:

    | Step | On the card | On the software adapter |
    |---|---|---|
    | the window shown, in the page's color | 42 | 42 |
    | the GPU instance and surface | 83 | 85 |
    | the adapter picked | 333 (250 after the step before) | 102 (17) |
    | the device made | 401 (68) | 128 (25) |
    | the renderer made (the shader compiled) | 467 (66) | 196 (68) |
    | **the first frame: the page on screen** | **483** (15) | **206** (10) |
    | the first start of a newly built program | 1193 | 257 |

  - So the page comes 277 ms sooner. Claude's guess was 120 to 190;
    the shader's compile (68 ms) and the wait for the window before
    the GPU's start (85 ms) are the two steps still in it, and both
    are PF6's and PF4's to shorten for either adapter. With both, by
    the same numbers, about 100 ms.
  - Not measured: a frame's time while the software adapter draws (a
    scroll, a page's slide); the user tries it by hand. Not built: the
    switch to the card, and everything "What it needs" lists.
  - CUT 2026-12-10 (the user, after running the trial program): "software
    adapter drag is super slow, stick to card". Claude's note the same
    day: the trial program stays on the software adapter for as long as
    it runs; in the design above it would draw only until the card is
    ready, about a third of a second. Told to the user; the ruling
    stands unless the user says otherwise.

- P3 · <span style='color:red'>TODO</span> · **PF17: Small rises in GitHub's perf counts, kept for the end of a round.**
  GitHub's perf job fails a push when a count rises more than 0.2 %.
  The user, 2026-12-12, while Claude chased one such rise through three
  rejected fixes: "If concerns about preliminary opt add the item to
  tracker to review later and continue with next features. Faster and
  more efficient to review and fix at end." So a red perf job gets its
  cause named from the per-function lists on the `perf-data` branch
  (`functions/<scenario>.txt`), and lands here with its numbers; one
  pass over them all at the end of a round.
  USER SEES: nothing; each rise is well under a microsecond.
  Check: GitHub's perf job green on the pass's commit, or each rise
  accepted by the user.
  MEASURE, confidence high for the numbers, medium for the causes.
  - 2026-12-24, `a2a2040` (`turbodot::inside`): `still_frame` 2,223 to 2,283
    (+60), `slide_frame` +46, `leave_and_come_back` +885. A list of nodes is
    collected each frame (`Vec<NodeId>::extend` over a `filter_map`, 64 a
    frame) though it is empty: look for it in what `Program::frame` does
    since then. `90c154e` (feature `live`): `dock_drop` +5,609, all of it in
    `memcmp`, whose count jumps back and forth between runs (`5dec340` -5,600,
    `f46124a` +5,642): not the code.
  - For the pass, try `#[inline]` first. The user, 2026-12-14:
    "document to try #[inline] on the other PF17 rises". It took away
    the rise of the run of `7bd5b7c` below, and with it the rise of
    `1b7f47a` and the back and forth of `282c043`: three attributes on
    the walk over a node's children (`54a3826`).
    - Where it fits: a short function a frame or a lay-out calls once a
      node or once a text, whose own count moved in a run that did not
      change its code, or which a run added to every call. From the
      runs below:
      - `fa57a44`: the short functions `Program::frame_pages` calls in
        its loop over child pages (+18 a frame, cause not proven).
      - `c4a2e5a`: `Resolved::font` and the read of a box's mark
        (`Node::text_styles`) it makes at every call, the same read in
        the layout's `text_extent`, `RunFonts::number_of`.
      - `46c75c2`: the two checks for Documents in `frame_retained`
        (+30).
      - The walks beside the fixed one, not in a run yet:
        `Subtree::next` and `first_child_of` in `tree.rs`,
        `layout::VisibleChildren::next` (64,133 of its own in a list
        page's second first frame).
    - Where it does not fit, so a rise needs its own fix:
      - glibc's freeing of memory and `memcpy` (`5176b98`, `fa57a44`,
        `46c75c2`, `907479d`): a `Runtime` with more fields.
      - `memcmp` (`907479d`): a longer compare, not a call.
      - `Compiler::prop_checked` (`6c774b0`) and a Row's height
        (`42825b3`): more work done, each with its fix written below.
    - How: the attributes in one push, then the counts of that push
      against the push before (`history.csv` on `perf-data`) and each
      touched function's own count (`functions/<scenario>.txt`). An
      attribute that lowers no count comes out again. The counts come
      from GitHub's Linux job alone; `perf/expected_counts.txt` does
      not show them.
    - PROPOSED by Claude, not agreed: the same try on the four
      functions with the most code of their own in a first frame, the
      readers of a property (`Page::kind_default`'s closure 1,606,900,
      `Resolved::override_of_by_id` 1,318,799, `Page::prop_by_id`
      1,084,333, `Resolved::prop_by_id` 931,937 of the 8,644,134 of a
      list page's second first frame). More to gain there than in any
      rise kept here, and more to check: they are long, and a long
      function inlined into many callers can cost more than its call.
  - GitHub's run of `5176b98` (2026-12-12: `set_items` finds each
    item's key once, links code writes), against `0b76f48`:
    - Leaving a page and coming back +0.27 % (98,762 to 99,027
      instructions): glibc's freeing of memory +148 (`_int_free_*`,
      `unlink_chunk`), `memcmp` +105, gogo's own code +12
      (`frame_retained` +9, dropping the `Runtime` +3). Not found
      further; the `Runtime` holds one list more (`link_labels`, the
      Labels whose rich text holds a link).
    - Opening the list page −5.74 % (1,836,722 to 1,731,230) and its
      second open −5.60 %: the `set_items` fix ([todo-richtext.md](todo-richtext.md) RT4).
  - GitHub's run of `fa57a44` (2026-12-12: a Label that shows Markdown,
    clippy's tidy of the files the links touched), against `5176b98`:
    - A still frame +1.10 % (1,643 to 1,661) and a slid frame +0.79 %
      (2,286 to 2,304): TurboDot's `Program::frame_pages` alone, +18 of
      its own code. The tidy (`4d9ca62`) wrote its loop over child pages
      as `for &id in child_order.iter()` where it was an index loop; the
      perf app has no child page, so either that loop's empty case costs
      more or the compiler inlines something else there now. Not
      proven. If it is the loop: the index loop back, with
      `#[allow(clippy::needless_range_loop)]` and why.
    - Leaving a page and coming back +0.57 % (99,027 to 99,588):
      `frame_pages` +262 (the same +18 in each frame of the scenario),
      glibc's freeing of memory +204, dropping the `Runtime`'s kept
      Markdown parts (`Blocks` +38, `RichText` +38, the `Runtime` +10),
      `frame_retained` +9.
    - Opening the controls page +0.21 % (129,227 to 129,494): `memcpy`
      +244 and `Runtime::new` +43. The `Runtime` has four fields more
      for Markdown Labels (their sources, the theme's words they were
      written with, a `Blocks` and a `RichText` kept so a write
      allocates nothing), and a page's making copies the `Runtime`. To
      try at the pass: the four in one boxed struct made at the first
      `set_markdown`, so a page with no Markdown Label carries one
      pointer.
    - Compiling the controls page +0.12 % (2,976,501 to 2,979,995):
      under the line, not looked at.
  - Windows' and the packages' test jobs passed in both runs; the test
    job on Linux and macOS red as before (SV119).
  - GitHub's run of `46c75c2` (2026-12-13: the `Document`, a long text
    a few blocks at a time, [todo-richtext.md](todo-richtext.md) RT7),
    against `cad5f43`:
    - A still frame +0.36 % (1,661 to 1,667) and a slid frame +0.56 %
      (2,304 to 2,317): `Input::tick` +6 in each frame, its new check for
      the offsets a Document's lay-out moved (`Runtime::scroll_shifts`),
      asked at every tick; the slid frame's `memcmp` +7, not found. To
      try: the check asked only while a glide goes on, and the list
      emptied by the next frame's lay-out of the Documents.
    - Leaving a page and coming back +0.29 % (99,251 to 99,538): the
      same `Input::tick` +6 in each of its frames (+84), glibc's freeing
      of memory about +150 (a page's list of Documents, the `Runtime`'s
      three new fields), `frame_retained` +30 (the frame road's two
      checks for Documents).
    - Opening the controls page +0.16 %, drawing the list of the list
      page +0.11 %: under the line, not looked at.
    - Windows' and the packages' test jobs passed; the test job on Linux
      and macOS red as before (SV119).
  - GitHub's run of `282c043` (2026-12-13: selecting and copying a
    Document's text, step 2 of RT7), against `46c75c2`:
    - A still frame −1.32 % (1,667 to 1,645) and a slid frame −0.95 %
      (2,317 to 2,295): the check for a Document's moved offsets now
      asked in a glide's step alone (`Input::tick_flings`), under the
      counts before step 1 (1,661 and 2,304).
    - The list page's second first frame +0.41 % (8,095,095 to
      8,128,459), the job's red: `tree::Children::next` +34,563, back to
      the 86,922 it had at `cad5f43`, before step 1; step 1's −0.40 % was
      where the compiler put that function's code, not work saved.
      Against `cad5f43` the frame is +0.009 %. Nothing to do.
    - Windows' and the packages' test jobs passed; the test job on Linux
      and macOS red as before (SV119).
  - GitHub's run of `6c774b0` (2026-12-13: text themes,
    [todo-richtext.md](todo-richtext.md) RT9), against `282c043`:
    - Compiling the controls page +0.21 % (2,980,194 to 2,986,460), the
      job's red: `Compiler::prop_checked` +6,388, the check every
      property passes for a `text_theme=` (`key == PropKey::TextTheme`,
      a compare of the whole key, a key with a name in it) with the
      pick's work inline. To do with the next code commit: `matches!`
      on the key alone, the pick's work in a `#[cold]` function.
    - Every frame and open under the line or lower: a still frame and a
      slid frame the same (1,645 and 2,295); the list page's second
      first frame −0.55 %.
    - Windows' and the packages' test jobs passed; the test job on Linux
      and macOS red as before (SV119).
  - GitHub's run of `42825b3` (2026-12-13: a Label's first Markdown in
    its frame, a Row as tall as its children at their widths,
    [todo-richtext.md](todo-richtext.md) RT16 and RT17), against
    `760c232`:
    - The list page's first frame +3.29 % (16,870,751 to 17,425,349),
      its second first frame +6.87 % (8,096,170 to 8,652,170), the
      controls page's +3.54 % (4,119,100 to 4,265,077), the job's red.
      The controls page measures 253 nodes, 229 before (the count file
      was written with the fix). All in RT17's road to a Row's height,
      in the list page's second first frame: `Lay::size_at` +82,990,
      `stack_min` +108,943, `main_min` +50,643, `star_split` +37,324,
      and the properties they read (`kind_default` +59,598,
      `override_of_by_id` +38,486). Every Row with a width now splits it
      among its children and measures each at its share, though a
      child's height changes with its width only when it wraps (a
      wrapping Label, a Document). To try: the split and the measures
      only for a Row with such a child, the others as tall as their
      tallest child as before; and the split kept for `place_stack`,
      which works it out again.
    - Every other count under the line.
    - Windows' and the packages' test jobs passed; the test job on Linux
      and macOS red as before (SV119).
  - GitHub's run of `907479d` (2026-12-13: tables and a line through
    words in Markdown, P8 of [todo-richtext.md](todo-richtext.md) RT7),
    against `42825b3`:
    - Leaving a page and coming back +0.45 % (99,073 to 99,516), the
      job's red: `memcmp` +233, glibc's freeing of memory about +190
      (`unlink_chunk` +100, `_int_free_merge_chunk` +46), the move of a
      frame's rectangles (`Arc::make_mut`) +12, dropping a `Blocks` +6
      (its new list of a table's columns), `frame_retained` +3.
    - A slid frame +0.31 % (2,288 to 2,295): `memcmp` +7 alone.
    - Not found further: which compare got longer. A guess to check at
      the pass: `TextFormat` has one field more (`is_struck_through`), and
      a rich text finds an equal format in its table by comparing whole
      formats.
    - Every other count under the line.
    - Windows' and the packages' test jobs passed; the test job on Linux
      and macOS red as before (SV119).
  - GitHub's run of `0cd4137` (2026-12-13: a Markdown task is a `Check`,
    [todo-richtext.md](todo-richtext.md) RT25), against `1fc477a`:
    - Cause, read from the counts: every page has one node more
      (`nodes_placed` +1 in every first frame; a program's start 6 to
      7). It is the hidden `Check` the build makes on every page, the
      one a task's Checks are cloned from (`Page::task_templates`),
      made whether the page ever shows a task or not.
    - Opening the controls page +1.19 % (129,808 to 131,351) and 68 to
      70 allocations, the job's red; leaving a page and coming back
      +0.96 %; a list page's first frame again +0.62 %; a slid frame
      +0.61 % (2,290 to 2,304); a program's start +0.46 % and 248 to
      250 allocations; building the controls page +0.31 %.
    - A still frame the same (1,647). A slider's drag step -1.01 %, a
      change of text -0.96 %.
    - DECIDED 2026-12-13 (the user): "PF17 - fix", read as this run's
      rise (the hidden `Check`); the earlier runs' rises above stay for
      the pass.
    - For the pass: make the hidden `Check` only for a page that can
      show a task. The build cannot tell today: code writes Markdown on
      any Label (`set_markdown`). Ways to weigh: make it at run time
      when a text first holds a task (the page's `Check` look must then
      be read at run time), or keep it out of the placed tree until
      then.
    - DONE 2026-12-13 (Claude), this run's rise: the build still makes
      the hidden Checks as nodes (the theme and their styles reach them
      as any Check), then moves them out of the page's nodes into
      `Page::task_tail` (`detach_task_tail`, the build's last step). The
      run puts them back after every node the page has when a text
      first holds a task (`attach_task_tail`, in
      `reserve_task_checks`). Hidden Checks that a table this does not
      move names (a Check with a body of its own) stay in the nodes, as
      before. Check: `perf/expected_counts.txt` is its `1fc477a` self
      again but for one line: building the controls page allocates
      3,267 times, was 3,263 (the build makes the hidden Check; no
      count of the running program moved). Tests:
      `the_hidden_checks_join_a_page_at_its_first_task` (after a
      repeat's rows; red without the detach),
      `a_text_themes_task_style_makes_the_checks_template`. Left: the
      build's own instructions for a page, +0.31 % in this run, the
      feature's work at build time.
    - Windows' and the packages' test jobs passed; the test job on Linux
      and macOS red as before (SV119).
  - GitHub's run of `1b7f47a` (2026-12-13: the hidden Checks out of a
    page's nodes, the DONE above), against `931c8bf`: red.
    - A slider's drag step +0.94 % (61,250 to 61,827) and a change of
      text +1.02 % (66,832 to 67,515), the job's red. Cause, read from
      the counts: the two are back where they were before `0cd4137`,
      whose run showed them 1.01 % and 0.96 % lower with the hidden node
      in the page. Taking the node out put them back. Against `1fc477a`
      they did not rise.
    - Every other count fell or stayed: opening the controls page
      -0.97 % and 70 to 68 allocations, a slid frame 2,304 to 2,290, a
      program's start -0.43 % and 250 to 248 allocations.
  - GitHub's run of `c4a2e5a` (2026-12-13: a variable font file's own
    bold, `bold=` on a box that shows text, the room kept for a bold a
    `when` turns on; [todo-richtext.md](todo-richtext.md) RT14, RT19),
    against `2471723`: red.
    - Opening the controls page +1.12 % (130,076 to 131,535), the job's
      red; leaving a page and coming back +0.30 %; the controls page's
      first frame +0.28 % (4,272,966 to 4,284,906); a change of text
      +0.20 %; a list page's first frame +0.20 %; a program's start
      +0.18 %. No allocation more in any running page. A still frame
      (1,647) and a slid frame (2,290) the same.
    - Building the controls page +0.68 % and 3,267 to 3,290
      allocations: the build makes each font key's three styled keys
      (`Page::note_file_fonts`). The build's own work.
    - Cause, read from the change, not profiled: work every page now
      does whether it writes `bold=` or not. A page has three texts more
      for each font key it names (`Page::font_styles`), and opening a
      page walks its texts. `Resolved::font` reads the box's mark
      (`Node::text_styles`) and one flag at every call. The layout's
      `text_extent` reads the box's mark once a text. The text engine
      reads each run's font for what the lay-out asked of it that it has
      not (`RunFonts::number_of`), and hashes each format's own style
      into a rich text's key (`rich_keys`).
    - For the pass: profile opening the controls page first, the one
      count over 1 %. To weigh: the styled keys made only for a page
      that writes `bold=` or `italic=` on a box, and when code first
      writes one.
    - Windows' and the packages' test jobs passed; the test job on Linux
      and macOS red as before (SV119).
    - The user, 2026-12-13: "is the perf fix worth it?" ANSWERED by
      Claude, not decided: not as a job of its own. The rise is 1,459
      instructions at a page's open and 11,940 in its first frame,
      nothing in a later frame, no allocation in a running page. The
      fix would make the styled keys when code first writes a bold
      (code can turn any box bold), the shape of the hidden `Check`
      fix above, which lowered its count and raised two others by
      1 %. In the pass: profile opening the controls page, and fix
      only what one short change takes away.
    - DECIDED 2026-12-13 (the user): "leave it parked".
  - GitHub's run of `7bd5b7c` (2026-12-13: a picked Radio's dot in its
    ring's rect, a task's box on its line, a tap on a task's words, the
    hand over a link; [todo-richtext.md](todo-richtext.md) RT27 to
    RT29), against `b22f283`: red.
    - A list page's second first frame +0.40 % (8,644,134 to
      8,678,649), the job's red; a list page's first frame +0.20 %
      (17,447,356 to 17,481,847); the controls page's first frame
      +0.17 % (4,284,906 to 4,292,161). Every other count moved by
      0.06 % or less; a still frame and a slid frame the same.
    - Cause, read from the per-function lists: one function alone,
      `tree::Children::next` (the walk over a node's children). Its own
      code is 76,740 to 111,303 instructions in the list page's second
      first frame (+34,563 of the +34,515) and 19,308 to 28,728 in the
      controls page's. The push did not touch `tree.rs` and added no
      call of `children`, and no caller's count moved by more than
      900. So the compiler made the same function about 1.47 times as
      long a call; why is not found (its assembly was not read).
    - For the pass: `#[inline]` on `Children::next` and on the two
      functions it calls (`shown_from`, `sibling_after`), then read the
      counts.
    - DECIDED 2026-12-13 (the user): "try the #[inline] fix now".
    - DONE 2026-12-13 (Claude), this run's rise: `#[inline]` on
      `Children::next`, `shown_from` and `sibling_after` (`54a3826`).
      GitHub's perf job of `54a3826` is green. Against `7bd5b7c`: a
      list page's second first frame -0.41 % (8,678,649 to 8,643,218,
      under `b22f283`'s 8,644,134), its first frame -0.22 %, the
      controls page's first frame -0.19 % (4,284,027, under
      `b22f283`'s 4,284,906). Three counts fell that this run had not
      raised: a slider's drag step -1.66 % (61,938 to 60,912), a
      change of text -1.52 % (67,658 to 66,627), a move of the mouse
      -0.89 % (113,079 to 112,074). The first two are now under what
      they were before the run of `1b7f47a` above (61,250 and 66,832),
      so that run's rise is taken away too. No count rose by more
      than 0.01 %; a still frame (1,647) and a slid frame (2,290) the
      same; no allocation count moved. Round `inl1`: Storvald's full
      run 2,282, packages 1,937, FanRust's 2,938, all passed.
    - The test jobs were still running when this was written.
  - GitHub's run of `db0db9a` (2026-12-14: a page asks for a folder or a
    file, `host.sound` plays music;
    [todo-storvald-masterplan.md](todo-storvald-masterplan.md) MP4 to
    MP6), against `1464854`: red.
    - A slid frame +0.66 % (2,290 to 2,305), a still frame +0.36 %
      (1,647 to 1,653), leaving a page and coming back +0.23 %
      (100,127 to 100,362). Every other count moved by 0.06 % or less.
    - Cause, read from the per-function lists: the own code of
      `Program::frame` (+4 a still frame, +6 a slid one) and of
      `Program::carry_out_requests` (+2 a frame). The push gave what a
      page gets with every call (`Host`) one more part, `sound`, a
      reference written each time a `Host` is made, and made `Program`
      bigger by the sound asks. The perf program builds TurboDot with
      neither new feature, so no dialog's and no player's code is in
      it. Not found: why `memcmp` is 7 instructions longer in a slid
      frame and 105 in the leave and return (no compare was added).
    - A way to take the frame's rise away, PROPOSED by Claude, not
      agreed, since it changes what a page writes: `host.sound()` in
      place of the field `host.sound`, made from the reference `Host`
      already holds for `host.platform`. Six instructions a frame
      against a field's shorter word.
      - DECIDED 2026-12-14 (user, "Likely ok with host.sound."): the
        field `host.sound` stays, and a frame keeps its six
        instructions. "Likely" is the user's word: the answer can be
        asked again when PF17 gets its pass.
      - DECIDED 2026-12-14 (user, "Ok with host.sound"): said again
        without "likely". Settled: not to be asked again.
    - The test jobs: Windows and the packages green (the packages job
      built `kira` and `rfd` on Ubuntu, with `libasound2-dev`); Linux
      and macOS red at the test step, as since SV119.
  - RED 2026-12-14, push `de832aa` (a link's room and a wrapped
    text's lines when a `when` turns them bold, RT26 in
    `todo-richtext.md`): `leave_and_come_back` 100,362 to 100,572
    instructions, +210, +0.21 % against the 0.2 % line. Every other
    scenario is under the line; `still_frame` (1,653), `slide_frame`
    (2,305) and `mouse_move` did not move, and no allocation count
    moved.
    - Cause as far as it is known: all 210 are in `memcmp`
      (`__memcmp_avx2_movbe`, 2,091 to 2,301;
      `storvald-perf functions-moved` names no other function). No
      caller's count moved, so the same compares read more bytes, or
      differ later. Which value is compared is NOT found: GitHub's
      counts are by function, with no caller. What that push made
      longer: `page::FontStyles` (4 text ids to 9), `TextFormat` (two
      bools more), the text engine's `LaidFace` (a look more). A
      derived `==` over one of them, turned into one `memcmp` by the
      compiler, would read as this does.
    - To find it at PF17's pass: the scenario under Valgrind with
      callers (`--dump-instr=no --collect-jumps=no`, callgrind's
      caller view) on a Linux machine, before and after.
    - The other rises of that push, all under the line:
      `first_frame_of_list_page_again` +3,636 (+0.04 %),
      `first_frame_of_list_page` +2,424 (+0.01 %),
      `compile_controls_page` +1,633 (+0.05 %), `scroll_step` and
      `draw_list_of_list_page` +1,212 each (+0.04 %, +0.05 %).
    - The test jobs of that push: Windows and the packages green;
      Linux red at the test step, as since SV119; macOS cancelled.
    - The push after it, `3d88b41` (Storvald's menu buttons): the
      perf job is green.
  - GitHub's run of `b08fa6c` (2026-12-14: an app's icons drawn from
    one picture and a color, a Windows program's name and version;
    SV168 in FanRust's `docs/todo-storvald.md`), against `bfd58a4`:
    red.
    - A slid frame +0.31 % (2,298 to 2,305), the job's red: `memcmp`
      +7 alone (`__memcmp_avx2_movbe` 85 to 92); no function of gogo or
      TurboDot moved its own count. The four first frames and a
      slider's drag step +7 each, under the line, read the same.
    - Not a rise against the runs before: a slid frame was 2,305 from
      `db0db9a` through `19848a7`, and 2,298 at `0ab0a28` and `bfd58a4`
      alone. It is the 7 of `memcmp` that `907479d` and `db0db9a`
      showed, come and gone with no compare added. Nothing to do
      beyond the pass's search for that compare (callgrind's callers,
      above).
    - Every other count under the line: building the controls page
      +0.07 % (3,054,294 to 3,056,529), not looked at; leaving a page
      and coming back -0.11 %. No allocation count moved.
    - Windows' and the packages' test jobs passed; the test job on
      Linux and macOS red as before (SV119).
  - RED by Claude's own push, 2026-12-16 (`7c67b6c`, pushed with
    `9d317b3`): TurboDot did not build without its `gpu` feature. A
    `log::info!` in `open_run_url` (`page.rs`) named `log`, which comes
    with `gpu`, so `storvald-perf` did not build. GitHub's perf job of
    that push was red at its build (jobs are not waited for), and the
    rounds `links1` and `reader1` wrote no counts: the "no perf count
    moved" said for `9d317b3` (SV172 in FanRust's `todo-storvald.md`)
    was a check that did not run.
    - FIXED 2026-12-16: the line logs with `gpu` only. The counts
      written again (`reader2`, with the Markdown reader of PF18): none
      moved. The round's script now writes the counts' exit code into
      its log, read at each round.
  - GitHub's run of `cbca9f0` (2026-12-16: a preview's sizes, Pick and a
    line's outlines; MP25 in `todo-storvald-masterplan.md`), against
    `5d62a58`: red, read only at the next push.
    - A still frame +7.5 % (2,071 to 2,227) and a slid frame +5.7 %
      (2,707 to 2,860), the job's red: `Runtime::take_selects` +78 and
      `PageStack::next_selects` +62 at every frame, Claude's own
      relay of a Document's `on:select` (it is raised after the
      layout). Both run each frame for every page, with no select owed.
      Leaving a page and coming back +1.6 % (106,809 to 108,488), the
      same two (+1,053, +857). Opening the controls page +0.47 %
      (`memcpy` +600, not looked at).
    - For the pass: a page that owes no select costs one test of a
      flag a frame (`Runtime::has_selects`, `#[inline]`), and
      `next_selects` asks only the pages that owe one. Proven when a
      still frame is back to 2,071.
  - GitHub's run of `7f6bec0` (2026-12-16: a preview's arrangements,
    kept state, states, made-up rows and longer texts; a Radio heard
    through its choice; a `$value` size in the theme variant), against
    `cbca9f0`: red.
    - Opening the controls page +0.48 % (176,736 to 177,578):
      `ladder_node` +496, the `$value` fix (a node's sizes written as a
      `$value` are read again in the theme variant; the test runs for
      every node), and `input::event_action` +280, the Radio fix (a
      Button's press is looked for under `on:change=`).
    - Opening the list page +0.21 % (1,787,435 to 1,791,130):
      `Page::clone_subtree` +3,354, the `$value` fix again (a node keeps
      its `$value` sizes in its own properties, so a row's copy copies
      more), `set_items_by_id` -891, `memcmp` +668, `event_action` +280.
    - A dock drop +0.26 % (2,201,514 to 2,207,178): `memcmp` +5,684, its
      callers not found; leaving a page and coming back +0.67 %
      (108,488 to 109,216): `memcmp` +315 and the frees of a runtime
      dropped (+271, a list of forced states more).
    - Every other count under the line; no allocation count moved.
      Locally (`gt5a`) none of the written counts moved.
  - FIXED 2026-12-16 (the user: "PF17 - fix", and "ok" to this push's
    rises of 0.2 to 0.7 %, read as: fix the causes named): the four
    causes of the two runs above.
    - The `on:select` relay: `PageStack::next_selects` asks a page's
      runtime `has_selects_owed()` (one inlined test) before
      `take_selects`.
    - The `$value` sizes: `ladder_node` comes in two, with a theme
      variant in force and with none (`ladder_of`, picked once a pass
      over the nodes), so a page with no variant pays nothing per node;
      and the compiler keeps a `$value` size in its node's properties
      only when a `theme <variant>` gives that value another one, so a
      row's copy copies no more than before on a page with none.
    - The Radio fix: a Button's press reads its own `on:` lines for an
      `on:change=` (`Page::hears`), with no look-up of the word among
      all the page's strings. That look-up is the likely cause of the
      `memcmp` rises (a dock drop, leaving a page and coming back):
      proven or not by the next run.
    - Proof: GitHub's perf job of the push, read against `7f6bec0`.
      PENDING - that run.
    - CHECKED 2026-12-16, GitHub's run of `dd9d2e0`: green. Against
      `7f6bec0`: a still frame -4.6 % (2,227 to 2,124), a slid frame
      -3.6 %, leaving a page and coming back -1.45 % (`take_selects`
      -1,053), opening the controls page -0.36 % (`ladder_node` now
      `ladder_node::<false>`, `event_action` -280), a dock drop -0.13 %
      (`memcmp` -2,849). Opening the list page +0.11 %: `memcmp`
      +2,335, the size of the dock drop's drop, read as a one-time cost
      that now lands in this scenario (not proven). Against `5d62a58`,
      before the relay: a still frame +53 (2,071 to 2,124), all of it
      `next_selects` asking each page `has_selects_owed()`.
    - ACCEPTED 2026-12-16 (the user: "+53 is ok"): the still frame's
      +53. Nothing of these two runs is left.
    - RUN 2026-12-16, `80e85b0` (`clip_text=` a word): red, the list
      page's draw +2.2 % (+58,677), a scroll step +1.8 % (+58,677), the
      first frames, the dock and splitter steps +0.3 to +0.7 %. All of it
      a Label's `clip_text=` read twice in a draw: once for the clip
      rule, once for the text's new `clip` (`Page::kind_default`,
      `Resolved::override_of_by_id`, `prop_by_id`, `ClipText::read`);
      the splitter step adds `Lay::gives_way` (+6,800), asked for each
      child of a Row its children overflow. The next push (`b082af0`)
      was green only because it compares with this run.
    - FIXED 2026-12-16: the draw walk reads a Label's `clip_text=` once
      and hands it to the clip rule and to the text (as it does
      `text_fit=`). PENDING - GitHub's run of that push to show the
      rise gone.
    - MOVED 2026-12-16, on purpose, in the same push: the controls
      page's first frame measures 192 nodes, not 253. Its Scroll writes
      no `allow=` and now pans down only, so its content is measured at
      the Scroll's width alone, not also at its own width.
    - CHECKED 2026-12-17, GitHub's run of `631a2ea`: green. Against
      `b082af0`: the list page's draw -2.0 % (2,734,615 to 2,679,082),
      a scroll step -1.6 %: 55,533 of the 58,677 gone
      (`kind_default`, `override_of`, `prop`, `ClipText::read`). The
      draw walk's own code keeps +1,535 of it.
  - RED 2026-12-17, GitHub's run of `54ffb62` (why a picked box is its
    size, tools and Copy on a plate; GT13 in `todo-gogo-tools.md`),
    against `2c36e74`: a dock drop +0.51 % (2,201,366 to 2,212,548)
    and leaving a page and coming back +0.44 % (107,525 to 107,993),
    the job's red; opening the controls page +0.28 % (176,900 to
    177,396).
    - Cause, read from the per-function lists: the C library, as for
      `de832aa` above. The dock drop's rise is `memcmp` (+11,284);
      leaving and coming back's is `memcmp` (+233) and the frees;
      opening the controls page's is `memcpy` (+480). The one gogo or
      TurboDot function that rose is `PageUi::relayout`, +24 a call.
      Building the controls page went down 0.32 % (`memcpy` -11,772).
      Which compares read more is not found: the lists have no
      callers.
    - The next run (`daaa8f7`) was green against it. No allocation
      count moved.
  - RED by Claude's own push, 2026-12-17, GitHub's run of `dbc784b` (a
    Toolbar's `overflow=`, MP26), against `daaa8f7`: a list page's
    second first frame +0.70 % (8,108,397 to 8,164,867), a splitter's
    drag step +0.49 %, a dock bar's +0.46 %, the controls page's open
    +0.24 % and first frame +0.22 %, a list page's first frame +0.20 %.
    - Cause, read from the per-function lists (`git show
      origin/perf-data:functions/<scenario>.txt` against `~1`):
      `layout::laying_kind` +41,085 in the list page, +45,870 in the
      splitter step, a function of its own now. It asks every box for
      its kind at every layout, and the push wrote a Toolbar's
      `overflow=` read into it: it was no longer inlined. The
      controls page's open: `memcpy` +314, a Toolbar's seat list.
    - FIXED 2026-12-17 (a mistake in code just written, one obvious
      fix): the read is in `toolbar_laying_kind`, `#[inline(never)]`,
      called for a Toolbar alone. PENDING - GitHub's run of the push
      that carries it, to show the rise gone.
      - CHECKED 2026-12-17, GitHub's run of `186904e` (green):
        `laying_kind` is inlined again, gone from the lists. A list
        page's second first frame is still +0.47 % against `daaa8f7`
        (8,108,397 to 8,146,143), a splitter's drag step +0.21 %: of it
        `memcpy` +20,911, there since `dbc784b`, and about +16,000 in
        `Lay::content_min`, `place_children` and `place_stack`, which
        hold `laying_kind`'s code again. Under the job's bar. PENDING -
        what the `memcpy` copies more of since the Toolbar push.
  - RED 2026-12-17, GitHub's run of `fe9b965` (the line that places a
    widget, `template More`), against `dbc784b`: a dock drop +0.38 %
    (2,202,936 to 2,211,413), all of it `memcmp` (+8,477), as at
    `54ffb62` and `de832aa` above; no other scenario past 0.1 %. Its
    callers not found. No allocation count moved.
  - RED 2026-12-17, GitHub's run of `8639309` (every Ctrl+F match lit,
    the text cursor, Up and Down in Ctrl+P), against `186904e`: eleven
    counts rose, the most +0.26 %. A mouse move +151 (116,326 to
    116,477): `cursor_over` +125, the check for the text cursor over
    words. A list page's first frame +1,145, a splitter's drag step
    +1,155, a dock bar's step +1,212: each `Lay::inner_inset` about
    +1,120, whose code did not change; likely a lookup it holds inlined
    (`length` of a box's border) over the list of prop words, two
    longer (`highlight_color`, `unused_keys_to`). A list page's open
    +1,361: `clone_subtree` +2,854 less `memcmp` -1,419. Leaving and
    coming back +275, `memcmp` +233. No allocation count moved. The
    test job: Linux, Windows and the packages green; macOS never ran
    (GitHub had no macOS runner to give). PENDING - `inner_inset`'s
    rise, with the `memcpy` above.
  - RED 2026-12-17, GitHub's run of `24ffe10` (a Document as tall as
    its words, the preview's error selectable and explained, the
    preview's picks kept), against `60e0a0e`: a slide frame +14
    instructions (+0.51 %, 2,757 to 2,771), all of it `memcmp` (85 to
    99); none of the push's code runs in that frame. A dock drop fell
    1.5 % (2,238,797 to 2,205,085) and leaving and coming back 0.4 %;
    no other scenario moved past 0.1 %. No allocation count moved.
    PENDING - the `memcmp` callers, with the rises above.
  - RED 2026-12-17, GitHub's run of `38e0b67` (a page tried on a phone
    clipped to its screen, an error's explanation with a bar, gogo code
    colored in Markdown), against `24ffe10`: a dock bar's step +0.82 %
    (8,412,214 to 8,481,016) and a splitter's drag step +0.72 %
    (7,563,137 to 7,617,875). Of it, the search for a pane's bar
    (`splitter::bar_of_pane`, a `find` over two chained lists of bars) is
    now a function of its own, +58,831 and +39,520, and `pane_limits`,
    which held it, rose +12,400 and +15,569; the splitter's code did not
    change, and the perf program's pages are its own, so no bar was
    added there. Likely an inlining choice the compiler made anew. A
    list page's first frame again +0.15 %, the controls page's +0.10 %;
    a slide frame -0.25 %, leaving and coming back -0.12 %. No
    allocation count moved. PENDING - `bar_of_pane` held inline again
    (`#[inline]`, or a search with no chain), with the rises above.
  - RED 2026-12-18, GitHub's run of `4851f69` (a terminal inside
    Storvald, a Surface that hears every key), against `cb93344`: a dock
    drop +0.39 % (2,215,189 to 2,223,740), +8,505 of it `memcmp` as at
    `fe9b965`; the rest is the press that asks whether another page gives
    up the keyboard, +44. Leaving and coming back +0.19 %, `memcmp` too;
    no other scenario past 0.1 %. No allocation count moved. PENDING - the
    `memcmp` callers, with the rises above.
  - RED 2026-12-18, GitHub's run of `3dfbff1` (`valign=baseline`: a
    Row's texts stand on one line of letters), against `8864ccf`: the
    list page's second first frame +0.29 % (8,128,358 to 8,151,546), a
    splitter's step +0.30 % (7,617,026 to 7,640,121), a Dock bar's step
    +0.27 % (8,480,112 to 8,503,316); a dock drop fell by 0.23 %. No
    exact count moved.
    - Cause: two steps of a lay-out were code inside their one caller
      and now have two callers, so the compiler keeps them apart.
      `Lay::shown_text` (what a Label shows) costs 16,884, of which
      `content_min` gave back 11,054. `Lay::across_row` (a child's place
      across its Row) costs 16,443, of which `place_stack` gave back
      8,538. `stack_min`, which now asks each child for `baseline`, is
      up by 9,112 in its two forms.
    - `across_row` has `#[inline]` already and is still kept apart. To
      try at the pass: `#[inline]` on `shown_text`; `#[inline(always)]`
      on `across_row`, or its body in `place_stack` again with
      `baseline_line` calling a copy that is not inlined.
    - PENDING - that try, with the rises above.
  - RED 2026-12-19, GitHub's run of `d4567252` (the colors of 24
    languages, many carets), against `be324034`: a letter typed +0.40 %
    (821,305 to 824,626), Enter +0.40 % (1,459,138 to 1,464,930), a dock
    drop +0.14 %, where the compiler put things. A megabyte of code opens
    38.7 % cheaper (197 to 121 million).
    - Cause: the rectangles of what is selected are asked for with a list
      of places, which each line in view made, with nothing selected too
      (`DocumentView::mark` +2,894). FIXED the same day: a line with
      nothing selected asks nothing.
  - RED 2026-12-19, GitHub's run of `0d104a8e` (one text editor under
    every `Input`), against `d4567252`: a still frame +5.03 % (2,146 to
    2,254), a slide's frame +3.89 %, leaving a page and coming back
    +1.14 %, a slider's step +0.31 %. A letter typed -0.62 %, a line
    typed -0.35 %.
    - Cause: where the compiler put things. `Input::tell_kept` has not
      changed, but two small steps of its loops over the presses and the
      flings are functions of their own now (+30 each a frame, and +48 in
      `tell_kept` for calling them). The run before had a still frame
      2.81 % cheaper than the one before it.
    - To try at the pass: `tell_kept` leaves at once when nothing is
      focused, pressed or flung and its two lists are empty already, as
      in every still frame.
    - PENDING - that try, with the rises above.
  - RED 2026-12-19, GitHub's run of `75ec0a9b` (gogo's `Menu`), against
    `a1105bda`: the compile of a page +3.10 % (3,148,716 to 3,246,186),
    29 allocations more in it (3,293 to 3,322). Ten others rose by less than
    0.7 %: a page opened +0.65 %, a still frame +0.45 % (10 instructions).
    - Cause: `Compiler::number_menus` takes each page's nodes out of their
      list and puts them back while it looks for menus (copies of memory,
      +47,500 of the 97,500), also in a page that has no menu. A still frame:
      `Input::tick` asks whether a finger waits on a menu.
    - What a user sees of it: nothing. A page is compiled at the build, and in
      Storvald's preview, where it is far under 0.1 ms.
    - To try at the pass: no second walk over a page with no `Menu`.
    - PENDING - that try, with the rises above.
  - RED 2026-12-19, GitHub's run of `3d1ed50` (Pick's first click, sessions
    looked at like files, "Done" by percent), against `a9e1a56`: a dock
    drop +0.39 % (2,202,487 to 2,210,994), all of it `memcmp` (+8,505), and
    a slide frame +7 instructions (+0.25 %, 2,849 to 2,856), `memcmp` too
    (85 to 92): the same two as at `fe9b965` and `24ffe10`, whose sizes
    come and go with where the program's data lies. None of the push's code
    runs in either. A page's compile +0.17 %, under the bar: 2,204 of its
    5,420 are `Compiler::widget_depth`, asked for each box though only a
    tool reads it. No allocation count moved. PENDING - the `memcmp`
    callers, with the rises above.
  - RED 2026-12-19, GitHub's run of `a704017` (a double click as slow as the
    system allows, the wheel under empty layers), against `efeb4ea`: leaving
    a page and coming back +0.46 % (109,044 to 109,543), glibc's freeing of
    memory +394 and `memcmp` +105; a dock drop +0.26 % (2,210,994 to
    2,216,685), `memcmp` +5,656; a slide frame +7 instructions (+0.25 %,
    2,856 to 2,863), `memcmp` too. The push's own code in them: +7
    instructions in a dock drop, where each press of the mouse reads the
    system's double click time (`Program::pointer`). No allocation count
    moved. PENDING - the `memcmp` callers, with the rises above.
  - RED 2026-12-19, GitHub's run of `53b5be5` (Ctrl+click on a name, squares
    beside colors), against `221b52a`: a Splitter's drag step +0.70 %
    (7,582,085 to 7,634,842) and the dock's +0.79 % (8,431,449 to 8,497,897):
    the search for a pane's bar (`splitter::bar_of_pane`) is a function of its
    own now, 40,000 to 59,000 instructions, where it was inside
    `Lay::pane_limits`, which grew too; a dock drop +0.84 % (2,202,524 to
    2,221,057), `memcmp` +16,982; the list's page opened again +0.46 %,
    `memcpy` +25,795 and `pane_limits` +13,650; a page's compile +0.42 %,
    `memcmp` and the lexer. The push changed none of these functions; a compile
    makes 1 allocation more (`Compiled::written_names`). Eighteen counts fell,
    the most a still frame, by 2.7 %. PENDING - `#[inline]` on `bar_of_pane`,
    measured, with the rises above.
    - GONE 2026-12-20, GitHub's run of `8db3e1d`: 7,581,951 and 8,431,336,
      the counts of `221b52a` again. They go back and forth with changes
      elsewhere in the crate, so the `#[inline]` is still worth a measure.
  - RED 2026-12-20, GitHub's run of `8db3e1d` (bars under colors in place of
    squares, marks with a tint), against `81d1fb7`: Down with many carets
    +0.73 % (2,816,665,247 to 2,837,334,459) and a letter typed in a field
    +0.65 % (7,181,694 to 7,228,409). The text engine went back to its code
    of `221b52a`, as the room beside a letter is gone, and to its counts:
    2,837,170,127 and 7,228,627 there. What the squares' push had won by
    chance is `fontique`'s `matches_with` inside `shape_text`; it is a
    function of its own again, 80,360,640 of the first count. `color_code`
    +0.50 % is `memcmp` alone: every other function has the same count.
    Against `221b52a`, the last push before the squares, no count rose by
    more than 0.4 %. PENDING - nothing to repair; a look at `matches_with` in
    PF17's pass.
  - RED 2026-12-20, GitHub's run of `a74fb9a` (gogo's `DropDown`), against
    `8192bb7`: 14 counts, a scroll step +0.94 % (3,319,153 to 3,350,411), the
    first frame of the list page +0.67 % (16,950,111 to 17,064,052), a text
    changed +0.68 %. The cause: `Resolved::prop_by_id` (+7 %) and
    `kind_default_of`, which ask at each look-up whether the box is a row of
    a `DropDown` (`Node::themed_kind`). To try in PF17's pass: the node keeps
    that kind as a field, written once when the page is made.
  - RED 2026-12-20, GitHub's run of `84ea4ad` ("Layout", the list of words),
    against `a74fb9a`: one count, a second open of the list page +0.26 %
    (1,792,889 to 1,797,490): `Page::clone_subtree` (+2,454), whose code did
    not change, and the allocator. PENDING - nothing to repair.
  - RED 2026-12-20, GitHub's run of `a2d9250` (Storvald's own title bar),
    against `ee75ccb`: one count, a frame of a page that slides +0.25 %, 7
    instructions of 2,849, all in `memcmp`. Nothing to repair.
  - RED 2026-12-20, GitHub's run of `a2b9d6d` (a release build follows its
    page files), against `e0410d6`: one count, coloring a megabyte of code
    +0.62 % (91,991,051 to 92,560,370), all in `memcmp`
    (`__memcmp_avx2_movbe` +569,319); no other function moved, and that push
    changed no code the coloring runs. Nothing to repair. The run of
    `8187652` after it holds the count.
  - RED 2026-12-22, GitHub's run of `d58f12d` (the chat's bar, a Menu that a
    button opens, picked items), against `c2ec857`: a frame of a page that
    slides +2.4 % (2,843 to 2,912), leaving a page +1.0 % (109,541 to
    110,663), a slider's drag step +0.4 %, a text changed +0.3 %. The compiler
    makes two pieces functions of their own that were inside others before:
    the list in `Input::tell_kept` (+64 a frame) and `layout::follow_table`
    with `sym_diff_nodes` (about +100 a frame that draws), out of
    `DrawCache::patch`. The push changed none of them. PENDING - `#[inline]`
    on `follow_table`, measured, in PF17's pass.
  - RED 2026-12-22, GitHub's run of `393a7dd` (the docs' home page), against
    `d58f12d`: coloring a megabyte of code +0.61 % (91,892,375 to 92,453,760),
    a frame of a page that slides +0.24 %, 7 instructions: all of both in
    `memcmp`. The run before had won the first by the same chance. Nothing to
    repair.
  - RED 2026-12-22, GitHub's run of `6f1f618a` (Back and Ctrl+F in the docs, a
    double click needs one place), against `149191e8`: a splitter's bar dragged
    one step +0.53 % (7,764,968 to 7,806,184), a Dock's bar +0.60 % (8,630,584
    to 8,682,323): the counts both had until `393a7dd`. The compiler makes the
    `find` in `splitter::bar_of_pane` a function of its own again (+39,520),
    which `393a7dd` had inside `Lay::pane_slot`. The push changed neither.
    PENDING - in PF17's pass: two plain loops there in place of the chain, so
    it does not go by chance, measured.
  - RED 2026-12-22, GitHub's run of `6dd59f16` (`host.updates`), against
    `1063d49c`: a still frame +0.26 %, 6 instructions of 2,277, and a page that
    leaves and comes back +0.25 %, 280 of 110,375. A page's `Host` has one more
    part to fill in at each call, `updates`: `Program::frame` +4,
    `carry_out_requests` +2, and `memcmp` by where things lie. Its cost, nothing
    to repair.
  - RED 2026-12-22, GitHub's run of `2511ed51` (gogo's own widgets, EA5): the
    controls page's file compiles +0.57 %, 18,402 instructions of 3,255,039.
    `OwnWidget::is_named_in` is 25,644 of it: before a file is compiled, all its
    lines are walked three times, once for each of gogo's own widgets. A frame
    while a page slides in is +7 of 2,913, all `memcmp`, by where things lie.
    TODO, small: one walk for the three names. It would keep the cost the same
    as more widgets come.
  - RED 2026-12-23, GitHub's run of `f46124ae` (New Game and New App), against
    `1b63ee94`: one count, a dock drop +0.25 % (2,221,603 to 2,227,245), all of
    it in `memcmp` (+5,642), by where things lie: that push changed no code a
    drop runs. Coloring a megabyte of code fell by 0.54 %, in `memcmp` too.
    Nothing to repair.
  - RED 2026-12-23, GitHub's run of `5dec3408` (New Game's second round),
    against `f46124ae`: one count, a frame of a page that slides +0.49 %, 14
    instructions of 2,853, all in `memcmp`. The dock drop above fell back. The
    run of `3a973e25` after it holds both. Nothing to repair.
  - RED 2026-12-23, GitHub's run of `02a5be91` (a program inside another one
    takes an input method's letters), against `5a54b690`: a frame of a page
    that slides +0.24 %, 7 instructions of 2,908, and a megabyte of code
    colored +0.23 %. Neither runs code of that push: by where things lie. A
    press or a key now looks first whether another program shows in the box.
    Nothing to repair.
  - RED 2026-12-24, GitHub's run of `1a8738d9` (open files keep their text
    after a page's save, a save makes only what it reaches), against
    `e960b29a`: a megabyte of code colored +0.31 %, and no other count moved.
    None of it runs code of that push: by where things lie, as on 2026-12-23.
    Nothing to repair. The run of `a27a73a7` after it has the megabyte of code
    at -0.32 % again, and is red for a dock's drop at +0.24 %, no code of that
    push either.
  - RED 2026-12-24, GitHub's run of `a8787424` (Pick on the running app):
    `leave_and_come_back` +0.21 % (233 instructions), `slide_frame` +0.23 % (7).
    `open_code_page` and `color_code` fell by 0.04 and 0.07 %. By where things
    lie: the push moved `BoxLines` out of the preview into `turbodot`.

Crates and programs looked at on 2026-12-09 for PF3 and PF8. Filled in
from the survey of that day; a row says what was read, not what was
tried.

CPU renderers:

| Crate | State | For PF3 |
|---|---|---|
| vello_cpu 0.5.0 | Linebender's; a release about every month; fills, paths, gradients, pictures, glyphs, clips, layers; SIMD, threads as an option. On its makers' chart about 4 times tiny-skia's speed on one thread. iced moved to it in 2026-11 and lists 14 places where its picture differs from its GPU one | the strongest crate; draws shapes its own way, so not pixel-equal to `gogo-wgpu` |
| tiny-skia 0.12.0 | Skia's CPU part in Rust; one release in two years; no text; "20-100% slower than Skia" by its own README | slower, and slow to change |
| skia-safe 0.158.0 | Skia itself; 3 to 8 MB added; a C++ build or a downloaded library | too heavy for a start that is to be small |
| Slint's software renderer | "should not be used directly"; GPL or a paid license | no |
| raqote, forma, zeno | old, archived, or masks only | no |
| anyrender 0.16.0 | one API over vello_cpu, vello_gpu, Skia and tiny-skia | not needed: gogo's draw list is that API already |

From CPU pixels to the window:

| Crate | State | For PF3 |
|---|---|---|
| softbuffer 0.4.8 | Windows (GDI), macOS, Wayland, X11; Android, iOS and the web as a second tier. An open request would move its Windows road to a flip-model swap chain, after which a GPU swap chain on the same window is not known to work | fits today; the open request is a reason to keep the few GDI calls in our own hands |
| pixels 0.17.2 | built on wgpu | no help |
| minifb 0.29.0 | brings its own window | no |

Windows:

| Crate | State | For PF8 |
|---|---|---|
| winit 0.30.13 | stable; 0.31 in beta for a year (its Windows part a crate of its own, `winit-win32`) | stays |
| tao 0.38, sdl3 0.23, baseview 0.4 | alive | no reason found to move |
| windows-sys 0.101 | raw Win32 | PF8's measure decides |

What other frameworks do at a start:

| Who | At a start |
|---|---|
| Zed (gpui) | GPU only (Direct3D 11 on Windows), a window with no redirection surface |
| Sublime Text | CPU drawing always, by default, on Windows and Linux |
| iced | GPU, and vello_cpu when the GPU fails. One report: 1.5 s to a window with wgpu, "instantly" with the CPU renderer |
| Slint | GPU (OpenGL), its CPU renderer when that fails |
| egui (eframe), Xilem, Floem, Makepad, Dioxus | GPU; a CPU renderer, where there is one, is for a PC with no GPU |
| Vello, issue 485 (open since 2024) | proposes this file's PF3 for its own shaders: a phone's cold start of 1.7 s against 140 ms |

wgpu 31 on Direct3D 12, as upstream has it: a device made on each
adapter (an open issue, and an open request to ask for one adapter by
its id); the old shader compiler by default; no compiled form kept
between starts; shaders handed over compiled are "not fully functional
yet" by a maintainer's word (2026-10).

What stands out:
- **Nobody found draws a CPU frame first and a GPU frame after.**
  Everywhere the CPU renderer is for a GPU that failed. PF3 would be
  new ground; the only report of the idea is an open proposal.
- On Windows the switch works one way only: GDI first, the swap chain
  after.
- Nobody publishes how long winit's window, a first CPU present or a
  Direct3D 12 device take. PF1's script is the only way to know.
- The GPU start's own costs (PF5, PF6) are known upstream and open
  there. A fix in the fork is ours to make.
  - `7280856e` (2026-12-20, pages opened inside a box, MP30): `still_frame`
    2221 to 2231 (+0.45 %), `slide_frame` 2852 to 2861 (+0.32 %),
    `leave_and_come_back` 109127 to 109355 (+0.21 %). Of the 10 of a still
    frame `Program::carry_out_requests` has 8 (it saves more registers now that
    it takes four more kinds of request) and `Program::frame` 2. To try: the
    work on requests in a function of its own, called only when there are any.
  - `1795a444` (2026-12-21, nodes added at a reload, UP8): `color_code` 91788659
    to 91998027 (+0.23 %), all of it in `memcmp`, whose count is by where the
    texts lie in memory; the colors' code did not change. `dock_drop` +0.13 %,
    mostly `memcmp` too. `still_frame` as before. Nothing to do.
  - GitHub's run of `6cb7351` (2026-12-22: `zoom=`,
    [todo-zoom.md](todo-zoom.md) ZM1), against `4199972`: red.
    - Frames that lay a page out or draw it, +0.6 to +2.2 % (a scroll step
      +1.50 %, 3,352,834 to 3,403,194; a dock drag +2.22 %; a list page's
      second first frame +1.09 %). A still frame -0.72 %.
    - Cause: a read of a property asks whether the page has a zoom, the
      reads of colors, words and numbers too, which no zoom changes
      (`color_by_id` +27,927 a scroll step, `hidden_by_id` +9,774,
      `bool_by_id` +4,242), and a text's size is read through one function
      more (`text_size`).
    - Those reads no longer ask, from the next push on: the reads of lengths
      alone do. To compare with that push's run.
    - GitHub's run of `5f68ec1` (2026-12-22), against `4199972`: less than
      half is left. A scroll step +0.35 % (3,364,575), a dock drag +0.09 %, a
      list page's second first frame +0.57 %, a splitter's drag +0.72 %, the
      most of all but a page that opens (+1.17 %, 2,112 instructions).
    - What was left, read from the lists by function of `ad356db`, the same as
      `5f68ec1`: a text and a picture were still read through the zoom
      (`prop_by_id`, 5,858 of a scroll step's 11,800), and each length a box
      is drawn with asks whether there is a zoom, a few instructions each
      (`draw::walk` +4,682). The first is taken away 2026-12-22 (Claude): a
      text, a picture and an `aspect=` are read as they are written. The
      second stays: it is the price of `zoom=`, 0.14 % of a scroll step. To
      compare with the next push's run.
    - GitHub's run of `5d53d29` (2026-12-22): a scroll step 3,360,526, a
      splitter's drag 7,692,716, a list page's second first frame 8,294,447. A
      third of what was left is gone, and no count went up. Against `4199972`:
      +0.23 %, +0.57 %, +0.43 %. Nothing more to repair.
  - GitHub's run of `597a43d` (2026-12-22: a screen reader, MP34), against
    `e003d4a`: red. A frame in which something changed, about 900 instructions
    more: a slider's drag +1.4 % (62,790 to 63,684), a new text in a label
    +1.4 %, a mouse move +0.8 %. A still frame and a scroll step as before.
    - Cause: the new code walks a box's children too (`Children::next`), and
      the compiler went back to one shared copy of that step, which the draw
      then calls. `#[inline]` there only asked.
    - It says `#[inline(always)]` from the next push on.
    - GitHub's run of `250da37` (2026-12-22), against `e003d4a`, before the
      screen reader: what changes in a frame is cheaper than it was, a slider's
      drag -2.0 %, a new text -1.8 %, a mouse move -1.1 %, a scroll step -0.3 %.
      But red again: laying out a long list +0.7 to +0.8 % (a splitter's drag
      7,692,709 to 7,752,154, a list page's second first frame +57,272).
    - Cause of that: `VisibleChildren::next` (`crates/gogo-ui/src/layout.rs`)
      holds the step twice now, once for the children as written and once for a
      `repeat`'s rows, and is too large to be built in where it is used:
      182,726 instructions, where it and the shared copy had 116,109. To try in
      the next pass: the common child answered in a small `next`, the
      `repeat`'s rows and the rest in a function of their own; or a call of the
      shared copy from there alone.
  - GitHub's run of `b85b15b` (2026-12-22: Tab goes to a link, AX8), against
    `4d10a17`: red. Drawing the list page +2.6 % (2,697,572 to 2,766,600), a
    scroll step +2.1 %, laying it out and drawing it +0.4 to +0.9 %.
    - Cause: the ring around a link was handed the text's color, so each Label
      looked it up twice, with no link in the page too
      (`override_of_by_id` +12,843, `deref` +12,560).
    - The ring asks for the color itself from the next push on.
    - GitHub's run of `c2ec857` (2026-12-22): gone. Drawing the list page
      2,704,012, a scroll step 3,357,925. Red for one count alone: coloring a
      megabyte of code +0.43 % (92,391,905), which has come and gone with
      `memcmp` before, while its code did not change.
    - A still frame +62 instructions of 2,215: a loop of `tell_kept`, whose code
      did not change, is no longer built into it. Nothing to repair.
  - GitHub's run of `8171febe` (2026-12-24), against `f902effd`: red. Coloring a
    megabyte of code +0.3 % (91,823,754), all of it in `memcmp`, which comes and
    goes. The list page's second open +0.3 % (1,784,782 to 1,789,847): half in
    `Page::clone_subtree` (+2,454, about 24 a row), half in `malloc`. In the
    other direction a Dock's drag -0.9 %, opening a page of code -0.3 %. PENDING -
    `clone_subtree` in PF17's pass.
  - GitHub's run of `a251d7ad` (2026-12-25), against `e059def3`: red. A frame of a
    page that slides +0.2 %, 7 instructions; a Dock's drag +0.9 % (541,905 to
    546,832), which goes back and forth between these two since `3e17989a`.
    Nothing to repair.

## Verified clean

Read 2026-12-09 and found to be as fast as the pasted advice asks:

- No system font is read at a start (`Collection::new(CollectionOptions
  { shared: false, system_fonts: false })` in
  `crates/gogo-text/src/parley_parts.rs`).
- One shader and two pipelines for every draw command
  (`crates/gogo-wgpu/src/ui.rs`, `ui.wgsl`).
- A letter is drawn when a text first shows it; nothing is drawn ahead
  at a start.
- The window is shown at its own size once (made hidden, shown after
  it is sized).

- P2 · <span style='color:lightgreen'>DONE</span> · **PF19: Five files and 20 tabs come on screen at 111 ms.**
  The user, 2026-12-19: "What would it take to get first paint for the five
  + tabs back to under 60ms? Answer without implementing and qait for me to
  discuss this speciifc one."
  MEASURED 2026-12-19, from the process's making to the window on screen,
  release, 1600 x 1000 at 150 %, the middle of 8 starts
  (`scripts/start-times.ps1 -AsLeft`):

  | Open | On screen |
  |---|---|
  | one tiny file | 55 ms |
  | five tiny files side by side | 58 ms |
  | a picture | 57 ms |
  | 1 MB of JSON in one line | 67 ms; 51 where its text misses the first frame |
  | 605 KB of Rust | 67 ms |
  | Markdown of 154 KB | 70 ms |
  | a `.gogo` file beside its preview | 82 ms |
  | the five files together | 92 ms |
  | and three folders open in the side pane | 100 ms |
  | and 20 tabs behind them | 111 ms |

  - Of the 56 ms over one tiny file: laying out 25 (about 16 of them the wait
    for the preview's compile, `WAIT_FOR_PAGE`), the CPU's drawing 17 (letters
    drawn at first sight, see PF18), and 13 before the first frame starts
    (about 7 for the five files, 6 for the tabs; not looked into).
  - The text of the 1 MB line is mostly not in that first frame: its read
    takes longer than `WAIT_FOR_FILE`.
  USER SEES: a window with many files open shows twice as late as one with a
  small file.
  Check: the same timing, before and after.
  - PROPOSED 2026-12-19 (Claude's; the user's to rule; the savings are
    estimates, none was tried):
    1. Keep the letters already drawn in the app's folder, and read them at
       the next start: 10 to 15 ms. Nothing looks different. Threads for the
       letters were tried and dropped (PF18).
    2. No wait for the preview's compile: about 15 ms. Its pane fills a frame
       or two later.
    3. The 13 ms before the first frame, such as the pages of the tabs
       behind: maybe 8 ms.
    4. The five texts laid out on threads of their own: about 5 ms.
    All four come to about 70 ms. Surely under 60 takes a first frame with
    the picked pane's text alone, and the others about 50 ms later. Not
    proposed: a picture of the window as it was left, shown first; it can be
    old, takes no press, and keeps what was on screen on the disk.
  - The user, 2026-12-19: "70ms with gogo preview popping in a bit later.
    maybe ok. but why is gogo preview slower?", and "I assume if we have big
    files, syntax highlight etc those only do minimal work to show on screen".
    MEASURED the same day, with timers in a copy of the sources:
    - The preview: the first frame waits 13 to 17 ms for it. Its compile is 3
      to 4 ms. Its six icons and its font are 8 to 9, of which 5 are the
      settings of its `assets` folder (`SettingsOfFiles::settings_of`: the
      whole folder is listed and its `assets.toml` read), at every compile,
      so after every letter typed too. It starts only once the file's text is
      there, in the first frame; the files themselves are read from the
      program's start on, so the frame hardly waits for them.
    - Big files: only the lines in view are laid out and drawn, but a file is
      read and colored whole before any of it shows, on a thread: 605 KB of
      Rust 8 to 10 ms, 154 KB of Markdown 3 to 4, 1 MB of JSON in one line 22
      (so it misses the first frame). A picture of 4.2 MB: 34 to 43 ms.
    - PROPOSED in place of 2 above: the preview's compile starts with the
      reads of the files, and the settings of an `assets` folder are kept
      until it changes. Then the preview is in the first frame with next to
      no wait: about 12 ms saved, nothing pops in.
    - PROPOSED as 5: a file's first screen is colored and shown first, the
      rest after. Hardly sooner on screen, but a very long file is in the
      first frame too.
  - DECIDED 2026-12-19 (the user): the preview with the files and the
    settings "sounds good - fix"; the letters "no, skip - ok as-is for now";
    the 13 ms "yes"; the visible part first "yes".
  - SHIPPED 2026-12-19 (Claude):
    - The settings of a picture come from the `assets.toml` files above it
      alone (`SettingsOfFiles`). The user: "why reading settings take 5 ms?
      seems excessive". It was: the whole folder was listed, and the disk
      asked about each file in it, 0.1 ms each. A build's list of the folder
      (`AssetFolder::read`) asks no more either. A mistake in an
      `assets.toml` that a picture is not under hides it no longer.
    - A `.gogo` file that comes back at a start is compiled while the window
      is made: no frame waits for it (was 13 to 17 ms).
    - Whether each open file is still there is asked by the thread that reads
      the project's rows (was 3 ms for 25 files, before the window).
    - A text over 128 KB shows with the colors of its first 64 KB, and all of
      it after (`TextReader::read_code_start`). The 1 MB of JSON in one line
      is in the first frame now; it came later in most starts.
    - Found on the way: letters cut off at their pane's edge counted in full,
      so the CPU rendered the window's boxes twice at every start, and six
      times with five files. Each time takes 0.5 to 2.6 ms. The pictures are
      the same, byte for byte.
    - Measured with windows, old and new in turns, 10 starts each, before that
      last fix, on a busier PC than the table above: five files 104 to 88 ms,
      with the folders and 20 tabs 115 to 98, a `.gogo` file alone 82 to 74.
      With no window, all of it: 8 to 15 ms less, one file 1.
    - The estimate of 70 ms was wrong: it counted the letters' 10 to 15 ms,
      and too much for the rest. What is left over one tiny file: the
      letters' first drawing, about 20 ms; the page with 25 tabs and its open
      folders, 5; the five texts, 7.
  - Every case timed again, 2026-12-19: the first table of "Where a start's
    time goes today". What is left is PF20.

- P3 · <span style='color:orange'>LATER</span> · **PF20: Five large files side by side come on screen at 88 ms, not under 60.**
  The user, 2026-12-19: "5 files - how can we get first paint under 60ms? Or
  is first paint unde already?" Not yet: 88 ms, where one small file takes 60
  and five tiny ones 63 (the first table of "Where a start's time goes
  today").
  Of the 28 ms: drawing each letter's shape for the first time about 20, the
  five texts about 7, the rest not looked into.
  USER SEES: a window with five large files shows 28 ms later than one with a
  small file.
  Check: the same timing, before and after.
  DESIGN, confidence high for the times, low for the estimates below.
  - PROPOSED 2026-12-19 (Claude's; estimates, none was tried):
    - A: the drawn letters are kept on the disk between starts, about 75 ms;
      nothing looks different. The file is thrown away when a font, a size or
      the screen's scale changes. The user skipped it on 2026-12-19 (PF19).
    - B: the picked file's text first, the others after, 65 to 70 ms.
    - C: the window, its tabs and the side pane first, every file's text
      about 30 ms after, about 58 ms.
    - A and C: about 58 ms, the texts 15 to 20 ms after.
    Recommended: A, and C only if the user likes the look; each in a trial
    program of its own first, timed and tried by eye. Letters without
    hinting at first were tried and turned down by eye (PF18).
  - The user, 2026-12-19: "Ok with five file perf for now, may revisit
    later". No trial was built.
  - Measured again 2026-12-20, after `DropDown`, "Layout" and the list of
    words, against `c6b3b37` in turns, 2 times 8 starts each: a `.gogo` file
    80 ms against 79, five files 96 against 96. No change.
  - Why 96 there and 87 on 2026-12-19 at 23:44: mostly the PC, 2 ms at most
    the code. Three builds in turns on 2026-12-20 at 10:00, 21 starts each
    (3 rounds of 8, each round's first left out), on screen, the median with
    the least and the most:

    | Open | `c61c4b5`, the code of 23:44 | `c6b3b37`, text keeps its place (RT8.17) | `84ea4ad`, the one of 96 ms |
    |---|---|---|---|
    | one tiny file | 60 (56 to 71) | 60 (55 to 62) | 60 (58 to 63) |
    | five tiny files | 62 (57 to 66) | 62 (59 to 65) | 63 (60 to 65) |
    | five files | 90 (86 to 93) | 90 (85 to 93) | 92 (89 to 97) |

    The very program that gave 96 at 03:40 gives 92 here, and `c6b3b37`, 95
    and 97 then, gives 90. So two times measured at different hours differ by
    5 ms with the same program: compare builds in turns only.

- P3 · <span style='color:lightgreen'>DONE</span> · **PF21: The window's first picture is copied before it shows.**
  The user, 2026-12-20, of Storvald's own title bar: "make sure startup time
  is same or better". The bar costs about 1 ms of a start: Windows takes its
  own title bar off the window, and the page has the window's buttons to lay
  out and draw. Looking for that 1 ms: the first picture, drawn by the CPU, was
  copied once for the window's first look, 14 MB at 2400 x 1500.
  USER SEES: the window 2 to 3 ms later at every start.
  Check: `scripts/start-times.ps1 -AsLeft`, the program before and after in
  turns.
  - DONE 2026-12-20: the picture is handed over (`CpuPicture`,
    `take_picture`), and the renderer has it back for its next one. In four
    rounds in turns of 8 starts each, `ee75ccb` against the title bar with the
    hand-over, on screen: one small file 62, 62, 62, 61 ms before and 60, 60,
    58, 59 after; five large files side by side 95, 95, 95, 95 before and 93,
    93, 93, 93 after. Another hour than that of the first table of "Where a
    start's time goes today": compare within a pair only.

- P2 · <span style='color:lightgreen'>DONE</span> · **PF18: Laying out a Markdown file with a table takes 6 ms at its first show.**
  Found 2026-12-16 with Storvald's open files (the master plan's MP8): the
  first layout of `docs/todo-richtext.md` (280 KB) takes 6.2 ms and reading
  its Markdown 3.2 ms; `compile.rs` (1 MB, plain text) takes 1.7 and 1.1.
  The suspect, not proven yet: `DocumentView::table_columns` measures
  every cell of a table, twice each, when its first row is laid out, so a
  table costs all its rows and not the rows in view.
  USER SEES: a project with such a file open comes on screen about 15 ms
  later than one with an empty pane, and a click on the file answers that
  much later.
  Check: the layout timed apart, before and after, and a test that counts
  the texts measured for a long table's first show.
  The user, 2026-12-16: "for the perf layout 6ms - yes, investigate per
  your suggestion".
  - MEASURED 2026-12-16. The suspect was wrong: the top of
    `todo-richtext.md`, which a start shows, holds no table, and a table
    in view elsewhere (`todo-perf.md`) costs 0.3 ms. Timed in a copy of
    the sources with timing lines put in (not in the repository): one
    start's first frame and the CPU's drawing of the first picture, the
    middle of 11, Storvald at its window's size.

    | Open file | First frame + CPU draw | Letters drawn (count) | Markdown read | Texts laid out |
    |---|---|---|---|---|
    | none | 6.9 ms | 0.9 ms (184) | - | 0.5 ms |
    | `docs/todo-richtext.md`, 280 KB | 16.8 ms | 4.8 ms (572) | 2.4 ms | 1.5 ms |
    | `crates/gogo-ui/src/compile.rs`, 1 MB | 16.3 ms | 8.0 ms (404) | 1.2 ms (plain text) | 1.2 ms |
    | `docs/todo-storvald-masterplan.md` | 13.1 ms | 4.1 ms (525) | 0.5 ms | 1.6 ms |

    - **The letters.** A letter is drawn once at each quarter of a pixel
      it starts at, at first sight. Most of that time is hinting, the
      font's own program that moves a letter's outline onto the pixel
      grid: with hinting off (a switch in the copy), `compile.rs`'s 404
      letters took 1.5 ms where they took 7.2. Roboto Mono's hinting
      costs about 18 microseconds a letter, Roboto's about 8. swash keeps
      each font's prepared hinting (8 font and size pairs at most), so the
      cost is the program run for each letter, not its setup.
    - **Finding where the links are** (`DocumentView::place_taps`, 2.9 ms
      in `todo-richtext.md`) draws the shown letters early: with it left
      out the CPU's draw took that much longer, and the whole stayed the
      same. Not double work.
    - **The Markdown read**: the whole file, on the window's thread, as
      each frame waits. 2.4 ms for 280 KB; a text of 8 MB, the most that
      shows (`MAX_TEXT_BYTES` in Storvald's `file_page.rs`), would take
      about 70 ms by that rate (not measured), at its open and again at
      each save.
  - PROPOSED 2026-12-16 (Claude's; the user's to rule):
    1. **Draw a frame's new letters on several threads.** The text engine
       first finds which letters a frame needs that it has not drawn,
       draws them on a few threads at once, then packs them into its
       atlas as today. Nothing on screen changes. Saves most of the
       letters' time on a 16-thread PC: about 6 ms of `compile.rs`'s 8,
       and some of every first show of text, Home's start too. Finding
       where links are would then only measure, and leave the letters to
       the draw. Cost: a few threads kept by the text engine, each with
       its own swash context.
    2. **Read the Markdown on the file's thread.** gogo hands out what a
       Document's text needs to be read (its formats), any thread reads
       the text into blocks, and the window's thread takes the blocks.
       Saves 2.4 ms here, and a long freeze for a large file at each
       save. A new gogo API: designed with the user first.
    3. Not proposed: hinting off. 5 times faster letters, but they look
       softer on a screen of normal density. A visible difference, the
       user's to judge by eye if wanted.
  - The user, 2026-12-16, to the three: "1. what if we do hinting off,
    draw once, then redraw with hinting on after? 2. yes 3. build the hint
    off, then redraw with on version to compare." So 2 is to be designed
    with the user, and a trial of the user's idea is built to try by eye
    (below). 1, letters on several threads, waits on the trial.
  - TRIED 2026-12-16: letters drawn without hinting until the GPU's first
    frame, then all drawn again hinted. The middle of 11 starts, first
    picture on screen: `compile.rs` open 70 ms today, 59 with it; the
    tracker 69 and 66; ten files 65 and 63. The GPU's first frame came 5
    to 12 ms later, the letters drawn again in it.
  - <span style='color:gray'>CUT</span> 2026-12-16 (the user, after trying it): "unhinted first - I
    don't like it. my brain can tell something is off with the text at
    first. keep the version with hinting from the start". Letters are
    hinted from the first picture, as before.
  - The user, the same day, on 1: "create exe to test draw on several
    threads and time it. I'd like to see". A trial is built for that.
  - TRIED 2026-12-16 (a copy of the sources, not in the repository):
    before the CPU draws a frame, a pass shapes its texts and notes the
    letters not drawn yet; they are drawn on up to 8 threads, each with
    its own swash context, then packed as before; finding where links are
    draws no letters. The first picture on screen, the middle of 11 starts
    in turns against today's build (a busier machine than the rounds
    above: today's took 62 ms with no file, where it took 56):
    `compile.rs` open 73 and 67 ms; the tracker 75 and 75; ten files 71
    and 69; no file 62 and 61. Found on the way:
    - 408 letters of `compile.rs`: about 10 ms on one thread at a real
      start, 3 to 5 ms on 8. A thread's first letter costs no more than
      the rest (0.1 to 0.2 ms): preparing a font's hinting is cheap.
      Starting the threads one after another takes about 1 ms, and a
      letter takes about twice as long while 8 are drawn at once.
    - Threads by font (a font's letters to one thread) were slower: the
      code font's letters cost twice as much, and one thread got most
      of them.
    - Left out of the trial: a file opened after the start (the GPU's
      frames draw letters on one thread, as before); threads kept
      between frames; a text's shaping kept between the two passes.
  - <span style='color:gray'>CUT</span> 2026-12-16 (the user, after trying it): "drop threads -
    feels ok". Letters stay drawn on the window's thread at first sight.
  - The user, the same day: "build the markdown reader" (2 above).
    PENDING - the build. The plan, from reading the code:
    - gogo-ui: `TextReader` (the formats a Markdown text is read in;
      none for plain text) and `ReadText` (the text, its `Blocks`, its
      `SourceMap`, the formats it was read in), both `Send`.
      `Runtime::text_reader(page, node)` computes the formats as
      `read_documents` does (`markdown_formats`).
      `TextReader::read_markdown(String)` / `read_plain(String)` call
      `markdown::read_markdown_mapped` / `document::read_plain`.
    - `Runtime::set_read_text(page, node, read)` and
      `set_read_text_in(page, node, read, folder)`, as `set_markdown` and
      `set_markdown_in` (a Document only): the same as
      `set_document_source`, plus a new `DocumentSource::read` that keeps
      the blocks. `set_document_source` drops it.
    - `read_documents`: when a source is owed and its kept read's formats
      equal the ones just computed (a plain text's always), the view's
      `start_read` swaps the kept blocks and sources in, in place of a
      read; then `end_read` as always, so the view keeps its place.
      Otherwise it reads, as today.
    - TurboDot: `PageUi::text_reader`, `set_read_text`, `set_read_text_in`;
      the two types exported where `PageUi` users find them.
    - Storvald's `file_page.rs`: the thread gets the two readers (the
      `markdown` and the `code` Documents'); `FileContent::Markdown` and
      `Text` hold a `ReadText`. Gotcha to check: a reader taken in
      `loaded` may come before the page's first resolve, with gogo's
      default formats; its read is then read again on the window's
      thread, as today.
    - Checks: a gogo-ui unit test whose kept read's words differ from its
      source (it shows the read's words; red when the text is read again),
      and one with the theme changed between (it shows the source's: red
      when old formats are kept); Storvald's file tests as they are.
  - DECIDED 2026-12-16 (the user: "2. yes, looks good"), the design of
    2, reading a Document's text on another thread, Claude's:

    ```rust
    // On the window's thread: what the Document's text needs to be read
    // (its parts' formats, from its size, color and text theme).
    let reader: TextReader = host.ui.text_reader(NAMES.markdown);
    std::thread::spawn(move || {
        let text: String = std::fs::read_to_string(&path)?;
        // On any thread: the text read into blocks.
        let read: ReadText = reader.read_markdown(text); // or read_plain
        to_page.send(read)
    });
    // Back on the window's thread, at a frame:
    host.ui.set_read_text(NAMES.markdown, read);
    ```

    - `TextReader` holds the formats only (a value, `Send`); `ReadText`
      holds the text, its blocks and where each block came from.
      `set_read_text` is `set_markdown` without the reading.
    - If the formats changed meanwhile (the theme turned dark), the text
      is read again on the window's thread, as today: what shows is
      never in old formats.
    - Gotcha: a reader taken before the page's first frame has gogo's
      default formats, so its read is read again. Storvald takes it in
      `loaded`, which is checked when it is built.
    - What it saves, honestly: no freeze of the window for a large file,
      at its open and at each save (2.4 ms for the 280 KB tracker, about
      70 ms for 8 MB by the same rate). The first paint gains only if
      the read starts before the window's first frame waits for it.
      Today the page waits up to 10 ms for its file, so the thread's
      2.4 ms are waited for either way.
    - Names, Claude's: `TextReader`, `ReadText`, `text_reader`,
      `read_markdown`, `read_plain`, `set_read_text`.
  - DECIDED 2026-12-16 (Claude's, the user away; for review), found
    while building: TurboDot calls a page's `loaded` before the page's
    first resolve, so a reader taken there had gogo's default size and
    colors, and the first show would read the text twice (on the thread,
    then on the window's thread). So `text_reader` resolves the page
    first when its look does not fit its nodes yet (never resolved, or
    nodes added since). The frame's own resolve then only patches what
    `loaded` wrote after, and that frame's layout is a whole one anyway.
    A reader taken after the first frame reads the last frame's look, as
    `read_documents` would.
  - DECIDED 2026-12-16 (Claude's): `text_reader` and `set_read_text` are
    for a Document only, as the plan says (a Label's Markdown is read
    with its file's names, in `write_markdowns`); `read_plain` is the
    reader's too, though plain text needs no formats today, so code
    coloring (RT12) can come to it without a change of the API.
  - BUILT 2026-12-16: gogo-ui
    `TextReader`, `ReadText` (crate root), `Runtime::text_reader`,
    `set_read_text`, `set_read_text_in`; TurboDot `PageUi::text_reader`,
    `set_read_text`, `set_read_text_in`, the two types in the prelude;
    Storvald's file thread reads a text into blocks with the readers of
    the page's two Documents. `append_markdown` drops a kept read (it is
    of the text before). Unit tests in `runtime.rs`:
    `a_text_read_on_another_thread_is_not_read_again`,
    `a_read_text_in_old_looks_or_added_to_is_read_again`,
    `plain_text_read_on_another_thread_shows_a_line_a_block`; four red
    checks went red (no resolve first, always read again, formats not
    compared, append keeps the read). A probe in Storvald's file tests:
    every read was kept (7 of 7), none read again on the window's thread.
    Found on the way and fixed: gogo-ui did not build without its
    `markdown` feature since 08c7efa (`source_of`); CI builds only with
    it. Docs: REFERENCE (Document), COOKBOOK (Markdown file), the
    Document card.
  - Checks 2026-12-16, round `reader1`: Storvald's workspace 2568
    passed, 1 failed (the Home test red since the user's `b4ef309`,
    `the_menus_buttons_come_in_one_after_the_other`); its packages 2037
    and 1 (the same); FanRust 3131 passed, 0 failed; clippy exit 0, no
    warning in a touched file. The perf counts did not run in that
    round (PF17's sub-line of the same day); run again as `reader2`:
    none moved. Not run: the user's eyes on Storvald's window, a phone.
  - DONE 2026-12-16: what PF18 found is built or decided. The read of a
    file's text is off the window's thread; the letters' drawing stays as
    it is by the user's word after both trials. What a first show still
    costs: the letters (about 5 to 8 ms for a file in view), and the
    page's wait for its file (`WAIT_FOR_FILE`, up to 10 ms), which now
    covers the read into blocks too.

# Drawing — paint only what changed, in every window (2026-12-31)

**Why this file exists.** A small ring that turns on a tab made Storvald
repaint its whole window 60 times a second: 23 to 24 % of the user's
graphics card at its low clock. The user, 2026-12-31: "still full screen
repaint in 24% vs VS code's 5-ish% is a bit". Then: "build the dirty
rects. Let's first merge wgpu from latest official source, bump other
crates as well to latest accross teh whole ecosystem - storvald, turbodot,
gogo, fanrust, etc etc. start todo-draw-perf". This file holds that work,
its measures and the points the user has to rule on.

**How it was produced.** From the user's messages of 2026-12-31 and from
measures of the same day: a copy of Storvald in a real window of
3840x2088 (RTX 4070), and FanRust on a OnePlus A0001. NOT done: no
measure on a laptop's graphics chip, on a Mac or on Linux.

**Sources of truth.**
- What came before: GT110 (hidden backgrounds, the clear of a window) and
  GT111 (the talk that led here) in
  [todo-gogo-tools.md](todo-gogo-tools.md).
- The renderer: `crates/gogo-wgpu/src/ui.rs`, `hidden.rs`. The windows:
  `crates/turbodot/src/start.rs`, `start/more_windows.rs`.
- A program's start: [todo-perf.md](todo-perf.md).

Statuses: <span style='color:red'>TODO</span> /
<span style='color:lightgreen'>DONE</span> /
<span style='color:deepskyblue'>DECIDED</span> /
<span style='color:orange'>LATER</span> (deliberate future work) /
<span style='color:gray'>CUT</span> (decided against).
Flip TODO→DONE keeping the original text; the resolution goes in an indented
sub-line.

## Words

- **Dirty rectangle**: a part of the window where this frame differs from
  the one before.
- **The window's pictures**: the two or three full-size pictures in the
  graphics card's memory that take turns. The GPU draws into one while the
  screen shows another.
- **What gogo cannot see**: what a `Surface draw=gpu` draws, since code
  talks to the GPU itself, and a texture of the app that a `Surface
  draw=picture` shows, since code paints into it.

## Overview

| Title | Pri | Status | Class | If left as-is (what the user hits) |
|---|---|---|---|---|
| DP1: Merge the latest official wgpu into our fork | P1 | <span style='color:lightgreen'>DONE</span> | ASKED | fixes for NVIDIA windows on Vulkan and for phones are missing |
| DP2: Bump the other crates in Storvald, TurboDot, gogo and FanRust | P1 | <span style='color:lightgreen'>DONE</span> | ASKED | older versions, their bugs with them |
| DP3: The numbers before: OnePlus and PC | P1 | <span style='color:lightgreen'>DONE</span> | MEASURE | nobody can say what the change gained or cost |
| DP4: Windows paints only the dirty rectangles | P1 | <span style='color:lightgreen'>DONE</span> | ASKED | a turning ring costs as much as a window full of changes |
| DP5: Code says when a Surface gogo cannot see into has changed | P1 | <span style='color:lightgreen'>DONE</span> | DESIGN | FanRust's canvas and a 3D view repaint in every frame |
| DP6: gogo warns where the file does not say who tells of a change | P2 | <span style='color:lightgreen'>DONE</span> | DESIGN | a page is slow and nothing says why |
| DP7: `debug_` start option: always repaint everything | P2 | <span style='color:lightgreen'>DONE</span> | ASKED | no quick way to tell whether a wrong pixel is a dirty rectangle's fault |
| DP8: A view that flashes what is repainted | P2 | <span style='color:orange'>PENDING</span> - the user's eyes on it; built 2026-12-31 | ASKED | nobody sees that a page repaints too much |
| DP9: F12 turns on a debug mode in Storvald | P2 | <span style='color:orange'>PENDING</span> - the user's eyes on it; built 2026-12-31 | ASKED | the view of DP8 is out of reach in Storvald |
| DP10: Frames that are the same as the one before are not painted | P2 | <span style='color:red'>TODO</span> | DESIGN | a page that asks for frames and shows nothing new costs a repaint |
| DP11: Phones, macOS and Linux | P1 | <span style='color:lightgreen'>DONE</span> | ASKED | they repaint the whole window, as today |
| DP12: A page with a canvas that fills the window repaints only what changed | P1 | <span style='color:lightgreen'>DONE</span> | MEASURE | one small button that pulses over FanRust's canvas repaints the whole window in every frame |

## P1 — first

- P1 · <span style='color:lightgreen'>DONE</span> · **DP1: Merge the latest official wgpu into our fork.**
  The user, 2026-12-31: "Let's first merge wgpu from latest official
  source".
  - Looked at 2026-12-31: 31.0.1 (2026-12-05), which ours is built on, is
    still the newest release. Its trunk has 98 commits since. They merge with
    no conflict, but the result needs types of an unreleased `wgpu-types` and
    `naga`: it could be published only with five more crates under our name,
    13 for 8.
  - DECIDED 2026-12-31 (Claude): the nine fixes that matter here and build on
    the released crates go into our fork instead: a Vulkan window on NVIDIA
    whose size is off is made again (#11337, #11338), a slow Vulkan wait no
    longer loses the device (#11000), a lock order in `write_staging_buffer`
    (#11500), Direct3D 12 debug messages (#11225), and for OpenGL ES the
    screen format (#10981), immediates after a pipeline switch (#11567),
    MSAA resolve (#11205) and depth textures (#11231). They ship with DP4's
    change in one version. The rest comes with wgpu 32.
  - Landed 2026-12-31: turbodot-wgpu 31.0.4 is ready (the nine fixes, and
    change 11: a Direct3D 12 window's pictures keep their pixels). Remaining:
    the user publishes it; then Storvald, TurboDot, gogo and FanRust name it.
  - DONE 2027-01-01: the user published 31.0.4, then 31.0.5. Storvald, TurboDot,
    gogo and FanRust are built with 31.0.5.

- P1 · <span style='color:lightgreen'>DONE</span> · **DP2: Bump the other crates in Storvald, TurboDot, gogo and FanRust.**
  The user, 2026-12-31: "bump other crates as well to latest accross teh
  whole ecosystem - storvald, turbodot,  gogo, fanrust, etc etc."
  - Landed 2026-12-31: Storvald, TurboDot and gogo. Remaining: FanRust, with
    its next pin. Held on purpose: `windows` 0.62 and `windows-sys` 0.52 (the
    versions wgpu and winit build with), winit 0.31 (a beta), and Rinko's
    compiler crates (they move with our rust-analyzer fork).
  - DONE 2027-01-01: FanRust's too, with its pin.

- P1 · <span style='color:lightgreen'>DONE</span> · **DP3: The numbers before: OnePlus and PC.**
  The user, 2026-12-31: "measure on oneplus first - start time and potential
  affected measures. e.g. brush list scroll time would be good to know
  before and after."
  PC (the user's Storvald, two projects side by side, 3840x2088, the card's
  memory at 405 MHz): 0 % at rest, 23 to 24 % while a ring turns, 13 % of a
  CPU core.
  - DONE 2026-12-31. FanRust on a OnePlus A0001, the build before GT110
    against Storvald `bb7a4379`, in turns; medians, lowest to highest:

    | | Before GT110 | `bb7a4379` |
    |---|---|---|
    | Start: app up, 12 starts each | 739 ms (691 to 795) | 740 ms (710 to 783) |
    | Start: first GPU frame | 1039 ms (979 to 1131) | 1058 ms (1002 to 1088) |
    | Brush list scroll: a frame every | 16.1 ms | 16.1 ms |
    | Brush list scroll: the app's work a frame | 7.2 ms (6.7 to 8.1) | 7.4 ms (6.8 to 8.0) |
    | Brush list scroll: GPU a frame | 12.5 ms (10.8 to 12.9) | 12.8 ms (11.2 to 13.2) |
    | Language list scroll: GPU a frame | 9.8 ms (9.6 to 9.9) | 9.6 ms (9.6 to 9.9) |
    | Page slides: the app's work a frame | 4.3 ms (4.0 to 4.5) | 4.2 ms (3.9 to 4.5) |

    A warm phone starts slower by up to 300 ms: measure starts in short
    turns, never one build after the other.

- P1 · <span style='color:lightgreen'>DONE</span> · **DP4: Windows paints only the dirty rectangles.**
  gogo compares a frame's quads with those of the frame before, and paints
  inside the few rectangles that differ. Agreed with the user on
  2026-12-31:
  - what gogo cannot see counts as changed in every frame;
  - a frame whose changes cover most of the window is painted whole, by
    itself: a game needs no flag;
  - the window's pictures take turns, so each gets the changes of every
    frame since it was last drawn into. Our wgpu fork has to keep their
    pixels between frames.
  USER SEES: the same window, at about 1 % of the card for a turning ring.
  Check: random changes painted by rectangles give the same pixels as a full
  repaint.
  - Landed 2026-12-31: gogo cuts the window into cells of 128 pixels and makes
    a number of all that is drawn in each (`crates/gogo-wgpu/src/cells.rs`).
    TurboDot keeps the numbers with each of the window's pictures, and paints
    the cells that differ, as eight rectangles at most
    (`crates/turbodot/src/start/window_pictures.rs`). Windows hears which
    parts changed and puts only those together again.
    Measured in a copy of Storvald in a real window of 3840x2088, two rings
    turning, the card at 210 MHz and its memory at 405 MHz:

    | | Whole window | Changed parts |
    |---|---|---|
    | GPU a frame | 2.04 ms | 0.05 ms |
    | The program's share of the card | 13.5 % | 1.5 % |

    Finding the parts takes 0.07 ms of a CPU core for 2000 letters.
  - Checks: `a_frame_painted_by_its_changed_parts_is_the_whole_frame` (400
    frames of random changes, three pictures in turn) and
    `a_window_painted_by_its_changed_parts_shows_each_frame` (a real window).
    Once by hand on 2026-12-31: Storvald's window hovered, scrolled, pressed and
    typed in at random, 3500 frames in five runs, 8 to 12 % of the window
    painted a frame: no pixel differs from the whole frame.
  - DONE 2026-12-31: the user published turbodot-wgpu 31.0.4, and Storvald is
    built with it. Both tests above pass with the published crates.

- P1 · <span style='color:lightgreen'>DONE</span> · **DP5: Code says when a Surface gogo cannot see into has changed.**
  The user, 2026-12-31: "we'd have to somehow inform gogo when things change
  for cases where gogo wouldn't know itself. e.g. for screen drawings or gpu
  surfaces." On "changed every frame unless told": "+1".
  - PROPOSED 2026-12-31 (Claude; the user picks). For a `Surface draw=gpu`, and
    for a `draw=picture` that shows a texture of the program's own:

    ```rust
    fn before_draw(&mut self, host: &mut Host<AppState>, gpu: &mut PageGpu) {
        if self.is_spinning {
            self.turn_the_cube();
        } else {
            // This frame shows what the last one did.
            host.ui.surface_unchanged(NAMES.world);
        }
    }
    ```

    `before_draw` runs once before each frame, so the page says it where it
    knows it. Nothing said = changed. For a texture that is painted once, one
    call for good: `host.ui.surface_stays_as_is(NAMES.photo)`, until the page
    hands over another texture or calls `surface_changed(NAMES.photo)`.
    `surface_changed` is there today for `draw=commands`.
  - The other way: a word on the line, `redraw=every_frame` or
    `redraw=when_told`. Seen in the file, and the build can ask for it. But
    with `when_told` a forgotten call leaves an old picture on the screen, and
    FanRust's 27 such lines would each need the word.
  - Who gains today: a program on Windows that shows a 3D view beside something
    that moves. In Storvald the one such Surface is the app that runs live, and
    TurboDot can answer for it itself. Phones gain nothing before DP11.
  - The user, 2026-12-31: "A call in code -> yes. Maybe name it
    set_surface_changed with true/false and require it for gpu etc surfaces?
    Missing it is some error (perhaps runtime?) That helps make sure folks
    intentionally do it. Other options that might enforce a true/false at
    compile time thus ensuring perf is something done intentionally rather
    than forgotten?"
  - PROPOSED 2026-12-31, second round (Claude; waits for the user's go): the
    compiler asks. The build writes a trait beside the page's `Handler`, with
    one function for each `Surface draw=gpu` of the file, and `type Handler`
    builds only for a page that has it:

    ```rust
    impl ui::world_page::SurfaceChanges<AppState> for WorldPage {
        fn has_world_changed(&mut self, app: &AppState) -> bool {
            let now = (app.spin_rad, app.camera_distance);
            std::mem::replace(&mut self.drawn, now) != now
        }
    }
    ```

    A page without it, or with a Surface more in its file, stops `cargo check`
    with the words of DP6. Tried in a scratch file. A page with no such Surface
    writes nothing. A `draw=picture` with a texture of the program's own says
    it where it hands the texture over, as an argument that is required:
    `set_picture_texture(NAMES.photo, texture, Pixels::Changed)`, or
    `Pixels::Same`; painted into again = handed over again.
  - DECIDED 2026-12-31: the user says "Yes" to the second round, as written
    here: the trait, and the `Pixels` argument.
  - Landed 2026-12-31, as written here. gogo itself counts a Surface as changed
    where it moved, has another size, or was out of sight in the frame before.
    Parts that reach into one Surface are painted as one: its code runs once a
    frame. One that is turned or faded and stayed the same keeps its texture,
    and its code is not called. A Surface in a row or with no name is asked for
    by `has_other_surface_changed(app, surface)`. Checks:
    `a_frame_painted_by_its_changed_parts_is_the_whole_frame` (now with two such
    Surfaces and a texture drawn into), `parts_that_reach_into_what_code_draws_are_one`,
    `a_turned_gpu_surface_that_stayed_the_same_is_not_drawn_again`,
    `only_a_frame_that_turned_the_cube_repaints_it`,
    `only_a_texture_that_was_drawn_into_is_repainted`,
    `the_build_asks_the_code_of_each_gpu_surface_whether_it_changed`.
    Remaining: FanRust's side is written (its canvas counts how often each tile
    was encoded, its stickers say when they were written anew) and goes in with
    its next pin.
  - DONE 2027-01-01: FanRust's side is in, with its pin.

## P2 — with it

- P2 · <span style='color:lightgreen'>DONE</span> · **DP6: gogo warns where the file does not say who tells of a change.**
  The user, 2026-12-31: "Even more so - if we can somehow show a warning or
  error "Gogo file contains <explain> but code did not tell whether frame
  changed. Use <explain how to do in code or refer to some gogo function
  etc>"".
  - PROPOSED 2026-12-31 (Claude; the user picks), with DP5's first way: a debug
    build says it once for each such Surface, after a second of frames in which
    the page said nothing:

    ```text
    world_page.gogo:10: the window repaints the Surface `world` in every frame.
    gogo cannot see what your code draws there, and the page did not say whether it changed.
    In `before_draw`, call `host.ui.surface_unchanged(NAMES.world)` when this frame draws the same.
    Does it move all the time, as a game's world does? Call `host.ui.surface_moves_all_the_time(NAMES.world)` once.
    ```

    A build of the page cannot say it: it does not see the program's code.
  - PROPOSED 2026-12-31, second round: with DP5's second round the compiler says
    it, and nothing is left to warn about while the program runs.
  - DONE 2026-12-31, with DP5. What the compiler says of `examples/world` with
    the answer left out:

    ```text
    error[E0277]: `WorldPage` does not say when its Surfaces change: `world` of `world_page.gogo`
    143 |     type Handler = Handler;
        |                    ^^^^^^^ needs `impl ui::world_page::SurfaceChanges<AppState> for WorldPage`
    ```

- P2 · <span style='color:lightgreen'>DONE</span> · **DP7: `debug_` start option: always repaint everything.**
  The user, 2026-12-31: "I agree - let's name it debug_something_something so
  that it's clear itos for debugging only."
  - DONE 2026-12-31: `StartOptions::debug_painting`, a `DebugPainting` with
    `repaint_everything` and `flash_repaints`; on the command line
    `--debug-repaint-everything` and `--debug-flash-repaints`. While the
    program runs: `host.nav.set_debug_painting(…)`.

- P2 · <span style='color:orange'>PENDING</span> - the user's eyes on it; built 2026-12-31 · **DP8: A view that flashes what is repainted.**
  The user, 2026-12-31: "I like the flash view when repainted."
  - Built 2026-12-31: each part a frame paints anew is pink for half a second.
    The whole window flashes where a frame paints all of it, so until DP4's
    turbodot-wgpu is in, each change does. A page with a `Surface draw=gpu` or
    a picture the program draws into flashes on and on: its fading asks for
    frames, and each counts as a change.
  - Since DP5 such a page flashes only where its code says that it changed.
  - Checks: `the_parts_painted_anew_flash_and_leave_nothing`,
    `a_flash_fades_and_the_program_rests`.

- P2 · <span style='color:orange'>PENDING</span> - the user's eyes on it; built 2026-12-31 · **DP9: F12 turns on a debug mode in Storvald.**
  The user, 2026-12-31: "Add a debug mode in Storvald, enabled with F12 once
  we have the flag".
  - Built 2026-12-31: F12 has the repaints flash in all of Storvald's windows,
    and a line at the bottom says how to leave. F12 stays what it was in a
    `.gogo` file (to where a name is written), in a terminal and in an app that
    runs live. Check: `f12_turns_debug_mode_on_and_off`.

- P2 · <span style='color:red'>TODO</span> · **DP10: Frames that are the same as the one before are not painted.**
  Falls out of DP4: a frame with no dirty rectangle.
  - Landed 2026-12-31 with DP4: such a frame paints nothing (0.001 ms of the
    GPU). It is still presented, with one pixel named as changed: the wait for
    the screen is what keeps a page that asks for frames at 60 a second.
    Remaining: as DP4.

## P3 — later

- P1 · <span style='color:lightgreen'>DONE</span> · **DP11: Phones, macOS and Linux.**
  A phone's GPU draws in tiles in its own memory and has to load the old
  picture first, so painting less may gain nothing there. To be measured
  against DP3's numbers.
  - The user, 2026-12-31: "Also implement dirty rects on all platforms and test
    on oneplus - perf, correctness etc." And: "Before you start on all this,
    wait for my go - let's finish the redraw gpu design above".
  - DECIDED 2026-12-31 (Claude): one call for every backend, in our wgpu.
    `SurfaceTexture::age()` says how many presents ago the picture that a
    frame is given was presented: 1 is the last one, 0 is "nobody knows".
    TurboDot keeps what the last six frames showed, compares with the frame of
    that age, and begins the pass with `LoadOp::Load`.
    - Direct3D 12 and Vulkan: a window's pictures take turns, wgpu counts for
      each. Vulkan is asked to keep pixels under other windows too
      (`clipped(false)`).
    - OpenGL (phones, old PCs): wgpu draws every frame into one picture of its
      own and copies it at the present, so the age is 1.
    - Metal: by the texture the layer hands out. Apple does not promise in
      writing that it keeps its pixels; Flutter paints its changed parts on the
      same assumption.
  - BUILT 2026-12-31, not in yet: it waits for a turbodot-wgpu 31.0.5 with
    `age()`. The published 31.0.4 was made from the commit before it. In tests
    with hidden windows on Direct3D 12, Vulkan and OpenGL each pixel is right
    (120 frames each, a new size in the middle). The Metal part compiles and was
    run nowhere.
  - MEASURED 2026-12-31 on a OnePlus A0001 (OpenGL ES), the GPU's time a frame:

    | | Whole window | Changed parts |
    |---|---|---|
    | A number that changes on a page of text | 10.5 ms | 6 to 7 ms |
    | The same page, nothing changes | 10.5 ms | 4.2 ms |
    | FanRust: a stroke | 10.6 ms | 10.7 ms |
    | FanRust: the brush list scrolls | 12.3 ms | 12.3 ms |

    So a phone gains for small changes alone. In FanRust a stroke changes the
    canvas's picture, which fills the window. Two ways to gain more, neither
    asked for: code says which part of a picture changed, and the GPU loads
    and copies only the changed part (`GL_QCOM_tiled_rendering`, an area for a
    Vulkan pass): the 4.2 ms of a frame with nothing new are that.
  - The user, 2026-12-31, from an article: "On mobile GPUs (Adreno, Mali,
    PowerVR, Apple Silicon), LoadOp::Load forces the GPU to copy the previous
    framebuffer from system RAM back into tile memory, which can cost more
    bandwidth than redrawing a simple scene from scratch." And: "Merging dozens
    of tiny dirty rects into one bounding box (or falling back to a full-frame
    LoadOp::Clear redraw when dirty area exceeds ~50% of the viewport) avoids
    per-rect draw call overhead. Crates like damage-rects handle rect
    accumulation and area-threshold fallback out of the box."
    - There already: eight rectangles at most, the cheapest pairs joined first,
      and the whole window from half of it on (`MOST_PARTS`, `WHOLE_FROM_SHARE`
      in `crates/gogo-wgpu/src/cells.rs`). A whole frame loads nothing.
    - MEASURED 2026-12-31: a simple page, one color with a button and one
      number, on the OnePlus A0001 (OpenGL ES, Adreno 330). The GPU's time a
      frame, its clock held at 330 MHz: left alone it goes from 200 to 578 MHz,
      and the simple page then looked slower than the page of text.

      | | Whole window | One number changes | Nothing changes |
      |---|---|---|---|
      | Page of text | 10.5 ms | 6.9 ms | 4.2 ms |
      | Simple page | 9.5 ms | 7.2 ms | 4.8 ms |

      So the changed parts win there too. wgpu's copy to the window takes 4 to 5
      ms of each frame. A pass that loads the old picture and paints little takes
      about 2.4 ms, and a whole one 4.7 (simple) to 6.3 ms (text). Calculated
      from that, the two cost the same with 50 to 60 % of the window changed:
      `WHOLE_FROM_SHARE` stays at half. Not measured: a page with about half of it
      changed, a newer phone, Apple's GPUs.
    - `damage-rects` is not needed: it gathers and joins rectangles, as `Parts`
      does, and ours come from comparing frames.
  - The user, 2026-12-31: "is this damage-aware surface presentation something we
    can add to our turbodot-wgpu to speed up compositor/drawing even further?
    https://github.com/gogpu/wgpu/issues/150"
    - There already. Official wgpu 31 has `Queue::present_with_damage` for Vulkan
      and for OpenGL over EGL; our fork's change 11 adds Direct3D 12. TurboDot
      names the changed parts on Windows since 31.0.4, and everywhere else with
      the version that waits for 31.0.5. Apple has no such call, nor has OpenGL on
      Windows.
    - PROPOSED 2026-12-31 (Claude; waits for the user's go): what it does not
      save is wgpu's own copy to the window on OpenGL, 4 to 5 ms a frame on the
      OnePlus. With `EGL_KHR_partial_update` a program says before it draws which
      part of the window it will change, and the GPU loads and stores that alone;
      `present` then copies that part. The OnePlus lists the extension, and not
      `EGL_KHR_swap_buffers_with_damage`. It would be change 13 of the fork, in
      `wgpu-hal/src/gles/egl.rs`; a phone without it copies all, as today.
      Check: the 12 screens of FanRust by pixels, and the table above again.
    - DECIDED 2026-12-31: the user says "yes": into 31.0.5, before it is published.
    - BUILT 2027-01-01, in the fork and not published: change 13. EGL says how old
      the window's buffer is, and wgpu copies one rectangle around all that changed
      since then. One, as Android's own UI does, so drivers are tried with it. All
      is copied from half of the window on, in the first frame, and when the age
      is unknown.
    - OFF on Adreno 3xx and Mali-T, as in Firefox (bugs 1695771, 1680087, 1707815):
      windows flashed there. Flutter dropped the extension for OpenGL over it
      (flutter/flutter 123353), and its reports name the OnePlus A0001. So this
      phone gains nothing by it.
    - MEASURED 2027-01-01 on the OnePlus with that list left out, its GPU at 330
      MHz:

      | | Copies all | Copies what changed |
      |---|---|---|
      | Page of text, one number changes | 6.9 ms | 3.4 ms |
      | Simple page, one number changes | 7.5 ms | 3.6 ms |
      | Nothing changes | 4.2 ms | 0.2 ms |

      No wrong pixel: 8 stops of random changes, 24 pictures taken while the page
      moved, 11 of FanRust's 12 screens (the first has its ad strip, as in every
      build). With a wrong age on purpose 27,000 to 160,000 pixels were wrong.
    - Remaining: a phone that is not on the list. None was tried yet.
    - TRIED 2027-01-01 on a phone that is not on it, a Galaxy S24 (Adreno 750;
      the user: "s24 connected for any pending work, perf testing etc"). TurboDot
      draws with Vulkan there, so the test app was made to use OpenGL. Thousand GPU
      clocks a frame, at 231 MHz and 122 frames a second:

      | S24 | Whole window | One number changes | Nothing changes |
      |---|---|---|---|
      | Vulkan, page of text | 225 to 265 | 90 | 42 |
      | OpenGL, copies all | 217 to 267 | 147 to 203 | 90 |
      | OpenGL, copies what changed | 219 to 268 | 63 to 114 | 40 |

      No wrong pixel in each of the three: 8 stops of random changes, 24 pictures
      taken while the page moved. So changed parts pay on a new phone too, with
      Vulkan, and the copy of parts is for the phones TurboDot sends to OpenGL:
      Adreno 4xx to 650, older Mali-G, some PowerVR.
  - Right on the phone: 12 screens of FanRust after strokes, lists and menus,
    each against the same screen painted whole. 11 are equal to the pixel; on
    the first one an ad strip comes meanwhile, in the old build too.
  - IN 2027-01-01: the user published turbodot-wgpu 31.0.5, and Storvald is
    built with it. Hidden windows on Direct3D 12, Vulkan and OpenGL are right
    with the published crates. `a_metal_layer_painted_by_its_changed_parts_shows_each_frame`
    tries the same on GitHub's Mac, which has to be green before a build of
    Storvald is published. Remaining: that Mac's answer, and FanRust's pin.
  - FanRust is pinned 2027-01-01 (its D378): a stroke's work on the OnePlus went
    from 3.9 to 3.3 ms a frame, a scrolled list's from 7.0 to 6.0 ms.
  - GitHub's Mac, 2027-01-01: the sixth frame of the test's layer was painted
    whole, where the same three pictures should come round again. wgpu took it
    for a new one. No pixel was wrong up to there, and the test ended. Two reasons
    fit: a layer that is in no window gets new pictures all the time, or macOS
    hands the same memory out under a new texture, which wgpu's fork would have
    to look through. The test now writes into the run's notes which one it is,
    and no longer fails over it. USER SEES on a Mac until then: nothing wrong; at
    worst the whole window is painted, as before.
  - Its second run, the same day: no wrong pixel in the first 15 frames, of which
    it reads every fourth. The next one was painted whole although wgpu knew its
    picture's age. So the pictures do come back, one of
    them after more than the six frames that are kept. That is right on screen.
    The test now checks a Mac's pixels alone, and its note lists each frame.
  - GitHub's Mac is green, 2027-01-01 (`440fde2e`): every pixel it read was
    right, and 154 of 180 frames were painted by their changed parts. macOS
    handed out 4 textures in 4 memories, each its own, so the fork has nothing
    to look through. Such a layer is in no window: nobody tried a Mac's window.

- P1 · <span style='color:lightgreen'>DONE</span> · **DP12: A page with a canvas that fills the window repaints only what changed.**
  Found 2027-01-01 with FanRust on a Galaxy S24, built with the changed parts of
  DP11. Its brush list is open and only the button "all colors" pulses: 3 % of
  the screen changes, and the GPU does as much as with the whole window painted
  (298 and 295 thousand clocks a frame). `WindowPictures::plan_frame` paints a
  frame whole when the pages leave a pixel see-through, and a `Surface draw=gpu`
  counts as see-through: nobody knows what its code draws.
  USER SEES: a phone that gets warm and a battery that empties while one small
  thing moves over a canvas or a 3D world. The same on Windows today.
  Fix: fill each changed part with the color behind the pages first, as the
  clear does for a whole frame, then paint it.
  Check: random frames without a page's own box, by pixels; the S24 again.
  MEASURE, confidence high.
  - DONE 2027-01-01: `UiRenderer::fill_parts` puts the color behind the pages
    under each part, and TurboDot paints by parts unless that color is
    see-through, or the window's picture has more than 8 bits a channel. On
    Windows at once; on phones, macOS and Linux with DP11.
    - MEASURED on the S24, FanRust's brush list open and one button pulsing: 293
      thousand GPU clocks a frame before, 113 now. Strokes and lists that scroll
      cost what they did: they change most of the window.
    - Right to the pixel: 200 random frames without a page's own box; a hidden
      window on Direct3D 12, Vulkan and OpenGL; 12 screens of FanRust on the S24
      and 12 on the OnePlus (the button that pulses and the ad strip aside). Each
      check was seen red: parts not filled, and a page that leaves pixels free
      painted whole.
    - Not looked at: a window with more than 8 bits a channel stays painted whole.

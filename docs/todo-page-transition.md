# Page transitions — a page turns in and out, item by item, as on Windows Phone (2026-12-24)

This file exists because the user asked for turnstile page transitions in
gogo on 2026-12-24 (their words are below). It needs new words in gogo and
retires old ones, and the user agrees to a design before it is built. It
serves the rule that a design point goes into a tracker the turn it is said.

How it was produced: from a talk on 2026-12-24 and a read of the code (the
anim grammar, the `swing` channel, the renderer's quad shader, TurboDot's
page stack) and of a demo page the user gave, `turnstile-demo.html`, which
is not in this repository. NOT done: nothing is built, nothing was run and
nothing was measured. A row marked PROPOSED is Claude's: the user saw it and
did not rule on it.

Sources of truth it sums up: [gogo-spec.md](gogo-spec.md) (Animations),
[COOKBOOK.md](COOKBOOK.md) ("How do I slide a page in and out?"),
[program.rs](../crates/turbodot/src/program.rs) (`Way`, `start_leave`,
`leave`), [pages.rs](../crates/turbodot/src/pages.rs) (`PagePose`,
`drawn_pose`), [anim.rs](../crates/gogo-ui/src/anim.rs) (`Channel`,
`Motion`), [draw.rs](../crates/gogo-ui/src/draw.rs) (`Draw::SwingPush`,
`swing_focal`), [ui.wgsl](../crates/gogo-wgpu/src/ui.wgsl) (`vs_main`),
[ui.rs](../crates/gogo-wgpu/src/ui.rs) (`Draw::GpuSurface`).

Statuses: <span style='color:red'>TODO</span> /
<span style='color:lightgreen'>DONE</span> /
<span style='color:deepskyblue'>DECIDED</span> /
<span style='color:orange'>LATER</span> (deliberate future work) /
<span style='color:gray'>CUT</span> (decided against).
Flip TODO→DONE keeping the original text; the resolution goes in an indented
sub-line.

## The user's words (2026-12-24)

> goal is to support turnstile cool transitions in gogo. [...] Let's design
> it and discuss options. goals: easy to use/read/write/maintain, rust-y
> ergonomics, high performance

> if anything goes, with design goals of easy to
> use/read/write/understand/maintain/perfromant and rust-y ergonomics.
> breaking changes even large ones OK.

## Overview

| id | What it is | Status |
|---|---|---|
| PT1 | A `page_transition <name> { }` block, picked by `page_transition=<name>` on a page's root | <span style='color:deepskyblue'>DECIDED</span> 2026-12-24 |
| PT2 | Four slots: `forward_enter`, `forward_exit`, `back_enter`, `back_exit`; all four are written | <span style='color:deepskyblue'>DECIDED</span> 2026-12-24, all four required 2026-12-25 |
| PT3 | `wait_for_completion=true` on an `exit` slot: the other page's `enter` starts when this exit ends | <span style='color:deepskyblue'>DECIDED</span> 2026-12-24 |
| PT4 | What moves: a bare step moves the whole page, `each page_item { }` the marked items | <span style='color:deepskyblue'>DECIDED</span> 2026-12-24 |
| PT5 | The build refuses a `page_item` inside another | <span style='color:deepskyblue'>DECIDED</span> 2026-12-24 |
| PT6 | `on:uncover` is retired; a root's `on:show` and `on:hide` no longer play when a page opens or closes | <span style='color:deepskyblue'>DECIDED</span> 2026-12-24 |
| PT7 | The effects are a `.gogo` file that ships with gogo, not code in the engine | <span style='color:deepskyblue'>DECIDED</span> 2026-12-24; seven effects built 2026-12-26 (`examples/tour/ui/turnstile.gogo`) |
| PT8 | Motion words: `rotate.x`, `rotate.y`, `pivot_in=page`, `order=`, `stagger_max=`; `swing` becomes `rotate.y` | <span style='color:lightgreen'>DONE</span> 2026-12-26; agreed 2026-12-24; `pivot_in=page` is now `pivot_page=` and `stagger_max=` is now `stagger_max_total=` (2026-12-25) |
| PT9 | Code names a transition for one open: a generated `enum PageTransition` | <span style='color:deepskyblue'>DECIDED</span> 2026-12-24 |
| PT10 | Less motion: a setting per kind of motion, `On`, `Off` or `OsPreferred`; a page transition that is off plays a crossfade | <span style='color:lightgreen'>DONE</span> 2026-12-26; decided 2026-12-24 |
| PT11 | A `draw=gpu` Surface or a child page inside an item that turns | <span style='color:lightgreen'>DONE</span> 2026-12-27: the Surface is drawn into a texture each frame it is turned, faded or darkened; a child page takes its box's turn; both are in a page's strips |
| PT12 | Strips (`blinds`, `louvers`): each page drawn once into a texture | <span style='color:lightgreen'>DONE</span> 2026-12-27: built as PT46, `each page_strip` |
| PT13 | A hero item that flies from one page to the next (`continuum`) | <span style='color:lightgreen'>DONE</span> 2026-12-27: the flight (2026-12-26), the animation box, the build check (PT36), and it reaches the screen (PT33) |
| PT14 | The editor colors the new keywords | <span style='color:deepskyblue'>DECIDED</span> 2026-12-24 |
| PT15 | Points nobody checked yet | <span style='color:red'>TODO</span> |
| PT16 | The order the work goes in | <span style='color:red'>TODO</span> PROPOSED |
| PT17 | A page that takes another's place stays under the new page until that one is in place | <span style='color:lightgreen'>DONE</span> 2026-12-26; the user agreed 2026-12-27 |
| PT18 | The page under plays its `forward_exit` and `back_enter` when the page over it names a `page_transition`; under a page with none it does not move | <span style='color:lightgreen'>DONE</span> 2026-12-26; the user agreed 2026-12-27 |
| PT19 | A page in a box: `forward_enter` at its first show; no `forward_exit` of the page under it, no waiting | <span style='color:lightgreen'>DONE</span> 2026-12-26, Claude's call |
| PT20 | `Runtime::set_page_transition` picks the page's block from then on, not for one open | <span style='color:lightgreen'>DONE</span> 2026-12-26, differs from PT9's "for one open" |
| PT21 | `order=from_tap` starts from the last press; a key or Back forgets the press | <span style='color:lightgreen'>DONE</span> 2026-12-26 |
| PT22 | `Hook`, `Runtime::play_hook` and `is_hook_playing` stay in gogo though TurboDot no longer calls them | <span style='color:lightgreen'>DONE</span> 2026-12-27: `play_hook` and `Hook` removed, `is_on_show_playing` and `is_on_hide_playing` in their place |
| PT23 | The card `docs/cards/event/uncover.md` is one line that points to `back_enter`: Claude may not run `git rm` | <span style='color:lightgreen'>DONE</span> 2026-12-27: the user deleted the file |
| PT24 | Storvald's editor: go to a `page_transition` block from its name, rename it | <span style='color:lightgreen'>DONE</span> 2026-12-27: go to the block, and its names offered; the editor renames no name of any kind |
| PT25 | A cached page opened again while it slides out is taken back as it is: no `left`, no new page | <span style='color:lightgreen'>DONE</span> 2026-12-26 |
| PT26 | GitHub's speed job is red at `525c69a`: four counts rose by 0.2 to 1 %, five fell by 0.6 to 24 % | <span style='color:orange'>LATER</span> one perf pass at the end; `still_frame` fixed, then up 1.2 % at `ab2d133`; +22 instructions more at `bbf6317` |
| PT27 | `zipper` and `domino` need two words the design does not have | <span style='color:lightgreen'>DONE</span> 2026-12-27: `pivot_item=`, `every_other_item=mirrored` |
| PT28 | `rotate.x` and `rotate.y` are words of an anim only: no box stands turned at rest | <span style='color:orange'>LATER</span> |
| PT29 | Speed of a turn: a shader is compiled at the first cut that turns; a whole page that turns is drawn again each frame | <span style='color:orange'>LATER</span> measure on a phone first |
| PT30 | With page transitions off a page fades in 0.15 s, whatever its block says: the block's own `opacity` lines are not played | <span style='color:lightgreen'>DONE</span> 2026-12-27: a slot plays its `opacity` lines alone |
| PT31 | The OS's "less motion" switch is read on Windows and Android only | <span style='color:red'>TODO</span> macOS, Linux, iOS |
| PT32 | Bug: with pages 1, 2, 3 open, the turn from 2 to 3 (and back) shows page 1 under them | <span style='color:lightgreen'>DONE</span> 2026-12-27 |
| PT33 | Bug: `continuum` in the tour: the pressed button and the next page's title do not meet | <span style='color:lightgreen'>DONE</span> 2026-12-27: three causes, the worst that the flying item never reached the screen |
| PT34 | A page opened in a box plays the whole transition: the page under it exits, the new one waits, a shared item flies | <span style='color:lightgreen'>DONE</span> 2026-12-27 |
| PT35 | The tour's "Transitions" page becomes a lab like `turnstile-demo.html`: a side bar, a stage, real pages | <span style='color:lightgreen'>DONE</span> 2026-12-27; the sliders and replay came with PT41 |
| PT36 | PT13's build check: a `page_shared_as=` label on one page of a program only does not build | <span style='color:lightgreen'>DONE</span> 2026-12-27 |
| PT37 | One effect picked for many pages needs a list of nine lines a page: each page's module has its own `PageTransition` enum | <span style='color:lightgreen'>DONE</span> 2026-12-27: one enum for a file of blocks (`ui::turnstile::PageTransition`) |
| PT38 | A box of pages does not cut what its turning pages draw past its sides | <span style='color:lightgreen'>DONE</span> 2026-12-27: `clip_contents=true` on the `ChildPage` line |
| PT39 | A page that opens another copy of itself cannot carry a shared label: PT36's check refuses it | <span style='color:deepskyblue'>DECIDED</span> 2026-12-27 (the user): left until a program needs it |
| PT40 | The item that flies is a little darker halfway: one box fades in as the other fades out | <span style='color:orange'>LATER</span> |
| PT41 | The lab has no sliders for speed, stagger and depth, and no replay | <span style='color:lightgreen'>DONE</span> 2026-12-27: sliders for speed, stagger and field of view, and "Replay" |
| PT42 | Four effects of the demo are not in `turnstile.gogo`: `burst`, `revolve`, `blinds`, `louvers` | <span style='color:lightgreen'>DONE</span> 2026-12-27: all four are in `turnstile.gogo` and the lab |
| PT43 | A step's number cannot depend on the item it moves (its place in the order, where the person pressed) | <span style='color:lightgreen'>DONE</span> 2026-12-27: calculations in a step, `each … as $item`, `alpha()` |
| PT44 | A box cannot move toward the person, and its hinge cannot be behind it; boxes share a camera only in a page transition | <span style='color:lightgreen'>DONE</span> 2026-12-27: `translate.z`, `pivot_depth=`; the shared camera for other boxes is LATER |
| PT45 | A box cannot be darkened without changing its colors | <span style='color:lightgreen'>DONE</span> 2026-12-27: `brightness=` |
| PT47 | The demo plays `blinds`, `louvers` and `tiles` in the other order on Back; a block has one `order=` | <span style='color:lightgreen'>DONE</span> 2026-12-27: `order=` on a slot's `each` line, `order=reversed(<order>)`, `right_left` |
| PT48 | A pressed tile does not lean under the finger | <span style='color:lightgreen'>DONE</span> 2026-12-27: `press_tilt=true` |
| PT49 | gogo has no word for the room between letters | <span style='color:lightgreen'>DONE</span> 2026-12-27: `letter_spacing=` on a Label |
| PT50 | `expo_out` is gentler than `cubic_out`: gogo's `expo` is WPF's, with exponent 2; the demo's, CSS's and Godot's is about exponent 7 | <span style='color:lightgreen'>DONE</span> 2026-12-27: 7 when `exponent=` is not written |
| PT51 | A page names one font file for each weight; there is no family with weights and no `font_weight=` | <span style='color:red'>PENDING - a weight other than bold on one variable file; a text theme's part or a style lighter than bold; a family from code; the editor's words for the block</span> 2026-12-27: `$name = font_family { … }`, `font_weight=`, italic rows and `bold=` gone are built |
| PT52 | A `draw=gpu` Surface that fades gets a texture, a pass and a picture each frame also when its code draws nothing | <span style='color:lightgreen'>DONE</span> 2026-12-27: the code asks for the pass (`SurfaceTarget::pass`) |
| PT53 | A held tile stands flat on a page that came in by a `page_transition` | <span style='color:lightgreen'>DONE</span> 2026-12-27: a lane a slot holds at rest no longer takes the lean |
| PT54 | The lab: an effect click plays nothing, "replay" is off on the start page and shows the page under, no slow motion with Shift, a second replay button | <span style='color:lightgreen'>DONE</span> 2026-12-27: `Nav::replay_page_transition`, the lab's bar |
| PT55 | With `continuum` the people, messages and photos tiles fly nowhere: the page that opens has several boxes of the label | <span style='color:lightgreen'>DONE</span> 2026-12-27: of several, the first on screen flies; six more tiles carry a label |
| PT56 | What else the demo does that the lab does not (2026-12-27 comparison) | <span style='color:lightgreen'>DONE</span> 2026-12-27: built as PT57 to PT64; PT56.4 is LATER, the others are CUT |
| PT57 | An item's calculated `offset=` counts from 0, so a wave by place starts late | <span style='color:lightgreen'>DONE</span> 2026-12-27: each start counts from the earliest item's |
| PT58 | On Back, `ripple` and `burst` start from the Back button | <span style='color:lightgreen'>DONE</span> 2026-12-27: on Back the press is the one that opened the page that leaves |
| PT59 | On Back no item leaves last: nothing on the page was pressed | <span style='color:lightgreen'>DONE</span> 2026-12-27: the item that holds the box about to fly counts as the pressed one |
| PT60 | No spring: `swivel` and `domino` land with one overshoot | <span style='color:lightgreen'>DONE</span> 2026-12-27: `easing=spring, bounce=` |
| PT61 | A ring under the mouse would move a tile's picture: a border takes room | <span style='color:lightgreen'>DONE</span> 2026-12-27: `outline_color=`, `outline_thickness=`, a line that takes no room |
| PT62 | The photo page's previous and next swap at once; a replay has no direction and no moment to change the page | <span style='color:lightgreen'>DONE</span> 2026-12-27: `replay_page_transition(direction)`, `Page::out_for_replay` |
| PT63 | A flying item is see-through the whole way (PT40, PT56.2) | <span style='color:lightgreen'>DONE</span> 2026-12-27: the demo's early swap, no new word |
| PT64 | A flying box keeps one scale and lands in another shape (PT56.3) | <span style='color:lightgreen'>DONE</span> 2026-12-27: each side by itself for boxes and pictures of close shapes; text keeps one scale |
| PT65 | A new app must copy the tour's `turnstile.gogo` to have an effect | <span style='color:lightgreen'>DONE</span> 2026-12-27: `page_transition=feather` with no block and no `uses`; PT65.1: code gives any page any of gogo's own, with no line in a file |
| PT66 | A new app that names no effect has none | <span style='color:red'>PENDING - the templates build with crates.io's TurboDot at each push, so the line goes in once 0.7.4 is published</span> DECIDED 2026-12-27 "Ok, for now" |
| PT67 | A person cannot find the block of one of gogo's own page transitions to read or change it | <span style='color:lightgreen'>DONE</span> 2026-12-28: Ctrl+click or F12 shows it in Storvald's docs, "Copy into my project" makes it theirs; a table of the thirteen in the cookbook |
| PT46 | A box cannot be drawn once into a picture and shown in pieces (strips; PT11, PT12) | <span style='color:lightgreen'>DONE</span> 2026-12-27: `each page_strip`; PT46.1 (any other box) is LATER, PT11 its own item |

## Built so far (2026-12-27)

Checked by `python scripts/test-all.py` on a PC. FanRust pins all of it
(`796a048`, FanRust D369) and writes none of the new words but
`alpha()`: on a phone a start and a slide cost what they did. One of
its pages has a `Surface draw=gpu` as large as the window: that
Surface now goes through a texture while the page fades (PT11), also
while its code draws nothing there. No turn, no flight and no strip
was seen on a phone. On a PC the tour's
lab was looked at as pictures (`target/pictures/lab_*.png`), not in a
window: the other checks read numbers and draw lists, and a few read
pixels.

| id | Built | The check that goes red without it |
|---|---|---|
| PT1, PT2 | the block, its four slots, `page_transition=` on the root or in a style | `page_transition::` in `crates/gogo-ui/tests/page_transition.rs` |
| PT3 | `wait_for_completion=true`, in gogo and in TurboDot's page stack | `a_page_waits_for_the_exit_of_the_other` (`examples/notes`) |
| PT4, PT5 | bare steps move the page, `each page_item` the marked boxes on screen; a mark inside a mark does not build | `each_page_item_moves_the_marked_boxes_in_view`, `the_rows_of_a_repeat_are_items` |
| PT6 | `on:uncover=` is refused with a line that names `back_enter`; TurboDot plays the slots | `on_uncover_names_the_slot_that_took_its_place`, `a_page_comes_and_goes_as_its_file_says` |
| PT8 | `rotate.x`, `rotate.y`, `pivot_page=`, one camera for a page's items, a cut that turns with its item, `order=`, `stagger_max_total=`; `swing` in an anim is refused with a line that names `rotate.y` | `items_turn_about_the_pages_point_under_the_pages_camera`, `what_cuts_a_pages_item_turns_with_it` (GPU), `a_box_turned_about_the_horizontal_line_shrinks_at_its_far_side` (GPU), `swing_names_rotate_y_as_what_to_write` |
| PT9, PT37 | `enum PageTransition` once for a file of blocks, in a module named as the file (`ui::turnstile`); a page's own blocks in the page's module; `Runtime::set_page_transition(&page, variant)` | `a_file_of_blocks_gets_one_enum_for_the_pages_that_use_it`, `code_picks_the_block_a_page_plays`, `a_block_the_page_does_not_see_stops_a_debug_build` |
| PT41 | `MotionSetting::AtSpeed`, `field_of_view=` on a block's line, `PageTransitionTuning` (`host.nav.set_page_transition_tuning`), and the lab's three sliders and "Replay" | `at_speed_plays_the_slots_slower_and_other_anims_as_written`, `field_of_view_sets_the_camera_of_a_blocks_turns`, `a_tools_tuning_goes_on_top_of_the_blocks_numbers`; in the tour `the_speed_slider_plays_every_effect_slower`, `the_stagger_slider_starts_every_item_at_once`, `the_field_of_view_slider_moves_the_camera`, `replay_opens_the_page_on_top_again` |
| PT13 | the flight: `page_shared_as=`, `each page_shared_item { fly }`, which box (code-named, pressed, flown last, the only one), the held item drawn above both pages, Back; the animation box (a Label's text, an Image's picture); `continuum` in the tour. PENDING - a label on one page of a program only still builds | `page_shared_item::` in `crates/gogo-ui/tests/page_shared_item.rs` (`the_animation_box_is_determined_by_what_the_node_draws`), `the_pressed_item_flies_to_the_next_pages_title` (`examples/tour`) |
| PT14 | the VS Code grammar and Storvald's editor color the words | `a_page_transitions_words_are_keywords_and_a_nodes_are_properties` |
| PT7 | nine effects in `examples/tour/ui/turnstile.gogo` (`turnstile`, `feather`, `continuum`, `ripple`, `swivel`, `tiles`, `zipper`, `domino`, `flap`), and the tour's "Transitions" page that shows them | `a_picked_transition_turns_both_pages` (`examples/tour`) |
| PT27 | `pivot_item=` (each item about a point of its own box), `every_other_item=mirrored` (every second item plays the mirror image) | `each_item_turns_about_the_blocks_point_of_its_own_box`, `every_other_item_plays_the_mirror_image`, `the_words_for_an_items_point_and_its_mirror_image` |
| PT24 | Storvald's editor: Ctrl+click on a block's name goes to the block, in the file or in one it uses; the names are offered after `page_transition=` | `each_kind_of_name_leads_to_its_line`, `the_page_transitions_a_file_can_name` |
| PT22 | `Runtime::is_on_show_playing`, `is_on_hide_playing`; `play_hook` and `Hook` are gone | `code_asks_whether_a_nodes_on_show_or_on_hide_plays` |
| PT10, PT30 | `MotionSetting`, `MotionSettings`, `OsMotion`; `host.nav.set_motion_settings`, `Program::set_motion_settings`; with page transitions off a slot plays its `opacity` lines alone; an anim at its end at once; `DeviceFacts::os_motion` on Windows and Android. PENDING - the OS on macOS, Linux and iOS (PT31) | `less_motion::` in `crates/gogo-ui/tests/less_motion.rs`, `a_page_plays_its_opacity_lines_alone_while_page_transitions_are_off` (`examples/notes`) |
| PT11 | a `Surface draw=gpu` drawn into a texture of its own in a frame where it is turned, cut by a wedge, faded or darkened (`UiRenderer::render_surface_pictures`), and in a page's strips; `SurfacePlace::opacity` is gone and G7017 is retired; a child page turns with its box (`PagePose::turn`, `gogo_ui::drawn_turn`) and is in its parent page's strips; a tile is shown as multiplied by alpha (`set_external_tile`) | `a_turned_gpu_surface_shows_its_drawing_turned`, `a_faded_or_darkened_gpu_surface_shows_its_drawing_so`, `a_tile_shows_its_gpu_surface_and_is_shown_as_multiplied` (`gogo-wgpu`, GPU); `a_host_reads_the_turn_a_box_is_drawn_under` (`gogo-ui`); `a_gpu_surface_turns_with_its_page_and_is_in_its_strips`, `a_page_in_a_box_is_in_the_strips_of_the_page_around_it` (the tour, GPU), `a_page_in_a_box_that_turns_is_turned_with_it` (the tour) |
| PT42.5 | `pressed_item=last`; a tool's stagger and `stagger_max_total=` hold for a calculated `offset=`; `field_of_view=` on the page's longer side | `the_pressed_item_leaves_after_every_other_one`, `the_pressed_item_leaves_last_in_a_wave_too`, `a_tools_stagger_and_the_blocks_cap_hold_for_a_calculated_offset`, `the_camera_of_a_wide_page_is_as_far_as_that_of_a_high_one` |
| PT48 | `press_tilt=true` | `press_tilt_leans_under_the_finger_and_lies_back` (`gogo-ui`, `input.rs`) |
| PT49 | `letter_spacing=` on a Label, through layout, the text engine and both renderers | `letter_spacing_widens_a_label_and_reaches_the_renderer` (`gogo-ui`), `letter_spacing_moves_each_glyph_and_widens_the_text` (`gogo-text`) |

## What exists today

Line numbers are as read on 2026-12-24.

- **Three hooks, two jobs.** `on:show` and `on:hide` on any node play when
  that node is shown or hidden. On a page's root TurboDot also plays them
  when the page opens (`Way::ComesIn`) or leaves on Back (`Way::Leaves`).
  `on:uncover` is played only by the host, on every drawn node of the page
  that comes back (`Way::ComesBack`, `play_uncovers`). `program.rs:84-118`.
- **No anim for the page under.** When a page opens over another, the page
  under plays nothing.
- **Back plays both at once.** `start_leave` plays the leaving page's
  `on:hide` and, in the same call, `play_uncovers` on the page under
  (`program.rs:5125-5164`, `leave` at `program.rs:5255-5289`).
- **The host moves a finished picture.** A root's `translate.x`,
  `translate.y` and `opacity` are drawn as a `PagePose { offset_x,
  offset_y, alpha }` over the page's kept draw list, so no node is drawn
  again per frame. `PagePose` has no turn (`pages.rs:826-850`,
  `pages.rs:1215-1249`).
- **One 3D turn, `swing`.** Degrees about the node's own left edge, camera
  on the node's own center, 57 degrees field of view (`anim.rs:235-364`,
  `draw.rs:195-254`, `draw.rs:340-360`). `tap_pulse=true` uses it. The
  renderer gives each quad two `vec4` for it and does the projection in
  the vertex shader; of two nested swings only the inner one is kept
  (`ui.wgsl:40-111`, `ui.rs:1880-1920`).
- **A `draw=gpu` Surface cannot turn.** The app's own draw calls run in a
  viewport, which is an upright rectangle; the renderer asserts on it
  (`ui.rs:1737-1765`). A `draw=commands` Surface and a `draw=picture` are
  quads and turn. A child page is drawn with an offset and an alpha only.
- **No less-motion setting** in `turbodot` or `gogo-ui`, and nothing reads
  the OS's own.
- **The pattern in use** (FanRust's `sliding_page.gogo`): a style holds the
  three hooks and three anims `pageIn`, `pageOut`, `pageBack`.

## The design, as it reads

```gogo
page_transition slide {
    forward_enter { translate.x from=60, to=0, duration=0.3, easing=cubic_out
                    and opacity from=0, to=1, duration=0.24 }
    forward_exit  { }
    back_exit     { translate.x to=60, duration=0.2, easing=cubic_in
                    and opacity to=0, duration=0.2 }
    back_enter    { translate.x from=-30, to=0, duration=0.2, easing=cubic_out
                    and opacity from=0, to=1, duration=0.16 }
}

page_transition feather order=top_down, stagger_by=0.042, stagger_max_total=0.48, pivot_page=0x0.5 {
    forward_exit wait_for_completion=true {
        each page_item { rotate.y to=80, duration=0.28, easing=expo_in
                         and opacity to=0, duration=0.11, offset=0.17 }
    }
    forward_enter {
        each page_item { rotate.y from=-48, to=0, duration=0.5, easing=expo_out
                         and opacity from=0, to=1, duration=0.1 }
    }
    back_exit wait_for_completion=true {
        each page_item { rotate.y to=-48, duration=0.28, easing=expo_in
                         and opacity to=0, duration=0.11, offset=0.17 }
    }
    back_enter {
        each page_item { rotate.y from=80, to=0, duration=0.5, easing=expo_out
                         and opacity from=0, to=1, duration=0.1 }
    }
}

page_transition continuum order=top_down, stagger_by=0.036, stagger_max_total=0.48, pivot_page=0x0.5 {
    forward_exit wait_for_completion=true {
        each page_item { rotate.y to=80, duration=0.26, easing=expo_in
                         and opacity to=0, duration=0.1, offset=0.16 }
    }
    forward_enter {
        each page_shared_item { fly duration=0.5, easing=expo_out }
        and each page_item { rotate.y from=-48, to=0, duration=0.5, easing=expo_out
                             and opacity from=0, to=1, duration=0.1 }
    }
    back_exit wait_for_completion=true {
        each page_item { rotate.y to=-48, duration=0.26, easing=expo_in
                         and opacity to=0, duration=0.1, offset=0.16 }
    }
    back_enter {
        each page_shared_item { fly duration=0.5, easing=expo_out }
        and each page_item { rotate.y from=80, to=0, duration=0.5, easing=expo_out
                             and opacity from=0, to=1, duration=0.1 }
    }
}

style Tile page_item=true

View people page_transition=feather { }

Image thumb    page_shared_as=person_photo    // in a row of the people page
Image portrait page_shared_as=person_photo    // on the person page
```

The numbers of `slide` are those of FanRust's `pageIn`, `pageOut` and
`pageBack` today. The numbers of `feather` are the demo's.

## The points

- <span style='color:deepskyblue'>DECIDED</span> **PT1: the
  `page_transition` block.**
  A transition is written once, apart from any page, and one word on a
  page's root picks it. The word is legal on a root only; a style may carry
  it. The header's words are shared by all four slots.
  - Why a block and not hooks: its keyword announces it, the build can
    check its slots, shared numbers are written once, and one word swaps
    the transition of a page.
  - `transition` alone is taken: it is the keyword for state timing
    (`transition base -> expanded`).
  - DECIDED 2026-12-24 (the user): the idea is theirs, "designing the
    animations separately and then having something like Page
    animPropNameHere=turnstile_burst etc? They can be modified from gogo";
    to the block with these slots: "1. yes".
  - <span style='color:gray'>CUT</span>: add `on:cover` to the three hooks
    (the double job stays, four words that do not read as a set); four
    root-only hooks with new names (four words on every root, no home for
    the wait); one anim over both pages.

- <span style='color:deepskyblue'>DECIDED</span> **PT2: the four slots.**
  They are keywords, legal only inside a `page_transition` block, each at
  most once.

  | Slot | This page |
  |---|---|
  | `forward_enter` | comes onto the screen because the person opened it |
  | `forward_exit` | leaves the screen because another page opened over it |
  | `back_exit` | leaves the screen because the person pressed Back on it |
  | `back_enter` | comes back onto the screen because the page over it closed |

  Each page plays slots from its own transition:

  | Navigation | Page A (under) plays | Page B (over) plays |
  |---|---|---|
  | B opens over A | A's `forward_exit` | B's `forward_enter` |
  | Back from B | A's `back_enter` | B's `back_exit` |

  - DECIDED 2026-12-24 (the user): "maybe lets use forward_enter,
    forward_exit etc."
  - PROPOSED (Claude): a slot left out means the page does not move at that
    moment.
  - PROPOSED (Claude), 2026-12-24: a page that enters with no `enter` slot
    is drawn at rest: what its exit turned, moved or faded is set back.
    Without this rule a page whose `forward_exit` turned its items away
    would come back on Back with them still turned away.
  - DECIDED 2026-12-25 (the user): "let's have all four slots required.
    Works with Rust's "no hidden state"". A slot that moves nothing is
    written empty, `forward_exit { }`, and a missing slot does not build.
    This replaces "a slot left out" above. To the rest rule, which now
    reads "a page that enters with an empty `enter` slot is drawn at
    rest": "sounds good".
  - <span style='color:gray'>CUT</span>: `forward_in`, `forward_out`,
    `back_in`, `back_out` (`in` and `out` already mean something else on
    the same lines: `easing=expo_in`); `open`, `close`, `cover`, `uncover`
    (`cover` does not say who covers whom); a `then` between two slots of
    one block (the two are a pair only when both pages wear the same
    transition, so the block does not own that order).

- <span style='color:deepskyblue'>DECIDED</span> **PT3:
  `wait_for_completion=true`.**
  Written on an `exit` slot. The other page is not drawn until this slot's
  last step ends, then its `enter` starts. Without the word both pages
  move at once, as on Back today.
  - Why on the `exit` slot: the exit anim knows which it is. A page that
    slides off uncovers what is under it; items that turn away must finish
    first, or the new page draws over them. Written on the `enter` slot,
    one mixed pair comes out wrong: a `feather` page that leaves over a
    `slide` page.
  - DECIDED 2026-12-24 (the user): "use wait_for_completion".
  - <span style='color:gray'>CUT</span>: `other_page=waits` (the user:
    "sounds like jargon"), `then_enter=true`, `delays_enter=true`,
    `finishes_first=true`, `async=false` (written as a negative to turn
    something on, and it does not say who waits), always exit then enter
    with no word (a slide on Back becomes two steps).

- <span style='color:deepskyblue'>DECIDED</span> **PT4: what moves.**
  - A bare step in a slot moves the whole page, as a bare step inside
    `each .MenuButton { }` moves each button today.
  - `each page_item { }` moves each node marked `page_item=true`. The mark
    is one word for every transition; a style the page already has carries
    it.
  - A page that marks nothing is one item, its root. So every page works
    with every transition. The user: "turn as one piece".
  - One slot can do both, joined by `and` or `then`.
  - The items are marked by hand, not found by the engine. The user:
    "explicit sounds OK in general".
  - <span style='color:gray'>CUT</span>: `page { }` as a second target
    (`page` is already the keyword of a file's `page { backdrop }` block);
    a mark style per effect (`.FeatherItem`); items found by the engine (a
    title and a list's rows sit at different depths, so any rule turns
    either a whole list as one piece or every Label alone).

- <span style='color:deepskyblue'>DECIDED</span> **PT5: no `page_item`
  inside another.**
  The renderer keeps only the inner of two nested turns, so the outer item
  would turn wrong. The build refuses it. The user: "yes, if we take this
  approach".

- <span style='color:deepskyblue'>DECIDED</span> **PT6: the old hooks.**
  `on:uncover` is retired. `on:show` and `on:hide` keep one meaning, a node
  shown or hidden, and TurboDot no longer plays them on a root when a page
  opens or closes. This follows from PT1. FanRust's `sliding_page.gogo` and
  `flip_in_page.gogo` are written anew as `page_transition` blocks.

- <span style='color:deepskyblue'>DECIDED</span> **PT7: effects are a
  `.gogo` file.**
  The language gets the pieces (PT8) and the effects are written with them
  in a file that ships with gogo, so an app can read and change them. The
  user: "for 2: A". File name PROPOSED: `turnstile.gogo`.

  | When | Effects of the demo |
  |---|---|
  | first | `turnstile`, `feather`, `ripple`, `swivel`, `tiles`, `flap`, `domino`, `zipper` |
  | after PT13 | `continuum` |
  | after PT12 | `blinds`, `louvers` |
  | not planned | `burst`, `revolve` |

- <span style='color:lightgreen'>DONE</span> **PT8: the motion words.** PROPOSED
  (Claude); the user saw them in the sketches and did not rule on them.
  - `rotate.x` and `rotate.y`: a turn about a horizontal and a vertical
    line. `swing` becomes `rotate.y` with `pivot=0x0.5`; `tap_pulse=true`
    keeps its look.
  - `pivot=` and `pivot_in=page` on an `each` line or the block's header:
    the hinge is a point of the page, not of the item, and all items share
    one camera at the page's center. It cannot sit on the item's style: a
    tile still scales about its own center on a press.
  - `order=`: `file` (today's), `top_down`, `bottom_up`, `left_right`,
    `diagonal`, `from_tap`, `random`. Under an order by place, an item off
    the screen takes no part.
  - `stagger_max=`: the longest the whole stagger may take. The demo caps
    it at 0.48 s.
  - Renderer: both axes, the hinge and the camera fit the two `vec4` a
    quad has today if sine and cosine move into the vertex shader.
    `PagePose` gains a turn, so a whole page turns as one push and pop
    around its kept draw list.
  - Check: a frame of a turning page and a turning item, compared pixel by
    pixel with a reference; frame time and allocations of a transition
    measured on a phone before and after.
  - 2026-12-24 (the user): "sound good except for pivot_in=page - I don't
    understand what it means ans stagger_max - explain with examples". So
    `rotate.x`, `rotate.y`, `order=` and `swing` becoming `rotate.y` are
    agreed; `pivot_in=page` and `stagger_max=` are open.
  - PROPOSED (Claude), 2026-12-24, in place of `pivot=` with
    `pivot_in=page`: one word `page_pivot=0x0.5`, a point of the page's
    box that every item turns about; `pivot=` stays a point of the item's
    own box. Inside a `page_transition` the camera is always at the page's
    center, whichever of the two is written.
  - DECIDED 2026-12-25 (the user): the word is `pivot_page=`, "so that
    it's in the same autocomplete place as "pivot".
  - Open, 2026-12-25: the name of `stagger_max=`. It is the latest moment
    the last item may start: with `stagger_by=0.042`, 6 tiles spread over
    0.21 s and are not changed, 40 rows would spread over 1.64 s and are
    held to 0.48 s. The user: "maybe stagger_max_total_time? a bit lengthy
    but descriptive. other options?". Claude's options:
    `stagger_max_total=`, `stagger_within=`, `stagger_total_max=`.
  - DECIDED 2026-12-25 (the user): "keep stagger_max_total". The word is
    `stagger_max_total=`.
  - SHIPPED (2026-12-26): `rotate.x` and `rotate.y` in any anim and in a
    slot, `pivot_page=`, one camera in front of the page's center for the
    lanes of a slot, a cut that turns with its item (`Draw::TurnPush`,
    `is_clip_turned`). `swing` in an anim is refused (G0063) with a line
    that names `rotate.y` and `pivot=0x0.5`; `tap_pulse` keeps its look.
    Seen on a PC as pictures of the tour's "Transitions" page; not seen
    on a phone. Still owed: PT28, PT29.

- <span style='color:deepskyblue'>DECIDED</span> **PT9: `enum
  PageTransition`.**
  PROPOSED (Claude). The build generates it, as it does `enum Anim`, so
  code can name a transition for one open.
  - DECIDED 2026-12-24 (the user): "pt9 - ok".

- <span style='color:lightgreen'>DONE</span> **PT10: less motion.**
  A setting in TurboDot that the app's own Settings page can write.
  ```rust
  pub enum MotionSetting { On, Off, OsPreferred }
  pub struct MotionSettings {
      pub page_transitions: MotionSetting,
      pub other_anims: MotionSetting,
  }
  ```
  - `On` always plays, `Off` never does, `OsPreferred` follows the OS.
    Reading the OS's setting is new code on each platform.
  - A page transition that is off plays its `opacity` lanes alone. The
    user: "cross-fade".
  - DECIDED 2026-12-24 (the user): "I'd like this to be controlled from a
    flag, which has settings like on/off/os_preferred or something like
    taht. I like my turnstiles even if no other anims for example". The
    names of the type and its fields are Claude's.
  - Open: with `other_anims` off a spinner that stops looks broken, so an
    anim needs a way to say it always plays.
  - PROPOSED (Claude), 2026-12-25, at the user's "design the spinner
    always-plays word":
    - What `other_anims` off does: an anim goes to its end at once. Every
      property has its last value, and what follows the anim (a `then`,
      the code that hears its end) runs as it would. It covers `anim`
      blocks, `transition` timings of a state and `tap_pulse`. It does not
      cover scrolling, the caret's blink, or what code moves frame by
      frame.
    - An anim with `repeat=forever` has no end, so it does not start and
      its nodes stay as written: a spinner is a still picture.
    - The word, on an anim's header: `plays_with_motion_off=true`.
      ```gogo
      anim spin repeat=forever, plays_with_motion_off=true {
          wheel.rotate from=0, to=360, duration=0.9
      }
      ```
    - It must be written, `true` or `false`, on every anim with
      `repeat=forever`: that is the one kind where "go to the end" means
      nothing, so its author says which it is, a sign that work goes on
      or decoration. On any other anim it may be left out and is `false`.
    - Not legal on a `page_transition`: page transitions have their own
      setting.
    - Other names: `plays_always=true` (shorter; "always" is not exact),
      `essential=true` (says why, not what, and starts with no verb).
  - 2026-12-25 (the user): "why not just stop the repeat=forever
    animation at its current value? and no need for
    plays_with_motion_off. thoughts?". Claude agrees: with `other_anims`
    off a `repeat=forever` anim stops where it is, or does not start, and
    no word is added. USER SEES: a spinner is a still wheel while work
    goes on. The ways out that need no new word: a progress bar that
    shows how far the work is, or a spinner the app's code turns, which
    the setting does not cover. `plays_with_motion_off=true` is
    <span style='color:orange'>LATER</span>, for when a still spinner is
    seen to mislead.
  - PROPOSED (Claude), 2026-12-25: both fields start as `OsPreferred`.
  - DECIDED 2026-12-25 (the user): "On by default for animations." Both
    fields start as `On`. So a still spinner is seen only after a person
    turns other anims off in the app, or after the app itself sets
    `OsPreferred` and the OS asks for less motion. It is seen on a page at
    rest too: the setting stops every anim at all times, not only while a
    page transition plays.
  - SHIPPED (2026-12-26): `gogo_ui::{MotionSetting, MotionSettings,
    OsMotion}`, `Runtime::set_motion`; in TurboDot
    `host.nav.set_motion_settings`, `host.nav.motion_settings`,
    `Program::set_motion_settings`, `DeviceFacts::os_motion`,
    `FixedDeviceFacts::os_motion`. The program reads the OS when it gets
    its device, when its window gets the keyboard and when it comes to
    the front. Checks: `less_motion::` (gogo-ui),
    `a_page_fades_while_page_transitions_are_off` (`examples/notes`), the
    tour's "Page transitions" button
    (`a_picked_transition_turns_both_pages`). Not as written above: the
    fade (PT30). Still owed: the OS on macOS, Linux and iOS (PT31). The
    Android reading is `PlatformServices.isLessMotionAsked`, built with
    an app's APK and not run on a phone yet. Pages the loop keeps for
    itself (`Cx::own_pages`) are not told the setting.
  - A `repeat=forever` anim asked to play while anims are off starts when
    they play again, unless code stopped it meanwhile: a page under the
    Settings page gets its spinner back with no code.

- <span style='color:lightgreen'>DONE</span> **PT11: a `draw=gpu` Surface or a
  child page inside an item that turns.** PROPOSED (Claude).
  - DECIDED 2026-12-25 (the user): "Show the Surface's last frame as a
    picture while the transition plays -> yes".
  - Child page: it turns once `PagePose` carries the turn (PT8).
  - `draw=gpu` Surface, two ways: hand the app the turn so its own code
    applies it, or show the Surface's last frame as a picture while the
    transition plays (the texture step of PT12).
  - USER SEES, if left: such a Surface stays upright while the item around
    it turns.
  - 2026-12-27: not built with PT46. The picture a page's strips are
    cut from leaves the Surface out, for the reason PT46 gives.
  - 2026-12-27 (the user): "let's design PT11". Found:
    - Only the examples have a `Surface draw=gpu`: the tour's
      `shop_page` and `world_page`, `examples/world`, the notes'
      `paper_page`. FanRust's Surfaces are `draw=picture`: quads,
      which turn already.
    - Today a debug build stops when such a Surface is turned
      (`gogo-wgpu` `ui.rs`, "is `draw=gpu` and is turned"), and a
      release build draws it upright in the place it has at rest. So
      a page with one cannot take `turnstile` in a debug build.
    - A child page is drawn with `PagePose`, an offset and an alpha:
      it stays upright while the item around it turns.
    - What PT46 says of formats holds for the strips' tile alone,
      which is `Rgba8Unorm` on every PC and phone. A texture the
      engine makes for one Surface can have the color format and the
      depth format of the pass that draws the pages. The page's
      pipelines then fit it as they are: `draw_surface_gpu` gets a
      pass on that texture, and no page's code changes.
  - PROPOSED (Claude), 2026-12-27, not ruled on:
    - (1) The rule: a `Surface draw=gpu` takes every motion word as
      any other box does. Where a viewport can show it (in place,
      moved, larger or smaller) it is drawn as today, with no texture
      and no extra pass. Where it cannot (a turn in 3D, a 2D
      `rotate`, a page's strips), the engine draws the Surface into a
      texture of the Surface's size in pixels first, and shows the
      texture in its place, as a picture. No new word in gogo, and
      the debug stop is deleted.
    - (2) How: in `Program::gpu_draw_as`, before the pass that draws
      the pages, as the strips' picture is made. The draw walk marks
      such a Surface; TurboDot opens a pass on the Surface's texture
      (the pages' color format, a depth buffer of the pages' depth
      format if they have one, depth 1.0), calls `draw_surface_gpu`
      with a `SurfacePlace` whose rectangle is the whole texture, and
      hands the renderer a picture command in the place of
      `Draw::GpuSurface`. The texture is kept while the Surface needs
      it and its size holds, and let go the first frame it does not.
    - (3) Fork, each frame or once: the user's words were "the
      Surface's last frame". Once: one extra pass at the start; a
      world stands still while its page turns, and on the way in it
      jumps ahead when the turn ends. Each frame: the world goes on
      while it turns, at one extra pass a frame while the turn plays,
      and no state to keep (when the picture was made, whether it is
      stale). Claude's pick: each frame. In a page's strips it is
      once either way: the page's picture is made once.
    - (4) Fork, `opacity` and `brightness`: today gogo hands the
      Surface's opacity to the page's code (`SurfacePlace::opacity`),
      which applies it or not, and `brightness=` does not reach it.
      USER SEES: a 3D model is there at full strength at once while
      the page around it fades in. With (1) the texture's quad can
      take both. Claude's pick: yes, a faded or darkened Surface goes
      by its texture too, and `SurfacePlace::opacity` is deleted
      (breaking). Cost: the extra pass while a fade plays, and every
      frame for a Surface that is half clear at rest.
    - (5) The texture's colors are multiplied by alpha, and the
      renderer reads a picture's as not multiplied: a half clear
      drawing would get dark edges. A picture command gets a bit that
      says "multiplied", and the shader divides. The same bit mends
      the darker edges of a page with no background in strips
      (PT46).
    - (6) Child page: `PagePose` gets the turn of the item it is in
      (the hinge, the angles, the camera, in the window's space), and
      the child's kept draw list is drawn under it: no texture, sharp,
      and it goes on changing. A box of the child that turns by
      itself keeps its own turn and loses the parent's, as two nested
      turns do today. In a page's strips, the child page's draw list
      is drawn into the page's picture after the box it is in.
    - <span style='color:gray'>CUT</span> (proposed): hand the page's
      code the turn as a matrix. No texture, but every page with a
      Surface writes it into its shaders, a scissor cannot cut a
      turned rectangle, and a page that leaves it out looks broken.
    - Stays as it is: "draw into your own texture and show it with
      `draw=picture`" works today, for a page that wants the picture
      at rest too.
  - DECIDED 2026-12-27 (the user): "go with your picks for PT11 and
    both rulings, build all". So: each frame, fades and `brightness=`
    too, and the child page.
  - SHIPPED (2026-12-27), as (1) to (6) say, with these differences:
    - (5) is the texture's type, not a bit on each picture command:
      `UiRenderer::set_external_tile` takes a tile and marks its
      texture as multiplied by alpha, and each Image that shows it is
      drawn so. A Surface's own picture is marked the same way. No
      draw command grew.
    - The Surface's texture is a multiple of 64 device pixels a side,
      and the code draws in its top left part: a Surface whose size
      changes while it turns would otherwise get a new texture each
      frame.
    - The build's refusal of `rotate=` on such a Surface (G7017) is
      retired, with its section of `gogo-errors.md`.
    - A host with its own frame loop calls
      `UiRenderer::render_surface_pictures` after `prepare_pages` and
      before its pass; a debug build stops with that line when it
      does not. TurboDot's two hosts do.
    - The child page: `gogo_ui::drawn_turn` reads the turn a box is
      drawn under, `PagePose` carries it as `PageTurn`, and the child
      page's lists reach the renderer inside it, with what cuts the
      page at its box. In strips: the picture is made of the page's
      list and those of the pages in its boxes
      (`UiRenderer::render_pages_to_texture`).
    - The tour shows both: its shop page comes by `turnstile` and its
      world page by `blinds`.
    - Limits, each a thing a person can see: a child page takes the
      nearest turn only, and what a box above that one does to its
      size (`scale`, `translate.z`, as `burst` writes) does not reach
      the child page, as before. A press on a child page while its box
      is turned was not checked. A Surface half clear at rest costs
      the extra pass every frame.
    - Checks: see "Built so far". Each was seen red with the code
      broken in place. Pictures looked at: the shop's model with a
      sloped lower edge while its page turns, the world in the eight
      strips of its page, the lab's page as strips with the stage's
      tiles in them. Not seen in a window by a person.

- <span style='color:lightgreen'>DONE</span> **PT12: strips by texture.**
  `blinds` and `louvers` cut the page into 5 to 14 slats, each on its own
  axis. A row that crosses a slat's border belongs to two slats, and a
  quad carries one turn. So each page is drawn once into a texture, then
  one picture quad per slat a frame.
  - Cost: one extra pass at the tap, about 10 MB per page for a window of
    1080 by 2400 pixels, and the page is frozen while it plays (a caret
    stops blinking).
  - The user: "plan the texture way".
  - <span style='color:gray'>CUT</span>: draw the page again per slat
    (every quad on a border once per slat it touches, in one batch per
    slat, for both pages, with a cut that is no screen rectangle once the
    slat turns).

- <span style='color:red'>TODO</span> **PT13: a hero item.** PROPOSED
  (Claude): `hero=<name>` on a node of each page; the item flies from its
  place on one page to its place on the next. Needed by `continuum`.
  - 2026-12-25 (the user): "let's design it now, it's a cool thing to do
    and have with the rest. other options for "hero" item name?". The
    design below is PROPOSED (Claude), 2026-12-25.
  - The mark: `shared_item=<name>` on a node of each page. Two nodes with
    the same name on two pages are a pair. It reads beside
    `page_item=true`. Other names: `hero=` (Flutter's word, says nothing to
    one who does not know it), `twin=`, `page_twin=`, `match=`.
  - The motion: `each shared_item { fly duration=0.5, easing=expo_out }`
    in an `enter` slot. The page that enters says whether pairs fly. With
    no such line nothing flies and a marked node moves as the rest of its
    page does.
    ```gogo
    page_transition continuum order=top_down, stagger_by=0.036, pivot_page=0x0.5 {
        forward_exit wait_for_completion=true {
            each page_item { rotate.y to=80, duration=0.26, easing=expo_in
                             and opacity to=0, duration=0.1, offset=0.16 }
        }
        forward_enter {
            each shared_item { fly duration=0.5, easing=expo_out }
            and each page_item { rotate.y from=-48, to=0, duration=0.5, easing=expo_out
                                 and opacity from=0, to=1, duration=0.1 }
        }
    }

    Image avatar shared_item=avatar      // in a row of the people page
    Image portrait shared_item=avatar    // on the person page
    ```
  - What `fly` does: the node of the page that enters starts at the box of
    its pair and ends at its own, scaled evenly, and fades in. The pair
    goes the same way and fades out. Two same pictures look like one that
    grows; a small name and a large title cross over.
  - While the exit plays, the node of the page that exits stays where it
    is, lit, and takes no part in its item's turn. Both nodes are drawn
    over both pages, outside any clip of a list.
  - Which node, when a page has many with one name (each row of a list):
    first the node code names at the open, then the one in the item that
    was pressed or chosen, then the only one drawn. On Back the page under
    uses the node it flew from, if that node is still there.
  - No pair, a node off the screen, or page transitions off (PT10): no
    flight, and the slots play as they do without the mark.
  - A `shared_item` may sit inside a `page_item` (PT5 does not refuse it),
    and one node may carry both marks.
  - A name that is on one page of the program only does not build.
  - Cost: `translate`, `scale` and `opacity` of two small subtrees; no
    layout, no texture. On Back the page that exits lives until its
    node's flight ends.
  - Open: which point of the two boxes is matched (a corner or the
    center), where the boxes do not have the same shape; whether TurboDot
    knows, at the open, which node was pressed or chosen.
  - 2026-12-25 (the user): "rules sound good"; to `each shared_item { fly
    }`: "sounds good". So the rules above and the way the flight is
    written are agreed. The name of the mark is open.
  - The name, 2026-12-25 (the user): "maybe shared_page_item? or
    page_item_shared?", and on `Image avatar shared_item=avatar`: "it kind
    of feels like "the shared item is "avatar" somewhere else, not this
    image". options? or keep it". PROPOSED (Claude): the mark is
    `page_shared_as=<label>` and the target `each page_shared_item { }`.
    `as` says the value is a label this node goes by, not another node;
    the word sorts with `page_item=` and `page_transition=`; a search for
    `page_shared` finds the mark and the target. Examples give the node
    and the label different names: `Image thumb
    page_shared_as=person_photo`.
  - What the pressed or chosen node is for: which row's node flies when
    every row carries the label; `order=from_tap` (PT8), which starts at
    the place of the press; the flight back into the same row on Back; a
    row chosen with Enter, whose center stands in for the press. A page
    opened with no press (from code, a link, a share from another app)
    has no such node: no flight, and `order=from_tap` falls back to
    `top_down`.
  - Read 2026-12-25: gogo's input keeps the node and the row's key of the
    last tap (`LastTap` in `crates/gogo-ui/src/input.rs`, for a double
    tap). A row chosen with a key is not checked.
  - Which point is matched, PROPOSED (Claude), 2026-12-25: nothing to
    write. The box of a node is the box of what it draws (a Label's lines
    of text, an Image's picture, else the node's box), so a title that
    fills the page's width counts as wide as its letters. The two centers
    are matched, and each node is scaled evenly to fit inside the other's
    box. The same name at two sizes and the same picture at two sizes then
    land exactly; a square picture and a wide one cross over at one
    height. Not planned: a stretch that is not even.
  - 2026-12-27 (the user), on the box of what a node draws: "do it.
    Let's name it "animation box is determinied by what node draws"".
  - SHIPPED (2026-12-27): the animation box (`draw::animation_box`). A
    Label's is the box of its text, where its alignment and padding
    put it; an Image's the box of its picture (`fit=contain`); any
    other node's, and a text or picture that fills its box, the node's
    own rectangle. `Runtime::hold_page_shared_items` takes the page's
    text measure for it, and a flight in starts in its page's next
    frame, which has that measure. USER SEES: a name in a row and a
    title that both fill their rows start with the letters of one
    exactly on the other's; before, the title started half as large
    in the middle of the row. Check:
    `the_animation_box_is_determined_by_what_the_node_draws`. PENDING -
    a label on one page of a program only still builds. Not looked at
    on a screen: the tests read the boxes and the motion.
  - DECIDED 2026-12-25 (the user): "page_shared_as with each
    page_shared_item, three rules sound good". So the mark is
    `page_shared_as=<label>`, the target is `each page_shared_item { }`
    (where this entry writes `shared_item`, read those), and the matched
    point follows the three rules above. The sketch under "The design, as
    it reads" has the names as decided. `page_shared_item` after `each`
    gets the keyword color, as `page_item` does (PT14).
  - SHIPPED (2026-12-26): the flight. gogo: `Runtime::
    hold_page_shared_items`, `set_page_shared_boxes`,
    `take_page_shared_arrivals`, `fly_page_shared_items_out`,
    `set_page_shared_item`; TurboDot pairs the two pages as one opens
    over the other and at Back (`Program::pair_shared_items`,
    `follow_shared_flights`), and `host.ui.set_page_shared_item(node)`
    names the box. A held or flying box leaves its page's draw list and
    is drawn after every page (the road of `above_children`), so no list
    cuts it and no item turns it. The page that leaves at Back stays
    until its box has flown. `continuum` is the seventh effect of
    `examples/tour/ui/turnstile.gogo`. Checks: `page_shared_item::`
    (gogo-ui), `the_pressed_item_flies_to_the_next_pages_title` (tour).
    Not looked at on a screen or a phone.
  - Still owed, so this entry stays open:
    - The box of what a node draws. Built: the node's own rectangle. A
      `Label` that fills its row counts as wide as the row, so it is
      scaled by the row's width. USER SEES: a title that flies from a
      short name starts too small. Until then: `width=hug` on the Label.
    - "A label that is on one page of the program only does not build":
      not built; such a label flies nothing.
  - Limits found while building (Claude's calls):
    - A page a box opens in (`open_inside`) pairs with no page: only
      pages of the back stack do.
    - A row chosen with a key gives no press: the page names the box
      (`set_page_shared_item`), as the design says.
    - With page transitions off nothing flies and nothing is held.

- <span style='color:deepskyblue'>DECIDED</span> **PT14: colors in the
  editor.**
  `page_transition` and the four slot words get the keyword color, where
  `anim` is today. `page_item` after `each` gets the keyword color.
  `page_item=true` on a node keeps the color every prop key has. The user:
  "on node prop-key color". The file is `vscode/syntaxes/gogo.tmLanguage.json`.

- <span style='color:red'>TODO</span> **PT15: not checked yet.**
  - How a list's clip cuts a row that turns toward the viewer.
  - Whether `each` reaches the rows of a `repeat`.
  - The cost of a page's draw walk per frame while its items move, on a
    phone.
  - A new navigation while a transition plays: the demo runs the playing
    one to its end at once.
  - G0060 refuses an anim that moves nothing; what it says for a slot.
  - READ 2026-12-25, at the user's "check the PT15 points". Nothing was
    run; each line says what the code does today and what the design
    needs. What is PROPOSED here is Claude's.
    - **A list's clip.** A clip outside a turn is a scissor, a rectangle
      straight on the screen (`Draw::ClipPush` with no turn in force,
      `crates/gogo-wgpu/src/ui.rs`); the 3D turn is done later, in the
      vertex shader. USER SEES, if left: a row that turns toward the
      viewer grows past its list's box and is cut along the box's edge.
      Three ways: leave it; lift the clip from an item while the
      transition plays (a row half in view then shows whole, over what is
      above the list); cut each item where it was cut at rest, turned
      with it. PROPOSED: the third. A quad already has a slot for such a
      rectangle (`TurnedClip`, made for a 2D turn); the 3D case needs the
      place of the fragment before the turn, in a shader used only by a
      frame that has such a clip. It goes with PT8's renderer work.
    - **`each` and the rows of a `repeat`.** An `each .Style` lists its
      wearers at build (`style_wearers`, `crates/gogo-ui/src/compile.rs`),
      and a row is a copy of its template's nodes made at run time
      (`row_nodes`, `crates/gogo-ui/src/runtime.rs`). So an `each` of
      today does not reach rows. Not proven by a run. The design needs:
      `each page_item` and `each page_shared_item` list their nodes when
      the slot starts to play. They must anyway, to know which items are
      on the screen and where.
    - **The draw walk.** The kept draw list copies the commands of each
      subtree whose look did not change and makes those of the others
      again (`draw_retained`, `DrawCache`). Not read: whether a change of
      motion alone makes a subtree's commands again. If it does, a
      transition makes every item's commands again each frame, and the
      mend is to write only the new angle into the item's push command.
      The phone measurement is still owed.
    - **A new navigation while a transition plays.** Today nothing waits:
      `leave` runs at once, several pages can be on their way together
      (`on_their_way`), and a new anim takes a property from the one
      that was moving it (the handoff law) but starts at its `from=`, so
      a page caught half turned jumps to it. PROPOSED, the demo's rule:
      the playing transition goes to its end at once (each page at the
      end of its slot, a flight landed, an `enter` that waited is
      dropped), then the new one starts. A player can already be written
      at any time of its chain.
    - **G0060 in a slot.** It is raised for an `each` that finds no node.
      `each page_item` always finds one (a page with no mark is its own
      item), and `each page_shared_item` with no pair plays nothing and
      is no error, so neither raises it. An empty slot is legal.
      PROPOSED: a slot takes only a bare step, `each page_item` and
      `each page_shared_item`; a node's name or `each .Style` in a slot
      does not build, because the block belongs to no page.
    - **A row chosen with Enter.** A key accept and a tap run the same
      completions for the node in focus (`activate_focused`,
      `crates/gogo-ui/src/input.rs`), so the node is known in both cases
      and one place can keep it for the open.
  - DECIDED 2026-12-25 (the user), to the three proposals above:
    - A list's clip: "go with your pick - third". Each item is cut where
      it was cut at rest, turned with it.
    - A new navigation while a transition plays: "yes". The playing one
      goes to its end at once, then the new one starts.
    - What a slot may hold: "ok". A bare step, `each page_item` and
      `each page_shared_item` only.
  - Still owed: the phone measurement of the draw walk, and a run that
    shows an `each` of today does not reach a `repeat`'s rows.

- <span style='color:red'>TODO</span> **PT16: the order of the work.**
  PROPOSED (Claude), each a unit that is checked by itself.
  1. The block, the slots, the root's word, `wait_for_completion=true`,
     bare steps, and TurboDot plays them (PT1, PT2, PT3, PT6, PT9, PT14).
     FanRust's slide moves over. Check: every page slides as before, frame
     by frame.
  2. `page_item` and `each page_item` (PT4, PT5).
  3. The motion words and the renderer (PT8).
  4. The effects file, first row of PT7's table.
  5. Less motion (PT10).
  6. PT11, PT13, PT12.
  - 2026-12-25: the user wants PT13 "with the rest", so it goes after
    step 4, before less motion.

- <span style='color:lightgreen'>DONE</span> **PT17: a page that takes
  another's place.** `Nav::replace` was not in the design. Before, the
  replaced page played its root's `on:hide` over the new page
  (`program.rs`, `replace`). Now it plays its `forward_exit` and is drawn
  under the new page until that one is in place (`stay_under`,
  `is_way_over`). USER SEES: with `slide`, whose `forward_exit` is empty,
  the old page no longer slides out to the right: it stays still under the
  page that slides in, then is gone. Where the new page is in place at
  once, the old one is gone at once. Check:
  `a_page_whose_file_names_no_anim_comes_and_goes_at_once`,
  `a_page_opened_in_place_of_another_takes_its_place`. Claude's call
  while building; the user has not ruled.
  - 2026-12-27 (the user): "do it". Asked whether a page turned in 3D
    then shows under another: no. A page whose exit leaves it lit
    shows flat, at rest, under the page that comes.
- <span style='color:lightgreen'>DONE</span> **PT18: when the page under
  takes part.** Before, the page under played its `on:uncover` only when
  the page over it took time to leave. Now the page under plays its
  `forward_exit` and `back_enter` when the page over it is fullscreen and
  names a `page_transition`, whatever that block's slots hold. A page
  over it with no `page_transition` comes and goes at once, and the page
  under does not move (`Program::has_page_transition`). USER SEES: in
  FanRust the list of effects stays still when the effect page, which has
  no transition, closes. A home page with a `back_enter` comes in from the
  left after a page whose block has an empty `back_exit`: before, it was
  in place at once. Check:
  `a_page_whose_file_names_no_anim_comes_and_goes_at_once`. Claude's call
  while building; the user has not ruled.
  - 2026-12-27 (the user): "do it". Asked whether it changes what a
    person saw before: no, it keeps it. Read literally, "each page
    plays its own slots" would slide FanRust's effects list in after
    the effect page, which leaves at once.
- <span style='color:lightgreen'>DONE</span> **PT19: a page in a box**
  (`set_child_page`, `show_child_page`, `open_pages_inside=true`). It
  plays its `forward_enter` the first time the box shows it, as its
  root's `on:show` did. A page opened over another inside a box plays
  `forward_enter` and `back_exit`; the page under it plays `back_enter`
  and no `forward_exit`, and nothing waits (`open_inside.rs`). USER SEES:
  a tab's page comes in once, the first time its tab is picked.
- <span style='color:lightgreen'>DONE</span> **PT20:
  `Runtime::set_page_transition`** sets the block the page uses from then
  on. PT9 said "for one open": a caller sets it before each open that
  differs. No call in TurboDot's `Nav` passes it yet.
- <span style='color:lightgreen'>DONE</span> **PT21: `order=from_tap`.**
  TurboDot keeps where the person pressed last (`Program::pressed_at`) and
  hands it to the slot. A key press or Back forgets it: the order is then
  `top_down`. USER SEES: after a tap on a tile, the items of both pages
  start from that tile. Check:
  `order_from_tap_starts_nearest_to_the_press`.
- <span style='color:lightgreen'>DONE</span> **PT22: the hook calls.**
  `gogo_ui::Hook`, `Runtime::play_hook` and `Runtime::is_hook_playing`
  were there for TurboDot's page stack, which now plays slots. A host of
  another kind may still use them. Keep or remove: the user's call.
  - 2026-12-27 (the user): "ok to remove play_hook. or maybe we need it
    for some cases e.g. demo tour? why do we call it hook? maybe
    is_page_transition_playing?"
  - SHIPPED (2026-12-27): `play_hook` and `Hook` are removed: nothing
    but their own test called `play_hook`, the tour not either.
    `is_hook_playing(page, node, Hook::Show)` is
    `is_on_show_playing(page, node)`, with `is_on_hide_playing` beside
    it: named after `on:show=` and `on:hide=` as a page writes them. It
    asks about one box's own anim (the notes example waits for a count
    to come in), not about a page: `is_page_slot_playing` is the
    question for a page's transition. Check:
    `code_asks_whether_a_nodes_on_show_or_on_hide_plays`.
- <span style='color:lightgreen'>DONE</span> **PT23: the old card.**
  `docs/cards/event/uncover.md` should be deleted. Claude's session may
  not run `git rm`, so the file is one line that points to `back_enter`.
  - 2026-12-27: the user deleted the file (`27c515fe`).
- <span style='color:lightgreen'>DONE</span> **PT24: the name in Storvald's
  editor.** `written.rs` knows an anim's name, a style's, an
  arrangement's. A `page_transition`'s name is not there yet, so a click
  on `page_transition=slide` does not go to the block.
  - 2026-12-27 (the user): "do it".
  - SHIPPED (2026-12-27): `NameKind::PageTransition`. Ctrl+click on the
    name after `page_transition=`, on a View or in a style, goes to the
    block, in the file or in one it uses; the word beside it is "page
    transition"; after `page_transition=` the blocks' names are offered
    and no `$value`. USER SEES: a click on `feather` of
    `page_transition=feather` opens `turnstile.gogo` at the block. Check:
    `each_kind_of_name_leads_to_its_line`, `a_name_says_what_it_is`,
    `the_page_transitions_a_file_can_name`. Not built: a rename. The
    editor renames no name of any kind (an anim's and a style's
    neither): that is a feature of its own.

- <span style='color:lightgreen'>DONE</span> **PT25: a cached page opened
  again while it leaves.** PT15 said a new navigation ends the transition
  that plays. For a cached page that the new open shows again
  (`live_page_for`), ending it meant `left`, a question whether it stays
  cached, and a page taken out of the cache a moment later. Now that one
  page stays on its way and the open takes it over (`leaving_page_for`,
  `end_ways_now(keep)`). USER SEES: Settings closed and opened again
  within 0.2 s comes in from the right again; its code hears no `left`.
  Check: `a_cached_page_opened_again_while_it_leaves_never_left`.
- <span style='color:orange'>LATER</span> **PT26: the speed job.** GitHub's
  `counts` job compares instruction counts with the commit before
  (`perf-data`, `functions/`). At `525c69a` against `f5a862f`: up
  `still_frame` 2383 to 2412 (+1.2 %: `Program::end_ways` was called each
  frame; it now returns at once with no page on its way),
  `open_code_page` +0.96 % and `color_code` +0.22 % (`Syntax::words`: the
  keyword list is 8 words longer and a word is looked up in it one by
  one), `dock_drag_step` +0.94 % (`LookCopy::diff`, not looked into),
  `mouse_move` +0.31 % (`Page::prop_by_id`, not looked into). Down:
  `open_controls_page` -24 %, `dock_drop` -6.3 %, `slide_frame` -4.3 %,
  `leave_and_come_back` -2.9 %, `compile_controls_page` -1.9 %. The job
  was red before this change too (`e19992e`, `f5a862f`). USER SEES:
  nothing measured on a phone moved (FanRust D357).
  - 2026-12-26, at `6acbf4f` against `525c69a` (the turn, less motion and
    the flight): `slide_frame` +1.1 % (33 instructions), `leave_and_come_back`
    +1.0 %, `open_controls_page` +0.8 %, `still_frame` +0.4 % (9
    instructions), `text_change` +0.3 %, `slider_drag_step` +0.2 %,
    `compile_controls_page` +0.2 %; down: `color_code` -0.4 %,
    `open_list_page_again` -0.3 %. Not looked into function by function.
    Likely each frame's new questions: whether the program plays anims
    (`Runtime::tick`), whether a flight is over, whether two pages are
    paired (`Program::frame`). On the phone a slide costs what it did
    (FanRust D358).
  - 2026-12-27, at `d463371` against `f0f0b31` (PT13's box, PT22, PT24,
    PT27, PT30): up `color_code` +0.8 %, `many_carets_down` +0.2 %,
    `open_code_page` +0.2 %; every other count within 0.15 %, the
    frame of a slide and the still frame among them. Not looked into.
    The three color a code page's words; on that road this change adds
    one arm to `WordInLine::find`. On the phone a start and a slide
    cost what they did (FanRust D359).
  - 2026-12-27, at `9ddcf52` against `29c9f2d` (PT32 to PT36): up
    `open_code_page` +0.35 %, `open_controls_page` +0.30 %; down
    `dock_drag_step` -1.42 %, `color_code` -0.81 %, `scroll_step`
    -0.20 %; every other count within 0.1 %. Not looked into. A page's
    open orders the drawn pages, which now asks one more question
    (`topmost_hiding_backdrop`). On the phone a start and a slide cost
    what they did (FanRust D360).
  - 2026-12-27, at `6f285b6` against `9ddcf52` (PT38): no count moved
    by more than 0.1 %, and the job passed. On the phone a start and a
    slide cost what they did (FanRust D361).
  - 2026-12-27, at `ab2d133` against `6f285b6` (PT37, PT41): the job is
    red. Up: `slide_frame` +1.24 % (2972 to 3009 instructions),
    `still_frame` +1.16 % (2421 to 2449), `leave_and_come_back`
    +0.84 %, `slider_drag_step` +0.19 %, `open_controls_page` +0.14 %;
    down: `dock_drag_step` -0.59 %, `open_code_page` -0.57 %,
    `many_carets_down` -0.20 %, `compile_controls_page` -0.12 %. The
    cause, from `functions/` on `perf-data`: all of a frame's rise is
    in `Runtime::tick` (+28 in a still frame, +37 in a frame of a
    slide), the two clocks of `MotionSetting::AtSpeed`: each tick
    reads two speeds and makes two products, and each player picks
    its clock. For the perf pass: keep the two speeds as numbers when
    the settings are set. In `leave_and_come_back`, `Page::prop_by_id`
    +139 too: while a slot plays, the resolve looks up the page's
    transition twice, once for the hinge and once for the field of
    view; once is enough. On the phone a start and a slide cost what
    they did (FanRust D362). GitHub ran no macOS job at this commit:
    it had no macOS runner free.
  - 2026-12-27, at `75b249a` against `50aa14c` (PT44, PT45): the
    steps that draw many boxes rose. A dock drag step 539,619 to
    670,822 instructions (+24 %), a scroll step +6.8 %, a dock drop
    +6.8 %, the draw list of the list page +4.0 %, a slider drag step
    +3.9 %, the list page's first frame again +3.8 %, a text change
    +3.3 %, a splitter drag step +3.0 %, a dock bar step +2.9 %, a
    mouse move +2.4 %. Cause, read in the code: the draw walk asked
    for each box's `brightness`, and a word no file writes is looked
    for in the node's words and in every default of the theme.
    FIXED the same day: the walk reads `brightness` only where the
    page's file writes it or code, an anim or a `transition` writes
    it now (`Resolved::brightness`); check
    `brightness_from_code_and_from_a_when_on_a_page_that_declares_none`.
    The job's counts at `b2510fe`, against `50aa14c`: a dock drag step
    547,405 (+1.4 %), a slider drag step +1.0 %, a mouse move +1.1 %,
    a scroll step +0.9 %, a text change +0.9 %, the draw list of the
    list page +0.8 %, a dock drop +0.7 %. So the fix took back all but
    about 1 %.
  - 2026-12-27, at `e70d7a3` (PT46): a still frame and a frame of a
    slide +30 instructions each (2449 to 2479, 3009 to 3039): each tick
    asks whether a slot shows the page as strips. A page opened +2 %
    over the day (141,874 to 144,734): its runtime asks once whether
    the page writes `brightness`, and holds the strips' play. For the
    perf pass: one flag for "a page slot plays" in front of the tick's
    page-slot checks.
  - 2026-12-27, FanRust pins `b2510fe` (D363). On the OnePlus a slide's
    frame reads the same (4.2 to 4.3 ms, 188 allocations) and a start
    too: 740 against 734 ms over eleven starts each. The build that
    starts second in a pair reads about 20 ms higher there, so half the
    pairs were run in the other order. GitHub at `b2510fe`: every job
    green, both macOS jobs too, but `counts`.
  - 2026-12-27, at `bbf6317` (PT11, PT48, PT49, `letter_spacing=`),
    against `07d4205`. A page opened +1.4 % (144,734 to 146,799): its
    runtime asks once more whether the page writes a word
    (`letter_spacing`). A still frame +22 instructions (2479 to 2501)
    and a frame of a slide +19 (3039 to 3058): not looked into function
    by function; each tick now also asks whether a box is tilted by a
    press, and each prepare whether a Surface's picture is still used.
    The list page's first frame drawn again +0.55 %, a splitter drag
    step +0.41 %, a dock bar step +0.37 %, a text change +0.33 %, the
    list page's draw list +0.23 %. Down: `color_code` 1.0 %, a dock
    drag step 0.4 %. At `8075db1`, one commit before, the draw list
    was +2.35 %: the fix is in PT49's entry. For the perf pass: the
    same one flag as above, for "a box is tilted by a press" too.
  - 2026-12-27, FanRust pins `bbf6317` (D364). On the OnePlus a slide's
    frame reads the same (4.0 to 4.2 ms, 188 allocations). A start
    reads the same as far as that phone can tell: 750 against 733 ms
    over eleven starts each, 750 against 746 ms over the last six of
    each (the older build's own starts rose by 45 ms over the half
    hour). GitHub at `bbf6317`: every job green but `counts`;
    `build-mac` was cancelled, not failed.
  - 2026-12-27, at `9551bd1` (`expo` at 7, a Surface's code asks for
    its pass): no count moved against `bbf6317`, and the job was
    green (it holds a commit to the one before it). At `0cd87b7`
    (`order=` on an `each` line): a dock drag step +0.57 % (544,977
    to 548,079), every other count the same; the job is red on it. A
    dock drag plays no page slot: not looked into.
    At `22031d3` (a font family with weights): the dock drag step is
    back at 544,982, so its rise at `0cd87b7` was not that change's.
    The job is red again: leaving a page and coming back +0.23 %
    (112,998 to 113,254 instructions), every other count within
    0.15 %. Likely the one more look a text box's font takes on a
    page (`Resolved::font`); not looked into.
    At `c78ebb9`, `d64f09c` and `796a048` the job is green: each
    holds a commit to the one before it, and the count that moved
    most is the open of the controls page, +0.14 % at `d64f09c`.
    FanRust pins `796a048` (D369): on the OnePlus a
    start and a slide's frame read as at each pin before it (app up
    753 against 766 ms, 4.1 to 4.2 ms a frame).
    What stays: a `Motion` is two numbers larger, and the walk calls
    `seen_in_depth` for each box, which returns at once for a flat
    one.
- <span style='color:lightgreen'>DONE</span> **PT27: `zipper` and `domino`.** The
  demo's `zipper` hinges every other item on the page's right edge, and
  `domino` hinges each item on its own bottom edge. A block has one
  `pivot_page=` and no word for "every other item" or for an item's own
  hinge (a box's `pivot=` is the box's, not the effect's). PROPOSED:
  `pivot_item=0.5x1` on the block for `domino`; for `zipper` the user's
  call whether it is worth a word.
  - 2026-12-27 (the user): "let's design". PROPOSED (Claude):
    - `pivot_item=0.5x1` on the block's line, beside `pivot_page=`: each
      item turns about that point of its own box (shares of the box, as
      `pivot=`). One block takes one of the two; both do not build. The
      page's one camera stays. It wins over a box's own `pivot=` for the
      turns of the slot. Without it a page must write `pivot=0.5x1` on
      every marked box, which puts the effect's hinge into each page.
    - `mirror_every_other=true` on the block's line: every second item,
      counted in the block's `order=`, plays the slot as its mirror image
      left to right. `rotate.y`, `rotate` and `translate.x` change sign,
      and the x share of `pivot_page=` or `pivot_item=` becomes 1 minus
      itself. `zipper` is then `feather` with that word. Rows of a list
      that slide in from the left and the right in turns are the same
      word with `translate.x`.
    - Other ways for `zipper`, not picked: a second body for every other
      item (`each page_item { … } alternate { … }`), which also allows two
      bodies that have nothing to do with each other and can get out of
      step; `each odd page_item` and `each even page_item`, two new words
      for one effect.
    - Not in this: the demo starts with the other side on Back
      (`zipLeft`). The four slots are written out here, so Back plays
      what `back_exit` and `back_enter` say.
  - 2026-12-27 (the user): "pivot_item proposal sounds good"; "zipper -
    mirror_every_other idea is ok, would like a better name. every other
    what? motion? item? etc", and "is there potential generalization of
    this or not yet?"
  - SHIPPED (2026-12-27): `pivot_item=0.5x1` as proposed
    (`ItemPivot::OfItem`). The other word is
    `every_other_item=mirrored` (Claude's name): it says what is
    counted, the item, and its value says what happens to it, so a
    later value needs no new word. `zipper` and `domino` are in
    `examples/tour/ui/turnstile.gogo`, nine effects now. Only the
    block's point is mirrored: a box's own `pivot=` stays. USER SEES:
    in the tour, "zipper" swings the list's rows away on the left edge
    and the right edge in turns; "domino" tips each row over on its
    bottom edge. Check:
    `each_item_turns_about_the_blocks_point_of_its_own_box`,
    `every_other_item_plays_the_mirror_image`.
  - A wider form, not built (Claude, 2026-12-27): a second body for
    some of the items (`each page_item { … }` twice, the second for
    every other one, or for the first or last). It would cover an
    effect where two groups of items do two different things. One
    effect of the demo's fourteen needs every other item, and none
    needs two bodies; two bodies must be kept in step by hand. So: not
    yet.
- <span style='color:orange'>LATER</span> **PT28: a box turned at rest.**
  `rotate.x` and `rotate.y` are lanes of an anim, as `swing` was. A
  `Panel card rotate.y=20` does not build. They become properties when a
  page needs a tilted card.
- <span style='color:orange'>LATER</span> **PT29: the speed of a turn.**
  Not measured on a phone yet. Two known costs: the `turned_clip` shader
  is compiled in the first frame that turns a cut (`has_turned_clip`), and
  a page whose root turns (`turnstile`) is not moved as a finished picture
  (`PagePose` has no turn): its draw list is walked each frame. FanRust
  uses neither today.

- <span style='color:lightgreen'>DONE</span> **PT30: what a page plays with page
  transitions off.** PT10 says "plays its `opacity` lanes alone", and the
  user's word was "cross-fade". Built (Claude's call): a fixed fade.
  A page that names a `page_transition` fades in at `forward_enter` and
  out at `back_exit`, in 0.15 s, straight; at `forward_exit` and
  `back_enter` nothing plays, so the page under stands still and shows
  through. No page waits for another. Why not the block's own lines: a
  slide with no `opacity` line would be there at once, with no fade at
  all, and `each page_item` fades would still come one after another over
  half a second. USER SEES: every transition looks the same with the
  setting off. The other way, if wanted: play the block's `opacity` lines
  and add the fade only where it has none.
  - DECIDED 2026-12-27 (the user): "I prefer no fade if not specified and
    transitions off". So with page transitions off a slot plays its
    `opacity` lines and nothing else, and a block that writes none has its
    page there at once. The fixed fade (`PAGE_FADE_SECONDS`,
    `Runtime::play_page_fade`) goes. Not built yet.
  - PROPOSED (Claude), 2026-12-27, two points the decision leaves open:
    - Each `opacity` line plays for its own `duration=` along its own
      `easing=`, from the slot's start, for every item at once: no
      `offset=`, no `stagger_by=`. Else `feather` off would still take
      0.76 s to blink its items out one after another.
    - No page waits for another (`wait_for_completion=true` is not read):
      the two pages' fades play together, which is the crossfade.
  - 2026-12-27 (the user): "ok with suggestions, build it".
  - SHIPPED (2026-12-27): `SlotLines::OpacityAtOnce`. The fixed fade is
    gone (`PAGE_FADE_SECONDS`, `PAGE_FADE_ANIM`, `Player::fade`,
    `Runtime::play_page_fade`). Two `opacity` lines of one body play
    one after the other. USER SEES: with the setting off, a page of the
    notes example fades in for the 0.24 s its file writes and stays in
    place, and so does a FanRust page, whose `slide` writes the same
    `opacity` lines. A page whose block writes none is there at once.
    Check:
    `a_slot_plays_its_opacity_lines_alone_while_page_transitions_are_off`,
    `a_page_whose_block_writes_no_opacity_is_there_at_once_while_page_transitions_are_off`,
    `a_page_plays_its_opacity_lines_alone_while_page_transitions_are_off`
    (`examples/notes`).
- <span style='color:red'>TODO</span> **PT31: the OS's switch on macOS,
  Linux and iOS.** `DeviceFacts::os_motion` answers `OsMotion::Full`
  there, so `OsPreferred` plays. macOS:
  `NSWorkspace.accessibilityDisplayShouldReduceMotion`; iOS:
  `UIAccessibility.isReduceMotionEnabled`; Linux: GNOME's
  `org.gnome.desktop.interface enable-animations`. USER SEES: a person
  who asked macOS for less motion still gets every anim in a program that
  follows the device. Check: a run on each OS.

- <span style='color:lightgreen'>DONE</span> **PT32: a page under two pages that
  turn shows.** 2026-12-27 (the user): "bug: turnstile page shows a page
  underneath (e.g. 1>2>3, the turnstile from 2>3 shows 1 either forward
  or backward)". Cause, read in `program.rs`: `page_covers_screen` says a
  fullscreen page hides what is under it only while it is on no way. Page
  2 is on a way while it plays `forward_exit` (`Way::IsCovered`) or
  `back_enter` (`Way::ComesBack`), so `order_drawn_pages` draws page 1.
  Only a block that moves or fades the whole page shows it (`turnstile`);
  with `each page_item` the root's background stays. Fix planned: a
  fullscreen page hides what is under it unless it is on its way in
  (`Way::ComesIn`, or waits to be). Behind the two pages the window's
  own color shows (`StartOptions::background`). USER SEES, also in
  FanRust: at Back from the languages page to the settings page, whose
  `back_enter` fades in from clear, the painting no longer shows through
  for 0.16 s; the window's color does. `Program::covers_screen` answers
  by the same rule, so the host skips its painting then. Check: a test in
  `examples/notes` with the home page, `WaitingPage` and `OverPage`.
  - SHIPPED (2026-12-27): `Program::page_covers_screen` as planned. Check:
    two lines in `a_page_waits_for_the_exit_of_the_other`
    (`examples/notes`), red with the old rule. One case keeps the old
    rule (`topmost_hiding_backdrop`): while a page drawn on the backdrop
    leaves, the page that comes back hides neither the backdrop page nor
    what a host draws under the program, so the leaving page keeps what
    it showed (two tests of `examples/backdrop` went red without it).
- <span style='color:lightgreen'>DONE</span> **PT33: the tour's `continuum`.**
  2026-12-27 (the user): "fix continuum button flight", "continuum button
  doesn't seem to show stuff". Cause: since the animation box (PT13) the
  title, a Label, flies by the box of its text and the Button by its
  whole box, as wide as the page: the title starts larger than at rest in
  the middle of the button, and the button shrinks to 15 %. Fix planned:
  a Button with `text=` and no body flies by the box of its text, as a
  Label does; its plate goes along. Read `draw.rs` (the Button arm near
  the `line_of_words` calls) for where a Button draws its text.
  - SHIPPED (2026-12-27): the Button rule (`draw::animation_box`, check
    `a_button_flies_by_the_box_of_its_text`). Pictures of the lab then
    showed two more causes, both in TurboDot:
    - The item that flies never reached the screen. A page draws its
      held and flying shared items into `PageUi::top_draws`, above every
      page, and `Program`'s list for the renderer left that list out. A
      test counted the list and was green. USER SAW: the pressed box
      gone from the moment its page left until the flight ended. Now
      listed after every page (`impl DrawLists for Program`).
    - The box that fades out flew one frame behind the one that fades
      in: the host hears of the flight in a frame after it started.
      USER SAW: two boxes where one flies. The flight out starts as far
      along as the flight in (`Runtime::page_shared_flight_starts_in`,
      a new argument of `fly_page_shared_items_out`).
    Checks: `the_pressed_picture_flies_to_the_next_page` (what reaches
    the renderer, both boxes as large as each other), and the pixels,
    `the_flying_picture_is_on_screen` (needs a GPU); each red without
    its fix. New for a test: `Program::lists_for_renderer`.
- <span style='color:lightgreen'>DONE</span> **PT34: the whole transition in a
  box.** PT19 gave a page opened in a box (`open_pages_inside=true`,
  `program/open_inside.rs`) its `forward_enter` only. For a side bar that
  stays while pages turn beside it (PT35), `open_inside` and
  `leave_inside` do what `open` and `leave` do in the window: pair the
  shared items (`pair_shared_items`), play the `forward_exit` of the page
  under (`Way::IsCovered`), let the new page wait
  (`start_enter(…, Some(under))`), and at Back let the page under wait
  for the exit. Also: `order_top_with_children` must leave out a child
  page that waits to enter; `end_ways_in` must end the slots that play
  (`Runtime::end_page_slots_now`), start and end the pages that wait, and
  drop the box's shared flights, as `end_ways_now` does for the window.
  - SHIPPED (2026-12-27): as planned (`comes_into_box`, `leave_inside`,
    `end_ways_in`). Two more that pictures and a test showed: a box
    listed every page it holds that is not asleep, so the page that
    waits stood at rest over the one that turns away
    (`list_page_with_children` leaves it out now); and back, asked
    while a page waits to enter, went to the page the box is on and the
    whole page left (`opened_page_for_back` finds the waiting page now).
    Check: `a_page_opened_in_the_stage_waits_for_the_page_under_it`
    (`examples/tour/src/transitions.rs`), red without each of the three.
- <span style='color:lightgreen'>DONE</span> **PT35: the lab.** 2026-12-27 (the
  user): "make the turnstile demo feel like the one I mentioned that we
  use for demo here … I want a side bar, examples of things and
  animations etc." The demo (`turnstile-demo.html`, not in this
  repository) has: a side bar "turnstile lab" with the list of effects,
  two switches (shuffle effects, light theme), three sliders (speed,
  stagger, depth), buttons back, replay, home, a status line and the
  keys; a window with a title bar (back, the path, the effect's name,
  replay) and a stage. The stage's pages: start (tiles: people,
  messages, me, weather, photos, calendar, settings, accent color, read
  me, long list, music, store, maps, games), app, people, person,
  messages, conversation, photos (24 pictures), photo, settings, accent
  color, long list (120 rows), read me. Its shared items: a tile's block,
  a person's avatar, a name that becomes a title, a photo.
  Plan (Claude): the tour's `transitions_page.gogo` is the lab: a side
  bar (the nine effects as a list with the picked one marked, a switch
  "shuffle effects", a switch "page transitions", buttons back and home),
  a title bar (back, the path, the effect's name) and a
  `ChildPage stage open_pages_inside=true` whose pages are opened with
  `host.nav.go`; each page of the stage names the picked block in its
  `loaded` (`host.ui.set_page_transition`). Not planned without the
  user's word, because each needs a new call in the engine: the sliders
  speed, stagger and depth, and replay. Pictures of the lab for a look by
  eye: a test with `turbodot::Gpu::new()` and
  `gpu.draw_program(&mut program).save_png(…)` into `target/pictures`,
  as `the_mark_of_a_dragged_pane_lies_over_the_pages` in
  `examples/tour/src/lib.rs` does.
  - SHIPPED (2026-12-27): `examples/tour/ui/transitions_page.gogo` (the
    bar: the nine effects, "Shuffle effects", "Page transitions", Back,
    Home; a bar on top with the path and the effect's name; the stage)
    and `examples/tour/src/transitions.rs`. The stage's pages: start
    (nine tiles), people and a person (the row's picture flies,
    `page_shared_as=avatar`), messages and a conversation (the name
    flies to the title, `name`), photos and a photo (`photo`), settings
    and accent color (a pick goes back), a long list of 120 rows, read
    me, and the page of a tile with none of its own (`tile`), in
    `ui/lab_*.gogo` and `ui/turned_page.gogo`. Looked at as pictures on
    a PC (`pictures_of_the_lab` writes `target/pictures/lab_*.png`); not
    seen in a window or on a phone. Left out of the demo's start page:
    me, weather, calendar, store. Checks: the five tests of
    `transitions.rs`.
- <span style='color:lightgreen'>DONE</span> **PT36: the build check for a label
  on one page only.** 2026-12-27 (the user): "do the PT13 build check".
  Agreed 2026-12-25: "A name that is on one page of the program only does
  not build." Where: the program's build, which sees every page
  (`crates/gogo-ui/src/lib.rs`, beside the check of widgets declared in
  two files). Concern (Claude): a page that opens another copy of itself
  (a person's page from a person's page) carries the label in one file
  and is right; to be said to the user, with a way to allow it.
  - SHIPPED (2026-12-27): `pages_source` (`crates/gogo-ui/src/lib.rs`)
    names the file and the label. Check:
    `a_label_on_one_page_of_a_program_does_not_build`. The concern is
    PT39.

- <span style='color:lightgreen'>DONE</span> **PT37: one effect for many pages.** Found while
  building the lab (PT35). `host.ui.set_page_transition` takes the
  `PageTransition` enum of the page's own module, because each file
  numbers the blocks it uses by itself. A program that picks one block
  for many pages (the lab: nine effects, twelve pages) writes the nine
  names once a page: the tour's `block_of!` macro. USER SEES (the person
  who writes the program): nine lines of `Effect::Feather =>
  Block::Feather` for each page, or a macro. Options: (a) leave it, a lab
  is a rare program; (b) `host.ui.set_page_transition_named("feather")`,
  read while the program runs, a wrong name found late; (c) the build
  writes one enum for a file of blocks (`ui::turnstile::PageTransition`)
  that every page using the file takes. Claude's pick: (c), the name is
  checked at build and written once.
  - 2026-12-27 (the user): "Explain with examples". Today, for a people
    page and a person page that both use `turnstile.gogo`:
    `host.ui.set_page_transition(ui::people_page::PageTransition::Feather)`
    on one and `ui::person_page::PageTransition::Feather` on the other.
    A program that keeps its pick in one value (`app.effect`) writes,
    for each page, `match app.effect { Effect::Feather =>
    ui::people_page::PageTransition::Feather, … }`. With (b):
    `host.ui.set_page_transition_named("feather")` on every page; the
    word "fether" builds and fails when the page opens. With (c):
    `host.ui.set_page_transition(ui::turnstile::PageTransition::Feather)`
    on every page that uses the file, so `app.effect` is that enum and
    each page writes `host.ui.set_page_transition(app.effect)`. A page
    that does not use the file stops a debug build with a line that
    names the page and the block. A block written in the page's own
    file keeps the page's own enum.
  - 2026-12-27 (the user): "Do c."
  - SHIPPED (2026-12-27): (c).
    - The build writes `enum PageTransition` once for each file that
      writes blocks and is no page, in a module named as the file:
      `ui/turnstile.gogo` is `ui::turnstile`, `styles/sliding_page.gogo`
      is `ui::styles_sliding_page`. A page's own blocks stay in the
      page's module. A file whose module name is a page's does not
      build.
    - A variant carries the block's name (`PageTransitionName::name`),
      and `Runtime::set_page_transition(&page, variant)` finds the
      block on the page by it. A debug build stops at a block the
      page's file does not see; a release build keeps the block the
      page had. `"feather"` as text is taken too, for a tool that reads
      names while it runs.
    - The tour's lab: one `block_of(effect)` for its twelve pages, the
      macro is deleted.
    Checks: `a_file_of_blocks_gets_one_enum_for_the_pages_that_use_it`,
    `code_picks_the_block_a_page_plays`,
    `a_block_the_page_does_not_see_stops_a_debug_build`.
    Cost: the compile of a page that sees a block of a file it uses
    keeps that file's name, three allocations more
    (`compile_controls_page` 3207 to 3210 in `perf/expected_counts.txt`).
- <span style='color:lightgreen'>DONE</span> **PT38: a box of pages does not cut its turning
  pages.** Found in the lab's pictures. A box that turns in 3D is drawn
  past the sides of its page. The window cuts a page that covers it; a
  `ChildPage` box cuts nothing, so a title that turns was drawn over the
  lab's bar on top. The lab writes its bars after the box, each with a
  background (COOKBOOK says how). USER SEES, without that: letters of a
  turning page over what is beside the box. Options: (a) leave it to the
  file, as now; (b) `clip_contents=true` on the `ChildPage` line cuts the
  box's pages at its sides, a menu of such a page too; (c) the box cuts
  its pages only while one of them plays a slot. Claude's pick: (b), the
  word exists and says what it does.
  - 2026-12-27 (the user): "Fix".
  - SHIPPED (2026-12-27): (b). Three parts:
    - gogo: `clip_contents=` is legal on a `ChildPage` line (it was
      refused, G2002).
    - TurboDot: each list of a page in such a box, and what the page
      draws above every page, is handed to the renderer between
      `ClipPush(box)` and `ClipPop` (`Program::box_cut_of`).
    - gogo-wgpu: the clips a list opens with frame the list and stay
      straight on the screen while a box of the list turns
      (`DrawLists`). Until now every clip in force turned with the box
      (the edge of a list must), so the cut around a page turned with
      its title and cut nothing: the list was cut and the picture was
      not. The screen of a page laid out at a size of its own is such a
      frame too.
    The lab's bars are plain boxes beside the stage again. Checks:
    `the_stage_cuts_a_page_that_turns` (the lists) and, on pixels,
    `a_turned_title_stays_under_the_bar_on_top` (needs a GPU); each red
    without its part.
- <span style='color:deepskyblue'>DECIDED</span> **PT39: a page that opens another copy of itself.**
  PT36's check counts the pages that carry a label. A person's page that
  opens another person's page, with the photo flying, carries the label
  in one file: it does not build. USER SEES: the build's line "is on
  this page only", with no way on. Options: (a) leave it until a program
  needs it; (b) a top-of-file line beside `allow untranslated`, such as
  `allow page_shared_on_one_page`. Claude's pick: (a), with (b) the day
  it is needed.
  - DECIDED 2026-12-27 (the user): "Ok": (a).
- <span style='color:orange'>LATER</span> **PT40: the item that flies is
  darker halfway.** One box fades in as the other fades out, and two
  half-clear boxes do not add up to a solid one: at the middle of the
  flight the item shows about three quarters of its color. Seen as
  pixels: Clara's green `96 169 23` reads `78 135 24`
  (`the_flying_picture_is_on_screen`). A fix would keep one of the two
  solid for the whole flight.
- <span style='color:lightgreen'>DONE</span> **PT41: the lab's sliders and replay.** The demo has
  sliders for speed, stagger and depth, and a replay button. None is
  built: a block's `duration=`, `stagger_by=` and the camera's distance
  are read from the file, and no call plays a page's transition again
  in place. Each would be a new call of the engine that only a lab
  needs. Claude's pick: leave them out.
  - 2026-12-27 (the user): "Lets design it". PROPOSED (Claude), four
    parts, of which one is new in the engine and one in the language:
    - **Speed, for the whole program.** `MotionSetting` gets a fourth
      value: `MotionSetting::AtSpeed(0.5)` plays at half speed, `On` is
      `AtSpeed(1.0)`. For page transitions it scales the slot's whole
      clock: each `duration=`, `offset=`, `stagger_by=` and the flight.
      For the other anims, each anim's clock, as `speed=` on an anim's
      line does. The lab's bar gets a slider, 0.1 to 2. Not only a
      lab's: slow motion is how a transition is tuned by eye, and a
      settings page may offer "faster animations". Android's "Animator
      duration scale" is such a number: `OsPreferred` could follow it
      later (PT31). Other shape: a field
      `MotionSettings::page_transition_speed`; then `OsPreferred` and a
      speed can be had together.
    - **Depth: a word of the block.** The camera of a turn is fixed
      today: 57 degrees of view, Windows Phone's (`SWING_FOV_DEG`).
      PROPOSED: `field_of_view=57` on the `page_transition` line, in
      degrees: a smaller number is a camera farther away and a flatter
      turn. No slider in the lab: see the next part.
    - **Stagger: no slider.** It is `stagger_by=` in the file. The tour
      follows its `ui/` files while its window is open (hot reload): a
      person changes the number in `turnstile.gogo`, saves, and plays
      the move again. The same goes for `field_of_view=`. Not tried yet
      on a block's number.
    - **Replay: the lab's own code.** A "Replay" button: the page on top
      goes back and opens again in one step. The first move ends at
      once, as when a person goes on while pages move, and the open
      plays. Each page of the stage says how to open it again. No new
      call of the engine. A Back cannot be played again: its page is
      freed.
  - 2026-12-27 (the user): "Go with your suggestions", and "I want the
    stagger and depth sliders, some folks will not see the gogo file".
  - SHIPPED (2026-12-27):
    - **Speed**: `MotionSetting::AtSpeed(0.5)`. A page's slots and the
      flight of a shared item run on a clock of their own, every other
      anim on another, each times its setting's speed
      (`Runtime::tick`). A speed of zero or less is `Off`. It plays
      whatever the OS asks.
    - **Depth**: `field_of_view=` on the block's line, degrees from 1
      to 170, 57 without it (`PageTransition::field_of_view_deg`,
      G4009 outside).
    - **The sliders' road**: a slider cannot write a file's number, so
      the engine takes two numbers on top of every block's:
      `PageTransitionTuning { stagger_scale, field_of_view_deg }`,
      `host.nav.set_page_transition_tuning(…)`,
      `Program::set_page_transition_tuning`. The scale stretches
      `stagger_by=` and `stagger_max_total=`; the view takes the place
      of each block's `field_of_view=`. For the whole program, as the
      motion settings are. Claude's choice of road, not asked: the
      other one was a call that rewrites a block's numbers on each
      page.
    - **The lab**: a bar on top of the stage with "Speed" (0.1 to 2),
      "Stagger" (0 to 3) and "Field of view" (20 to 120 degrees), and
      "Replay", which is disabled on the start page. The depth slider
      is in degrees, the file's word, not in page widths as the demo's.
    Checks: `at_speed_plays_the_slots_slower_and_other_anims_as_written`,
    `field_of_view_sets_the_camera_of_a_blocks_turns`,
    `a_tools_tuning_goes_on_top_of_the_blocks_numbers`, and in the tour
    `the_speed_slider_plays_every_effect_slower`,
    `the_stagger_slider_starts_every_item_at_once`,
    `the_field_of_view_slider_moves_the_camera`,
    `replay_opens_the_page_on_top_again`; each red with its line
    broken. Looked at as pictures (`target/pictures/lab_tuned_*.png`,
    `lab_replay_*.png`), not in a window.
- <span style='color:lightgreen'>DONE</span> **PT42: four effects of the demo are not built.**
  The demo has thirteen effects, `turnstile.gogo` nine. PT7 planned
  `blinds` and `louvers` after PT12 and left `burst` and `revolve` out.
  USER SEES: no `burst`, `revolve`, `blinds` or `louvers` in the lab's
  list.
  - 2026-12-27 (the user): "Also did you implement all turnstile
    options from the html? I don't see the burst".
  - What each needs that the language lacks, PROPOSED (Claude), not
    ruled on:
    - PT42.1 `translate.z`: a box moves toward the person (a positive
      number, in epx) or away, under the page's camera: nearer is
      larger and further from the camera's middle. `burst` blows its
      items 300 toward the person; `revolve` pulls both pages back
      halfway. New in the draw list (`TurnPush` gets a depth) and in
      the renderer.
    - PT42.2 for `burst`, a direction away from the press: each item
      moves along the line from where the person pressed to its own
      middle, and tips away from the press. PROPOSED words, beside
      `order=from_tap`: `translate.from_tap to=150` and
      `rotate.from_tap to=20`. With no press: from the page's middle.
    - PT42.3 for `revolve`, a hinge behind the page: the two pages are
      faces of a cube, which turns about its middle, half a page's
      width behind the screen. PROPOSED: a third number of
      `pivot_page=`, `pivot_page=0.5x0.5x0.5`, in page widths behind
      the page. Both pages move at once, which the slots do today
      without `wait_for_completion=true`.
    - PT42.4 a box that darkens as it turns away (the demo's `b`), in
      `revolve` and in most of the nine built effects, which leave it
      out today. PROPOSED: `brightness from=1, to=0.3` as a step. One
      piece of work with PT40.
    - `blinds` and `louvers` cut a page into strips: PT12, LATER by
      the user's word ("plan the texture way").
    Claude's pick of order: PT42.1 and PT42.2 first (`burst`), then
    PT42.3 (`revolve`), PT42.4 with PT40, the strips last.
  - 2026-12-27 (the user): "Build all mentioned above. If any potential
    generalization in gogo that helps with other stuff (how were things
    built in the html?) stop and discuss first". Stopped: the demo is
    built on four general pieces, PT43 to PT46, and each of PT42.1 to
    PT42.4 is a special case of one. Nothing of PT42 is built.
  - SHIPPED (2026-12-27): `burst` and `revolve` are in
    `examples/tour/ui/turnstile.gogo`, with a tab each in the lab.
    `burst`: `each page_item as $item`, `translate.z`, and steps that
    read `$item.direction_from_tap`. `revolve`: `pivot_page=0.5x0.5,
    pivot_depth=0.5, back_side=hidden`, `brightness`, no exit waits.
    Checks: `revolve_turns_both_pages_at_once_about_a_point_behind_them`,
    `burst_blows_the_items_away_and_brings_the_next_ones_from_far`
    (the tour); pictures `target/pictures/lab_burst_*.png` and
    `lab_revolve_*.png` looked at. Not seen in a window by a person.
    `ripple` still starts its items by their place in the order from
    the press, not by the distance: the cookbook has the line for a
    true wave (`offset=0.0004 * $item.distance_from_tap`).
  - 2026-12-27 (the user): "switch ripple". SHIPPED: `ripple` has no
    `order=` and no `stagger_by=`: each step says
    `offset=0.0006 * $item.distance_from_tap`, so an item starts later
    the further its middle is from the press. 0.0006 s for each epx
    comes to the demo's spread on the lab's stage (about 0.25 s to
    the far corner). Check:
    `ripple_starts_each_item_by_its_distance_from_the_press` (the
    tour), seen red with the offsets by `$item.index`. Not seen in a
    window by a person.
    Two things a person can see, ruled on 2026-12-27 (the user: "go
    with your picks for PT11 and both rulings, build all", "Pressed
    item leaving last - yes"):
    - The lab's "Stagger" slider and a block's `stagger_max_total=`
      do not reach an `offset=` that is a calculation. At "Stagger
      0.0x" the items of `ripple` still start as a wave, and in a
      window 2000 epx wide the far item waits 1.2 s. The demo scales
      its wave so the far item waits no longer than the cap, 0.48 s.
      PROPOSED (Claude): the slider and `stagger_max_total=` apply to
      how much later than the earliest item a calculated `offset=`
      starts an item.
      - SHIPPED (2026-12-27): as proposed. The earliest item keeps
        its start; the others keep their shares of the spread.
        `ripple` and `burst` say `stagger_max_total=0.48`.
    - <span style='color:lightgreen'>DONE</span> PT42.5: in the demo the
      pressed item of `ripple` leaves last (`heroLast`). Ours leaves
      first, before and after this change: it is the nearest.
      - SHIPPED (2026-12-27): `pressed_item=last` on a block's line
        (`in_order` without it). The pressed item is the smallest
        item under the press. It starts after the last of the others
        by twice the block's `stagger_by=`, 0.06 s at least, in the
        two exit slots. `ripple` and `continuum` say it.
  - SHIPPED (2026-12-27): `blinds` (`each page_strip columns=8`) and
    `louvers` (`rows=6`) are in `turnstile.gogo`, with a tab each in
    the lab: thirteen effects, as the demo has. No exit of the two
    waits, and the enter's line starts 0.28 s later, so a strip of the
    page that comes starts as its twin of the page that goes is
    edge-on. Checks: `the_strip_effects_end_without_a_renderer`,
    `blinds_shows_a_page_as_strips_of_its_picture` (the tour, the
    second with a GPU); pictures `target/pictures/lab_blinds_*.png`
    and `lab_louvers_*.png` looked at. Not seen in a window by a
    person.
  - The lab's bar on the left holds thirteen tabs now: "Back" and
    "Home" moved to the bar above the stage, and the text under the
    title is one sentence, so the bar fits a window 600 high.
- <span style='color:lightgreen'>DONE</span> **PT43: a step's number that depends on its item.**
  How the demo is built: an effect is two functions, one for a page that
  leaves and one for a page that comes. Each is called once for each
  item and returns that item's hinge, its poses and its timing, worked
  out from the item's box, its place in the order, where the person
  pressed and the direction. `zipper` reads the item's place (even or
  odd), `burst` the line from the press to the item, `ripple`, `tiles`
  and `burst` make an item's delay from its distance, not from its
  place. The demo's tilt of a pressed tile is the same kind of number,
  from where the pointer is in the box. gogo has one word for each such
  function so far: `every_other_item=mirrored`, `pivot_page=`,
  `pivot_item=`, the seven words of `order=`; PT42.2 would add
  `translate.from_tap` and `rotate.from_tap`. USER SEES (the person who
  writes an effect): an effect whose number depends on the item can be
  written only once gogo gets a word for it.
  PROPOSED (Claude), not ruled on:
  - (a) a word for each case, as PT42.2. Small. The next effect needs
    the next word.
  - (b) the item's facts as numbers, and arithmetic in a step's numbers
    inside `each`: `translate.x to=150 * item.from_tap.x`,
    `rotate to=6 * item.index`, `delay=0.0004 * item.from_tap.distance`.
    Facts: `item.index`, `item.count`, `item.from_tap.x`, `.y`,
    `.distance`, `item.x`, `item.y` (its middle, as a share of the
    page), `item.random`. Worked out once for each item when the anim
    starts: no cost a frame. Opens "expressions", which `gogo-spec.md`
    lists as out of scope for v1; the lexer keeps `-` free for it.
    Scope fork: in an anim's steps only, or wherever a number goes
    (`$spacing * 2`).
  - What (b) helps besides `burst`: a true wave (delay by distance; our
    `ripple` staggers by rank today), a fan of cards, a scatter, any
    `each` of an anim, not only a page's. With a fact for where the
    press is in a box, the Windows Phone tilt of a pressed tile.
  - Claude's pick: (b), in an anim's steps only at first, with a parser
    that takes any number expression so `$spacing * 2` is the same work
    later.
  - 2026-12-27 (the user): "For color/0.5 which we use for opacity
    today - does it work wjth expressions?" Found: `/0.5` is part of a
    color's spelling, read by the lexer after a word, a hex color or a
    `$ref`, where it touches the value and a digit follows; only a
    written number from 0 to 1 (`$accent/$fade` does not build). It is
    no division. An expression's division would be spelled the same:
    `item.index/2` reads today as an opacity of 2 (G0007). PROPOSED
    (Claude), not ruled on: (1) `/` with a space on each side divides,
    `/` that touches stays the color's alpha, as a dot that touches is
    a path and a dot after a space is a style; (2) no division, write
    `* 0.5`; (3) one `/` whose meaning the left side's type decides.
    Claude's pick: (1), and the build's line for `item.index/2` names
    `item.index / 2`. A color's alpha stays a written number.
  - 2026-12-27 (the user): "Hmm. Adding spaces just for that sound
    weird. Other options assuming anything goes? Redesign breaking
    changes ok etc". (1) is dropped. Counted: the alpha suffix is
    written about 10 times in this repository's `.gogo` files and about
    11 times in the one program that pins it, so a new spelling for it
    is a small change. PROPOSED (Claude), not ruled on:
    - (4) `/` always divides, and a color's alpha is a call, as
      `round()` and `fill()` are: `alpha($accent, 0.3)`. Each mark has
      one meaning. The alpha takes an expression for free. The old
      spelling is refused with a line that names the new one.
    - (5) `/` divides, and an alpha is written in percent:
      `black/50%`. Short, as CSS writes it. `/` still has two meanings,
      told apart by the `%`, and `opacity=0.5` beside `/50%` is two
      units for one thing.
    - (6) expressions are fenced: `to=(150 * item.from_tap.x / 2)`.
      Inside the parentheses `/` divides; outside, `black/0.5` stays.
      Nothing breaks. Every expression carries its parentheses, and the
      fence keeps the other value spellings (`220x110`, `"text"/key`,
      `-4`) out of an expression's way.
    - Claude's pick: (4). Expressions will be written far more often
      than an alpha, so the alpha takes the longer spelling.
  - 2026-12-27 (the user): "What about the other gogo spellings?"
    Each value spelling of `lexer.rs` checked against a bare expression
    (`+ - * /`, parentheses, with (4)):
    - no clash: `"text"/key` (after a string only), `white@0.24`
      (after a color, in `stops=` only), `220x110` (an `x` that touches
      a number; multiplying is `*`), `animals[12]`, `$min..$max`,
      `.Style` (a dot after a space), `->`, `36epx`, calls
      (`round(n, step)`), lists. A name never holds `-`, so `a-b` is a
      subtraction, which CSS cannot say.
    - `-4`: the lexer reads a `-` that touches a digit as part of the
      number, so `$a -1` and `$a-1` come as a value and then `-1`. The
      parser reads a negative number after a value as a subtraction.
      Nothing for the writer to know.
    - `50%`: a `%` that touches a number is a percent. A remainder
      written `%` would clash as `/` did (`10%3`). PROPOSED: no `%`
      operator; "every second item" is a fact or a call (`mod(a, 2)`).
    - `//` starts a comment, so no operator can be spelled `//`, and
      `$w //2` ends at `$w`.
    - the facts' own spelling: a bare word in a step is a keyword
      today (`from=current`, `easing=expo_out`), and what is looked up
      is a `$` ref. A `repeat`'s row is `$item` already
      (`repeat rows by $item.file`, or a name of its own after `as`).
      PROPOSED: the facts are `$item.index`, `$item.from_tap.x`: `$item`
      is the one a `repeat` or an `each` is at. The two never meet: an
      `each` is in an `anim` or a `page_transition`, outside every
      `repeat`. Other names: `$each.index`.
  - 2026-12-27 (the user): "For $item for burst - it's not clear where
    the variable comes from". PROPOSED (Claude), not ruled on:
    - (a) the `each` line names it, with the clause a `repeat` line
      has: `each page_item as $item { translate.x to=150 *
      $item.from_tap.x }`. Required in an `each` whose steps read a
      fact: no name that no line wrote. The writer picks the name
      (`as $tile`).
    - (b) the name is the word of the `each` line:
      `$page_item.from_tap.x`. Nothing to declare; long; an
      `each .MenuItem` has no such word.
    - (c) `$each.from_tap.x`, named as the block's keyword.
    - Claude's pick: (a). A `repeat` line's `as` is optional today
      (`$item` when not written, 31 of 39 `repeat` lines here): left
      as it is unless the user wants the same rule there.
  - 2026-12-27 (the user): "Also what is from_tap?" The name does not
    say it. It is the direction from where the person pressed to the
    item's middle, as two shares that make a length of 1. Press at
    100, 300 and an item's middle at 400, 700: the line between them
    is 300 across and 400 down, 500 long, so x is 0.6 and y is 0.8, and
    `translate.x to=150 * 0.6` with `translate.y to=150 * 0.8` moves
    the item 150 straight away from the press. With no press (Back, or
    code opened the page): from the page's middle. PROPOSED names that
    say it: `$item.direction_from_tap.x`, `.y`, and
    `$item.distance_from_tap` (500 here, in epx).
  - DECIDED 2026-12-27 (the user): "go with as $item and
    direction_from_tap, build all,also alpha()": (b) with `as $item`
    on the `each` line, the names `direction_from_tap` and
    `distance_from_tap`, `/` for division, and `alpha(color, 0..1)` in
    place of `color/0.5`. PT44, PT45 and PT46 are to be built as
    proposed.
  - SHIPPED (2026-12-27):
    - **`/` divides.** `+`, `-`, `*`, `/` and parentheses make a
      calculation; `*` and `/` first, then left to right. A `-` that
      touches a number after a value subtracts. `min-width` is still an
      error that names `min_width`.
    - **`alpha(black, 0.5)`** in place of `black/0.5`, with a stop's
      place after its `)`. The old spelling is refused with a line that
      names the call (G0007). 131 places rewritten here: `.gogo` files,
      tests and docs.
    - **Where a calculation is read**: a line of an anim that moves a
      box, in `from=`, `to=` and `offset=`. Anywhere else it is refused
      (G0091). It takes written numbers, `$` values that hold a number
      (a theme's is read at the build), and the item's numbers.
    - **`each page_item as $item`**, and `each .Style as $card` in an
      anim. The item's numbers: `index`, `count`,
      `direction_from_tap.x`, `direction_from_tap.y`,
      `distance_from_tap`, `x`, `y`, `random`. For the items of a page
      they are worked out once for each item when the slot starts; an
      `each` of an anim knows `index` and `count` at the build
      (G4012 for the others).
    - A calculated `offset=` starts each item at its own time: a wave by
      distance. No `then` follows such a step.
    - Not built: a calculation outside an anim's step (`width=$w * 2`),
      a remainder sign, an alpha that is a calculation of an item's
      numbers, a fact for where the press is in a box (the tilt of a
      pressed tile).
    Checks, in `crates/gogo-ui/tests/page_transition.rs`:
    `a_steps_number_is_worked_out_for_each_item`,
    `an_item_knows_its_direction_and_distance_from_the_press`,
    `an_offset_from_the_distance_starts_the_items_as_a_wave`,
    `an_item_knows_its_place_on_the_page_and_a_number_of_its_own`,
    `a_calculation_comes_to_what_the_signs_say`,
    `an_each_of_an_anim_knows_its_wearers_place`,
    `a_calculation_is_refused_where_it_cannot_be_worked_out`; for the
    alpha, `opacity_suffix_out_of_range_is_refused` and
    `a_line_says_its_colors`.
- <span style='color:lightgreen'>DONE</span> **PT44: 3D for every box.** How the demo is built:
  every item has one pose of nine numbers (three turns, three moves, the
  camera's distance, a scale, a brightness) and a hinge with a depth,
  under one camera. gogo has `rotate.x` and `rotate.y` for any box, no
  move toward the person, no hinge depth, and one camera for many boxes
  only for the items of a page in a transition. USER SEES: no `burst`,
  no `revolve`; outside a page transition, a row of cards that turn
  each look like a separate door.
  PROPOSED (Claude), not ruled on:
  - `translate.z` as a channel of every box (an anim, a `when` state,
    a property), not a word of `page_transition`.
  - a third number of `pivot=` and of `pivot_page=`: the hinge's depth
    behind the box, in widths of the box.
  - LATER, when a program needs it: a box whose children share its
    camera (`field_of_view=` on that box), for a carousel or a grid of
    cards that flip; and a word for a box turned past 90 degrees (drawn
    from behind, or not drawn).
  - Claude's pick: the first two now, for every box.
  - DECIDED 2026-12-27 (the user): "go with as $item and
    direction_from_tap, build all,also alpha()".
  - SHIPPED (2026-12-27): `translate.z` is a word of an anim's step for
    every box, in epx toward the person, and a step of a slot and of
    `each page_item`. `pivot_depth=` on a `page_transition` line is how
    far behind the page the hinge is, in widths of the page, 0 to 10.
    The renderer is as it was: a box `T` nearer a camera `focal` away
    is the same picture as the box `focal / (focal - T)` times as large
    about the camera's point, and a hinge behind the box is a hinge on
    it with the box moved aside and away (`draw::seen_in_depth`).
    Checks: `an_item_nearer_the_camera_is_larger_and_further_from_the_pages_center`,
    `pivot_depth_turns_a_page_as_a_face_of_a_cube`,
    `translate_z_outside_a_page_transition_and_the_words_of_pivot_depth`
    (gogo-ui), and in pixels `an_item_brought_nearer_covers_more_of_the_page`,
    `a_page_with_pivot_depth_turns_as_a_face_of_a_cube` (gogo-wgpu).
    Each seen red with the code broken in place.
  - SHIPPED (2026-12-27), found in the lab's pictures of `revolve`:
    past about 65 degrees a camera in front of a cube sees a side face
    from behind, and the page that leaves was drawn mirrored over the
    one that comes. `back_side=hidden` on a `page_transition` line
    draws no item the camera sees from behind; `shown` with no word,
    as before. Check: `back_side_hidden_draws_no_page_seen_from_behind`.
    For a box outside a page transition there is no such word yet.
  - Not as proposed, Claude's choices for the user to veto:
    `pivot_depth=` is a word of its own, not a third number of
    `pivot_page=`: `0.5x0.5x0.5` reads as a size, and the third number
    has another unit than the first two. `translate.z` is a word of an
    anim only, as `rotate.x` and `rotate.y` are: no property, no `when`
    state. A hinge depth for a box outside a page transition is not
    built: no effect asks for it yet.
- <span style='color:lightgreen'>DONE</span> **PT45: brightness for every box.** How the demo is
  built: a pose's brightness, which CSS applies to all the box draws.
  gogo has `opacity=` for a whole box and nothing that darkens one;
  `tint` and `modulate` are refused with a line that names `opacity=`
  and `color=`. USER SEES: a page that turns away does not darken (the
  nine built effects leave that out); a pressed or disabled look is
  written color by color.
  PROPOSED (Claude), not ruled on: `brightness=`, 0 (black) to 1 (as
  drawn), a property, a `when` state's and an anim's channel of every
  box, applied to all it draws as `opacity=` is. One piece of work with
  PT40. Other shape: `tint=<color>`, which multiplies by a color; it
  was decided against once.
  - SHIPPED (2026-12-27): `brightness=`, 0 to 1, a property of every
    box (`prop::BRIGHTNESS` for code), a `when` state, a `transition`
    and an anim's word, in a slot and in `each page_item` too. The walk
    darkens the commands of the box and of the boxes in it once they
    are in the list (`Draw::darken`), so two darkened boxes multiply.
    Checks: the five of `crates/gogo-ui/tests/brightness.rs`, each seen
    red with the code broken in place.
  - LATER, PT45.1: a `Surface` keeps its colors, and so do the shapes
    of an SVG that do not take the Image's `color=`. USER SEES: a
    drawing or such a picture in a darkened box stays light.
  - PT40 (the flying item darker half way) is not built with it.
- <span style='color:lightgreen'>DONE</span> **PT46: a box drawn once into a picture.** How the demo
  is built: for `blinds` and `louvers` it copies the whole page once for
  each strip and cuts each copy to its strip: the page is drawn 6 to 14
  times a frame. The user ruled the texture way (PT12). The general
  piece under it: a box is drawn once into a picture, and the picture
  is shown in its place, whole or in pieces. The renderer has
  `render_to_texture` for tiles already. USER SEES: no `blinds`, no
  `louvers`; a `Surface draw=gpu` in a turning item is not drawn turned
  (PT11).
  PROPOSED (Claude), not ruled on: build the piece in the renderer for
  any box, and give it two uses now: `each page_strip columns=8 { … }`
  (or `rows=`) in a slot, and PT11. Later uses of the same piece: a
  blur behind a dialog, a page shown small in a list of pages, a box
  that is costly to draw and seldom changes.
  - DECIDED 2026-12-27 (the user): "go with as $item and
    direction_from_tap, build all,also alpha()".
  - SHIPPED (2026-12-27): `each page_strip columns=8 { … }` or
    `rows=6`, in a slot, in the place of `each page_item`: a whole
    number from 2 to 32, one of the two words (G4010). The runtime
    keeps a motion for each strip (`StripPlay`) and plays the slot's
    steps on them with the player of `each page_item`, so `order=`,
    `stagger_by=`, `as $strip` and the calculations work as for items.
    The host makes the picture: `Runtime::page_strips_want_picture`,
    `set_page_strip_picture(key, size)`, `page_strip_draws(page, out)`
    (true: draw `out` in the page's place), `has_page_strips`,
    `forget_page_strip_picture`. TurboDot draws the page once into a
    texture before the frame is drawn and lets it go when the page's
    slots rest (`PageUi::strip_draws`, `is_drawn_as_strips`). The
    renderer has no new command: a strip is a `Draw::Image` with its
    part of the picture as the `window`.
    Checks: `each_page_strip_shows_the_page_as_strips_of_its_picture`,
    `page_strips_in_rows_end_with_the_page_as_it_is`,
    `a_page_whose_strips_are_all_hidden_is_still_drawn_as_strips`,
    `page_strips_with_transitions_off_and_their_words` (gogo-ui), and
    the two of PT42 in the tour.
  - Found in the lab's pictures and fixed: a page whose strips were
    all still hidden (the page that comes, before its strips are due)
    was drawn whole over the page that turned away.
  - Limits, each a thing a person can see:
    - Nothing on the page changes in the picture while the slot plays
      (a caret, a spinner, a video).
    - What a child page or a `Surface draw=gpu` draws is not in the
      picture: the strips show the page without it.
    - The picture's colors are right for a page with a solid
      background. A page with none shows darker edges where it is half
      clear: the texture holds colors multiplied by alpha, and a
      picture is read as not multiplied.
    - With page transitions off the page is drawn as it is: a strip
      has no fade of its own.
    - A step's 2D `rotate` is not read for a strip.
  - <span style='color:orange'>LATER</span> PT46.1: the same piece for any box (a blur behind a
    dialog, a page shown small). No program asks for it yet.
  - PT11 is its own item and is not built: it needs a
    `Surface draw=gpu` drawn into a texture of the picture's format,
    and the pipelines a page makes for its Surface are made for the
    screen's format: a change to what a page's own drawing code is
    handed, to be designed with the user.
  - Claude's choices for the user to veto: the words `columns=` and
    `rows=` (a Grid's `cols=` is a list of widths, another thing); the
    count is written, not worked out from the page's width as the demo
    does; `each page_strip` takes the place of `each page_item` in a
    slot, not both.

- <span style='color:lightgreen'>DONE</span> **PT47: the other order on Back.**
  The demo plays `blinds`, `louvers` and `tiles` last strip first on
  Back: what came in from the left goes out to the left. A block has
  one `order=`, for its four slots.
  USER SEES, if left: on Back the strips turn from the same side as on
  the way forward, so Back does not look like the way forward undone.
  - 2026-12-27 (the user): "Design opposite order on back".
  - PROPOSED (Claude), not ruled on:
    - (A) `order_on_back=reversed` on the block's line (`same` without
      it): `back_exit` and `back_enter` take the items, or the strips,
      in the block's `order=` from its other end. One word, beside
      `order=` in the list an editor offers. `order=random` stays
      random; `from_tap` reversed is the farthest first;
      `pressed_item=last` still holds.
    - (B) `order=` on a slot's `each` line
      (`each page_strip columns=8, order=right_left`): any slot, any
      order. It needs the missing opposites as words (`right_left`,
      and one each for `diagonal` and `from_tap`), and a reader has to
      compare four lines to see that Back is the other way.
    - (C) Nothing new: Back's slots write
      `offset=0.04 * ($item.count - 1 - $item.index)`. It builds today,
      for items and for strips, and `stagger_max_total=` caps it since
      2026-12-27. Each step of the slot carries the calculation.
    - Claude's pick: (A). It says the one thing the demo does, in one
      place, and (C) stays for a slot that wants something else.
  Check: on Back the last item in `order=` starts first.
  DESIGN, confidence medium.
  - 2026-12-27 (the user): "B sounds good, is left_right correct? or
    `forward` or something like taht? is it visual left-to-right or
    based on array order?"
  - What `order=` means today (`runtime.rs`, the sort of a block's
    items): `left_right` is by where each box's left edge is on the
    screen, ties from the top down; `top_down`, `bottom_up` and
    `diagonal` are by place too; `file` is the order the boxes are
    written in. So `left_right` is the right word, also on a page
    laid out right to left: it starts at the screen's left.
  - PROPOSED (Claude) for the opposite orders, not ruled on:
    `order=reversed(left_right)`: any order from its other end, one
    word for all seven and for those to come, as `alpha(black, 0.5)`
    wraps a color. `bottom_up` is then `reversed(top_down)` by
    another name, and `right_left` is added as the same for
    `left_right`: the two pairs a person looks for by name. The
    block's own `order=` stays, for a slot that writes none.
  - DECIDED 2026-12-27 (the user): "I like the reversed(order) -
    implement". What to build: `order=` on a slot's `each` line
    (`each page_item order=…`, `each page_strip columns=8, order=…`),
    over the block's own; `order=reversed(<order>)` for each of the
    seven, on a block's line and on an `each` line (`random` stays
    random; `from_tap` reversed is the farthest first;
    `pressed_item=last` still holds); the new word `right_left`.
    `blinds`, `louvers` and `tiles` in the tour then play Back from
    the other end, as the demo does.
  - How to build it (Claude's plan, 2026-12-27; not started):
    `PageTransition::order` and a new `PageSlotPlan::order`
    (`None`: the block's) hold an order and whether it is reversed;
    `Runtime::play_page_slot` and `play_page_strips` (runtime.rs,
    the two calls of `order_page_items`) take the slot's, and turn
    the sorted list round for a reversed one; `ItemOrder::RightLeft`
    beside `BottomUp`; `compile_page_transition` and `slot_each`
    (compile.rs) read `order=` as a word or as `reversed(<word>)`;
    the built page's code writes both (`emit.rs`, the `Debug` of
    `ItemOrder`); the words an editor offers (`completion/rows.rs`).
  - SHIPPED (2026-12-27): as planned. `page::ItemsOrder { by,
    is_reversed }` is `PageTransition::order` and
    `PageSlotPlan::order` (`None`: the block's);
    `ItemOrder::RightLeft`. A wrong `order=` on a block's line is
    G4009, on an `each` line G4010. The tour: `tiles` says
    `order=reversed(diagonal)` in its two back slots, `blinds`
    `order=right_left`, `louvers` `order=bottom_up`.
    Checks: `an_order_is_reversed_and_an_each_line_has_its_own` and
    `page_strips_take_the_order_of_their_each_line`, seen red three
    ways (no reversal; items in the block's order; strips in the
    block's order). Not seen in a window by a person.

- <span style='color:lightgreen'>DONE</span> **PT48: a pressed tile does not lean.**
  In the demo a tile leans away under the finger while it is held
  (`Turnstile.tilt`). gogo had `tap_pulse=true`, a swing about the
  left edge after a tap: FanRust's buttons use that.
  USER SEES: a pressed tile showed a lighter plate and stood flat.
  - 2026-12-27 (the user): "Build the tilt of pressed tile, I thought
    we had something like that that fanrust uses".
  - SHIPPED (2026-12-27): `press_tilt=true`, a property of every box
    that takes a press. With the demo's numbers: up to
    `1500 / width` degrees each way (1.5 at least, 10 at most), 1.5 %
    to 4.5 % smaller, a camera 2.5 widths away (500 epx at least), and
    0.18 s back when the finger lifts. It stands still when anims are
    off. The lab's tiles, rows, photos and color swatches say it.
    Check: `press_tilt_leans_under_the_finger_and_lies_back`, seen red
    with the let-go taken out. Not seen in a window by a person.

- <span style='color:lightgreen'>DONE</span> **PT49: no word for the room between letters.**
  The demo sets its lines in capitals apart (`letter-spacing: .14em`)
  and its large thin titles a little nearer.
  USER SEES: the lab's capitals stood tighter than the demo's.
  - 2026-12-27 (the user): "Text - i thought we have family with
    weights already? Add spacing". Found: gogo has no family with
    weights. `font=` names one file, and `bold=true` picks the bold of
    a file that has one.
  - SHIPPED (2026-12-27): `letter_spacing=` on a Label, in epx, also
    under zero. Layout measures with it
    (`TextMeasure::measure_spaced`), the text engine lays the letters
    out with it (`TextPx::letter_spacing`), and the draw list carries
    it right before the text (`Draw::TextLook`), for both renderers.
    The lab's `Caps`, `PageTitle` and `TileCount` styles say it.
    Limits: a Label of Markdown or with `Run`s keeps the font's own,
    and so do a Button's and an Input's text.
    Checks: `letter_spacing_widens_a_label_and_reaches_the_renderer`
    (seen red with the command not sent),
    `letter_spacing_moves_each_glyph_and_widens_the_text` (seen red
    while a short text was laid out without it); the lab's picture
    looked at.
  - 2026-12-27: GitHub's `counts` job was red at `8075db1`: a list
    page's draw list took 2.35 % more instructions, its first frame
    drawn again 2.6 %, a scroll step 1.9 %, a splitter drag step
    2.7 %. Cause: layout and the draw walk looked the word up for
    every Label. Since the commit after it, a page that writes
    `letter_spacing` nowhere reads nothing, as with `brightness`
    (`Resolved::letter_spacing`). The counts of that commit are in
    PT26's entry: about a fifth of a percent is left on that draw
    list.

- <span style='color:lightgreen'>DONE</span> **PT50: `expo` is WPF's curve, not the demo's.**
  `crates/gogo-ui/src/anim.rs` (`Curve::Expo`):
  `(e^(a t) - 1) / (e^a - 1)` with `a = 2` when `exponent=` is not
  written, as WPF's `ExponentialEase`. The demo's "exponential out" is
  `cubic-bezier(0.16, 1, 0.3, 1)`, which is the curve `1 - 2^(-10 t)`
  that CSS easing lists, Godot and Flutter call expo. That is
  `exponent=7` here (6.93 to be exact; 7 is within 0.015 of the
  bezier everywhere).
  USER SEES: `easing=expo_out` is the gentlest "out" gogo has. A tenth
  of the time in, it is 21 % of the way (`cubic_out` 27 %, the demo
  49 %); halfway in time 73 % (`cubic_out` 88 %, the demo 97 %). A
  page that turns in with it has no snap.
  - 2026-12-27 (the user): "Investigate what changes if we switch expo
    in out, I kind of prefer html".
  - What changes with 7 as the value when `exponent=` is not written:
    - gogo: one line in `anim.rs`, one value in
      `crates/gogo-ui/tests/godot_anim.rs`, the sentence about WPF's
      values in the spec and on the `easing` card.
    - Every anim, `transition` and `fly` that says `expo_*` with no
      `exponent=` gets sharper. In this repository: one test page
      (`whats_new.gogo`) and the examples on the cards and in the
      cookbook, which were written to feel like the demo.
    - `turnstile.gogo` can say `expo_out` and `expo_in` on its 24
      lines that carry the demo's two beziers.
    - FanRust says `expo_*` on 5 lines in 3 files, with timings taken
      from WPF. Each gets `exponent=2` and looks as it does today.
    - The other curves keep WPF's values. `back` differs from CSS's
      too (amplitude 1 against 1.70).
  - PROPOSED (Claude): 7. The name then means what it means
    elsewhere; WPF's is one written word away (`exponent=2`).
  Check: `expo_out` at half its time is 0.971.
  DESIGN, confidence high.
  - DECIDED 2026-12-27 (the user): "switch. Also switch FanRust".
  - SHIPPED (2026-12-27): `anim::EXPO_EXPONENT` is 7. `turnstile.gogo`
    says `expo_out` and `expo_in` on the 36 lines that carried the
    demo's two beziers, and the cookbook's turnstile recipe too.
    Check: `godot_anim.rs` holds `expo_out` at half its time to
    exponent 7 and `expo_out(2)` to WPF's value. FanRust's five lines
    take the new curve as they are (the user's word), with no
    `exponent=2`.

- <span style='color:red'>PENDING - PT51.1 to PT51.5 below</span> **PT51: a font family with weights.**
  `font=` names one file. The lab's look writes
  `font="res://../../assets/Fonts/Roboto Light.ttf"` in seven styles
  and `Roboto Medium.ttf` in two. `bold=true` takes a variable file's
  own bold, or draws the regular letters thicker
  (`crates/gogo-text/src/parley_parts.rs`, `own_bold_weight`); nothing
  picks a lighter weight, or another file of the same family.
  USER SEES: a page cannot say "this family, light". It repeats a
  file's path per weight, and a `**bold**` word in a text set in
  Roboto Regular is drawn thicker though `Roboto Bold.ttf` is there.
  - 2026-12-27 (the user): "Implement font family with weights, i
    assume font_weight will replace bold=true".
  - PROPOSED (Claude), not ruled on:
    - A family is declared once, each weight a file:

      ```
      font_family Roboto {
          light = "res://assets/Fonts/Roboto Light.ttf"
          regular = "res://assets/Fonts/Roboto Regular.ttf"
          medium = "res://assets/Fonts/Roboto Medium.ttf"
          bold = "res://assets/Fonts/Roboto Bold.ttf"
      }
      theme { font = Roboto }
      Label text="settings", font_weight=light
      ```

      A file that says `uses` of the file with the block has the
      family. `font=` takes a family's name or, as today, one file.
    - `font_weight=` on what takes `font=` (a Label, a `Run`, a style,
      `theme`, a `when`): one of `thin`, `extra_light`, `light`,
      `regular`, `medium`, `semibold`, `bold`, `extra_bold`, `black`
      (100 to 900), or a number from 1 to 1000 for a variable file.
    - Which letters: the family's file with that weight; else the
      nearest one, as CSS picks it (a lighter one first for 400 and
      under, a heavier first above). For one variable file, its axis.
      Asked 600 or more where the nearest is under 600: that file,
      drawn thicker, as `bold=true` does today.
    - `bold=true` is deleted: `font_weight=bold`. An old `bold=` is
      an error that says so. `italic=true` stays. `**bold**` in a
      Markdown text is `font_weight=bold` of the Label's family.
    - A box a `when` turns to another weight keeps the room of its
      text in each weight its `when`s can show, as it does for bold
      today.
    - Rust: `FontWeight(u16)` with the nine names as consts;
      `FontKey::styled(is_bold, is_italic)` becomes
      `FontKey::styled(FontWeight, is_italic)`; a host adds a family
      with `TextEngine::add_family_face(family, weight, bytes)`.
    - Not in it: an italic file of a family (italic stays the file's
      own slant axis, or skewed), widths (`condensed`).
  - Forks for the user: (1) the block against a variable file only,
    or files found by their own family name (nothing written, and
    which file is used is not visible in the page); (2) names and
    numbers, names only, or numbers only; (3) `bold=true` deleted or
    kept as a second way to say `font_weight=bold`.
  Check: a Label in a family with a light file measures and draws as
  the same Label with that file as its `font=`.
  DESIGN, confidence medium.
  - 2026-12-27 (the user): "looks good, except shouldn't it be
    $Roboto? aren't we introducing a variable? what about italic
    files design? 3 choices here lg". So: the block, names and
    numbers, `bold=true` deleted.
  - PROPOSED (Claude) for the two questions, not ruled on:
    - A `$` name, yes. A family is a value the author names, as
      `$accent = #E51400` is, and `font=` takes a value already (a
      path). `$` also says the name is declared in a file of the
      project, where a bare `Roboto` reads as a font of the OS, and a
      `theme` variant can then give the name another family.

      ```
      $roboto = font_family {
          light = "res://assets/Fonts/Roboto Light.ttf"
          light_italic = "res://assets/Fonts/Roboto LightItalic.ttf"
          regular = "res://assets/Fonts/Roboto Regular.ttf"
          italic = "res://assets/Fonts/Roboto Italic.ttf"
          bold = "res://assets/Fonts/Roboto Bold.ttf"
          bold_italic = "res://assets/Fonts/Roboto BoldItalic.ttf"
      }
      theme { font = $roboto }
      Label text="settings", font_weight=light, italic=true
      ```

    - Italic files: a row's name is a weight's name, or that name
      with `_italic`; `italic` alone is the regular one. With
      `italic=true` the family's italic files are searched by weight
      as the upright ones are. A family with no italic file: the
      upright file of that weight, skewed, as today. One variable
      file with a slant or italic axis: its axis, from the one row
      `regular =`. `italic=true` stays a word of its own: it is on or
      off, where a weight is one of nine.
    - A row's name is not a number: a weight between two names is
      for a variable file, which is one row.
  - DECIDED 2026-12-27 (the user): "sounds good, imlement $roboto"
    and, of the italic rows, "sounds good - imlpement". What to
    build, whole:
    - `$name = font_family { <row> = "<path>" … }` at the top of a
      file, as any `$name = value`; a `theme <variant>` may give the
      name another family. Rows: `thin`, `extra_light`, `light`,
      `regular`, `medium`, `semibold`, `bold`, `extra_bold`, `black`
      (100 to 900), each also with `_italic`, and `italic` (regular,
      italic). Any other row name is an error that lists them.
    - `font=` takes `$name` (a family), or one file's path as today.
    - `font_weight=` (the nine names, or a number 1 to 1000) on what
      takes `font=`: a Label, a `Run`, a style, `theme`, a `when`.
      The file with that weight, else the nearest as CSS picks it
      (lighter first at 400 and under, heavier first above). One
      variable file: its weight axis. Asked 600 or more where the
      nearest file is under 600: that file drawn thicker.
    - `italic=true` stays: the family's italic rows by weight; none:
      the upright file skewed; a variable file: its slant or italic
      axis.
    - `bold=true` is deleted. An old `bold=` is an error that names
      `font_weight=bold`. `**bold**` in a Markdown text is
      `font_weight=bold` of the Label's family.
    - A box a `when` turns to another weight keeps the room of its
      text in each weight its `when`s can show, as for bold today.
    - Rust: `FontWeight(u16)` with the nine names as consts;
      `FontKey::styled(FontWeight, is_italic)`;
      `TextEngine::add_family_face(family, weight, is_italic, bytes)`.
    - The tour's lab look, the docs (spec, REFERENCE, cookbook,
      cards, changelog) and FanRust's files that say `bold` in Rust
      (`FontKey::styled`, seven calls) move with it.
  - How to build it (Claude's plan, 2026-12-27, from reading the code;
    not started):
    - Where bold lives today: `PropKey::Bold` and `PropKey::Italic`;
      `Runtime::styled_font` (runtime.rs) reads the node's two bools;
      `Page::styled_font(font, is_bold, is_italic)` and
      `Page::font_styles` (page.rs) hold, for each font key of the
      page, the three styled keys made at build time
      (`font_style::styled_key`: `#bold`, `#italic`, `#bold-italic`)
      and the `#lines-…` keys; `Node::BOLD_ROOM` / `ITALIC_ROOM` and
      `TextFormat::can_turn_bold` keep a box's room for a `when`;
      gogo-text reads the suffix (`split_style`), `Face::bold_weight`
      (`own_bold_weight`: a variable file's weight axis) and draws a
      bold thicker where the file has none (`LetterStyle`).
    - A family resolves to one of its files in gogo-ui, so the text
      engine keeps working on file keys: `Page` gets the families
      (name, rows of weight, italic, file key), and
      `Page::styled_font(font, weight, is_italic)` picks the row,
      then adds `#bold` when 600 or more is asked and the row is
      under 600, and `#italic` when italic is asked and the row is
      upright. Each row's file is a page font (`note_font`), with its
      styled keys in `font_styles` as any file's.
    - A variable file needs the weight itself in the key: a new
      suffix `#w<number>` beside `#bold` (which stays 700), read by
      gogo-text's `split_style` into the weight a layout asks
      `fontique` for (`Face::weight_for`), held to the file's axis.
      The keys are made at build time for the weights the page's
      files write.
    - `BOLD_ROOM` becomes the set of weights a box's `when`s can show
      (a few bits or a short list on the node); the layout measures
      the widest.
    - `bold=` on a node, a `Run`, a style, `theme` and a `when`: a
      new error with the fix, the code in `docs/gogo-errors.md`.
  - SHIPPED (2026-12-27), the first stage:
    - `$name = font_family { <row> = "<file>" … }` (the parser hands
      it over as a call named `font_family` with `Named` rows;
      `Compiler::font_family`; G6012). Rows: the nine weights, each
      also with `_italic`, and `italic`. A `theme` variant may give
      the name another family.
    - `font=$name`: `Page::font_family_rows` (`FontFamilyRow`),
      `Page::font_look(font, weight, is_italic)` gives the file and
      what is left to draw (bold from 600 up over a row under 600,
      italic over an upright row), `FontWeight::nearest_of` as CSS
      picks. A host is told of each row's file (`font_files`,
      `map_fonts`, `note_file_fonts`).
    - `font_weight=`: `PropKey::FontWeight` (was `Bold`), a number;
      the nine names or 1 to 1000 (G0057); on a box, a `Run`, a
      style, a `when`, in a `theme` block and a one-line `theme`
      (handed down as `font=` is). `prop::FONT_WEIGHT` holds a
      `FontWeight`.
    - `bold=` is an unknown word whose message names
      `font_weight=bold`. Every `bold=true` of the tests, the docs
      and the example pages is `font_weight=bold`.
    - A `Run` or a style that names a family itself is drawn in the
      family's file.
    - The tour: `$roboto` in `look.gogo`, and `font_weight=light` or
      `medium` on the 19 lines that named a Roboto file.
    - Docs: the cards `font_weight` (new) and `font`, the spec,
      REFERENCE, the cookbook, the changelog, `gogo-errors.md`.
      `docs/cards/prop/bold.md` stays as a pointer to `font_weight`:
      Claude may not run `git rm`; a person may delete it.
    Checks (`crates/gogo-ui/tests/text_styles.rs`):
    `a_family_gives_the_file_for_a_weight_and_for_italic`,
    `a_family_with_no_italic_row_leans_its_upright_file`,
    `a_host_is_told_of_each_file_of_a_family`,
    `the_words_of_a_family_and_of_a_weight_are_checked`; the first
    three seen red (a family never picked, rows not noted as fonts, a
    host not told). The lab's people page looked at as a picture:
    thin letters as before. Not seen in a window by a person.
  - PT51.1 <span style='color:red'>TODO</span>: a weight other than
    bold on ONE variable font file. Today such a file gives its own
    bold from 600 up and its regular letters for every other weight.
    Plan: a `#w<number>` ending of the font key beside `#bold`, read
    by gogo-text into the weight a layout asks for.
  - PT51.2 <span style='color:red'>PENDING - a part or a style lighter than bold, PT51.2.1</span>: `**bold**` in a rich
    text, and a `Run` or a style with `font_weight=` and no `font=`
    of its own, in a Label whose font is a family: drawn in the
    Label's file, thicker, not in the family's bold file. USER SEES:
    a bold word in a text set in Roboto Regular is the regular
    letters thickened though `Roboto Bold.ttf` is in the family.
    Plan: the Label's draw hands the text engine the family's bold
    and italic files with the text (as `Draw::TextLook` hands the
    letter spacing).
    - SHIPPED (2026-12-27), for a Label's file text and for Markdown
      code writes on a Label (`set_markdown`), another way than the
      plan: when gogo builds the Label's rich text it gives each bold
      or italic format that names no font the family's file for that
      look (`Runtime::write_family_files`,
      `crates/gogo-ui/src/runtime.rs`; the Label's family, weight and
      italic: `Runtime::label_family`). Bold asks weight 700, or the
      Label's own where that is heavier. A `Run` that writes a weight
      or italic and no font takes the family's file in
      `fill_run_formats`. The text is built again when the Label's
      family, weight or italic changes (a `when`, a theme variant
      that names another family). Check:
      `a_bold_word_of_a_family_label_is_in_the_familys_bold_file`
      (`crates/gogo-ui/tests/text_styles.rs`), seen red four ways (no
      file given to a sentence's words, a `Run`'s weight not read
      against the family, no file given to Markdown from code,
      Markdown not read again for another weight). All tests: 4133
      passed, 0 failed; the tour's on a GPU 109 passed. The tour's
      text page looked at as a picture (`**Ctrl+C**` and the
      Markdown's bold words are drawn). Not seen in a window by a
      person.
    - PT51.2.1 <span style='color:red'>TODO</span>: a bold word of a
      Document's Markdown, a rich text code writes with `set_rich`,
      and a text theme part or style lighter than bold with no font
      of its own are still the Label's file (thickened where bold).
      USER SEES: in a Document set in a family, `**bold**` is the
      regular letters thickened. Plan: the text engine knows each
      family's rows (PT51.4's `TextEngine::add_family_face`) and
      picks the row itself where a format names no font
      (`RichInLabel::face_of`, `crates/gogo-text/src/lib.rs`): one
      place for every rich text, measured and drawn, and
      `write_family_files` is then deleted.
      - Landed 2027-01-02, for a Document's Markdown, another way than
        the plan: the formats a text is read with carry the family's
        files for bold, italic and both
        (`MarkdownFormats::styled_files`, made by
        `Runtime::styled_files`), and the reader gives them to the
        words once the whole text is read. So a text read on a thread
        has them too. `Page::font_look` stays the one place that picks
        a file for a weight: an engine that knew the rows would hold
        that rule a second time. Labels take the same way;
        `write_family_files` is deleted. Checks:
        `a_bold_word_of_a_family_document_is_in_the_familys_bold_file`,
        `a_document_read_on_a_thread_has_the_familys_bold_file`
        (`crates/gogo-ui/tests/text_styles.rs`), both seen red with no
        file given.
      - The user, 2027-01-02: "curious - why? don't we have single
        codepath for bolding". Proposed: one step right before the layout
        gives the files to each text that changed, whoever wrote it (a
        file, Markdown, code), in place of a call in each reader. GO. The
        user, 2027-01-02: "do it".
      - Landed 2027-01-02, in place of the way above: formats stay as
        they were written ("bold"), and each rich text carries its
        family's files beside them (`RichText::set_styled_files`).
        `Runtime::give_family_files` gives them to every text in one
        step before the layout. `RichStr::font_look` is the one way from
        a format to a font, for a measure and a draw alike.
        `MarkdownFormats::styled_files` is gone again. A Document in
        another family is laid out again, not read again. Checks:
        `a_bold_word_code_writes_is_in_the_familys_bold_file`
        (`crates/gogo-ui/tests/text_styles.rs`) and
        `a_bold_word_is_laid_out_in_the_familys_bold_file_whoever_wrote_it`
        (`crates/gogo-text/tests/rich_text.rs`), seen red: the step left
        out, the engine reading a format's own font.
      - Remaining: a text theme part or a style lighter than bold with no
        font of its own (`h1 font_weight=light`) is the text's own file: a
        format says bold or not, no weight.
  - PT51.3 <span style='color:lightgreen'>DONE</span>: a box a `when` turns
    to another weight keeps the room of its bold only within ONE
    file. With a family the box takes the room of the file it shows:
    a tab that turns from `regular` to `bold` grows.
    - Landed 2027-01-02: the layout measures the box in the file of
      each look its `when`s can turn it to, and of the one with no
      `when` on (`Resolved::fonts_of_looks`), one file or a family
      alike. Check: `a_tab_of_a_family_a_when_turns_bold_keeps_its_room`
      (`crates/gogo-ui/tests/text_styles.rs`), seen red two ways (the
      weights of the `when`s left out, the weight at rest left out).
    - Remained then, in a family: a wrapped text keeps its box, but each
      file ends its lines where its own letters do, so a word can change
      line; and a `Run` a `when` turns bold takes the bold file's room
      when it turns, so the words after it move.
      The user, 2027-01-02: "maybe acceptable? or fix? thoughts?"
      GO. The user, 2027-01-02: "fix that too".
    - SHIPPED (2027-01-02): one look decides, the heaviest its `when`s
      turn it to (`Resolved::weight_of_lines_look`), and in a family it
      is another file. A wrapped text's font key names that file as the
      one whose line ends it takes (`font_style::lines_key_in`,
      `Page::note_family_lines`); a `Run`'s format names it as the one
      whose room its words keep (`TextFormat::room_font`); the bold and
      italic words inside have that look's files too
      (`RichStr::in_lines_look`). Found on the way and mended, all with
      one font file too: a link in a text that Markdown reads (an item
      of a list) kept no room; a wrapped Label with a bold or italic
      word ended its lines as its regular look does; a font renamed by
      `Page::map_fonts` had no bold key, so a preview of a page with its
      own font showed bold text regular. Checks:
      `words_a_when_turns_bold_move_no_word_in_one_file_and_in_a_family`
      (`crates/gogo-text/tests/rich_text.rs`, 64 widths, Roboto's two
      files and Sora), seen red four ways;
      `a_wrapped_label_and_a_link_of_a_family_keep_to_its_bold_file`,
      `a_bold_text_is_bold_in_the_face_a_host_names`
      (`crates/gogo-ui/tests/text_styles.rs`).
      The format's new field made a letter typed in a megabyte of JSON on
      one line cost 2.9 % more: each of 1.2 million runs compared its whole
      format. Two texts compare their tables of formats once now, then each
      run's number (`are_same_runs`, `crates/gogo-ui/src/blocks.rs`). A
      letter in usual code still costs 0.6 % more (4,230 of 660,000
      instructions).
  - PT51.4 <span style='color:red'>TODO</span>: a family a host adds
    from code (`TextEngine::add_family_face`), and
    `FontKey::styled` taking a `FontWeight` in place of `is_bold`.
  - The user, 2027-01-02: "do we need to say "bold =" or just having a
    list of files e.g. [...] is enough ?" ANSWERED: a file does say its
    weight, but named rows stay (Claude's advice): they can be read, one
    may choose `regular = "Medium.ttf"` on purpose, a file's own number can
    be wrong (`Geologica Variable.ttf` says 100), and a page is checked
    without its font files.
  - PT51.5 <span style='color:red'>TODO</span>: Storvald's editor
    offers no row words inside `font_family { }`.
- <span style='color:lightgreen'>DONE</span> **PT52: a faded `draw=gpu` Surface costs a texture, a pass and a picture though its code draws nothing.**
  `crates/gogo-wgpu/src/ui.rs`: `prepare_pages` makes the Surface's
  picture when the Surface is faded, turned or darkened
  (`surface_picture`: a color texture and a depth texture of the
  Surface's size); `render_surface_pictures` begins a pass that clears
  both and calls the code; `render_with` draws the texture over the
  Surface's place, blended. The code is asked last, so a Surface whose
  code returns at once has paid for all three.
  USER SEES: nothing on screen. On a phone, for a Surface as large as
  the window: two textures of the window's size made in the first
  frame of each fade (4 ms more in that frame's prepare, and once a
  frame with 22 ms in `present submit`; FanRust D364), then each frame
  of the fade one more pass that clears them and one more blended
  layer over the whole window.
  - 2026-12-27 (the user): "if client has to remember to hide stuff
    for perf, looks like a bug".
  - PROPOSED (Claude), not ruled on:
    - (A) The code asks for the pass. Its function gets a
      `SurfaceTarget` in place of a begun pass, and calls
      `target.pass()` when it has something to draw. gogo makes the
      texture and begins the pass at that call; a function that
      returns without it costs nothing, and its picture is left out
      of the frame. On a Surface that is not faded `target.pass()` is
      the screen's pass, as today. One change in each program that
      draws a Surface: `pass.…` becomes `target.pass().…`.
    - (B) gogo asks first: a function `draws_surface(surface) -> bool`
      that a program may write, true when not written. A second place
      that has to agree with the drawing code.
    - (C) The page hides the Surface (`visibility=gone`) while it is
      empty. No engine change; each program has to think of it.
    - (D) Beside any of them: keep a Surface's textures until its page
      closes, so the second fade of a page makes none. About 16 MB
      held for a window-size Surface on a phone.
    - Claude's pick: (A). Not drawing is the signal; nothing to
      remember.
  Check: a faded Surface whose code does not ask for the pass makes
  no texture (`debug_surface_picture_count` is 0) and the frame looks
  as it does with no Surface.
  DESIGN, confidence medium.
  - DECIDED 2026-12-27 (the user): "go with A".
  - SHIPPED (2026-12-27): `gogo_wgpu::SurfaceTarget` (also
    `turbodot::SurfaceTarget`), with `pass()`. `Page::draw_surface_gpu`
    and the closures of `UiRenderer::render_with` and
    `render_surface_pictures` get it where they got the pass;
    `render_surface_pictures` takes the device. `prepare_pages` gives
    a faded Surface a blank slot and no texture; the first
    `target.pass()` makes the color and depth textures and begins the
    pass; a picture whose code did not ask this frame is left out of
    the frame (`Texture::is_blank`), also when the code drew the frame
    before. A Surface at rest gets the screen's pass from the same
    call.
    Check: `a_faded_gpu_surface_whose_code_draws_nothing_gets_no_texture`
    (gogo-wgpu, on a GPU), seen red twice: with the texture made
    before the code is asked, and with a picture of the frame before
    still shown.
    Not done: (D), textures kept between two fades of one page.

- <span style='color:lightgreen'>DONE</span> **PT53: a held tile stands flat on a page that came in by a `page_transition`.**
  The demo: `Turnstile.tilt` leans every `[data-tilt]` box under the
  pointer. gogo: `press_tilt=true` (PT48). The resolve gave the lean
  up to any anim that held one of its lanes
  (`crates/gogo-ui/src/runtime.rs`, the `press_tilted` loop), and a
  page's enter slot leaves each item's turn held at 0 when it ends
  (`rest_page_slots` puts the lanes back only before the next enter).
  USER SEES: in the lab a pressed tile showed a lighter plate and
  did not lean (the user, 2026-12-27: "Tap-hold on tile in the lab
  is not tilting it").
  - SHIPPED (2026-12-27): a lane held at rest is no longer an
    anim's for the lean; one a playing anim owns, or one held away
    from rest (a page under another, its items turned away), still
    is. A box that leans is not seen by the page's camera. Check:
    `a_held_tile_of_the_stage_leans`
    (`examples/tour/src/transitions.rs`), red before the fix and red
    again with the rule taken out. Not seen in a window by a person.

- <span style='color:lightgreen'>DONE</span> **PT54: the lab's bar against the demo's: effect click, replay, Shift, the second replay button.**
  The demo (`turnstile-demo.html`): a click on an effect is
  `select(name); replay()`; `replay` is `nav.refresh(null)`, the
  page on top plays the effect out and in again where it stands, on
  the start page too, never disabled; Shift held multiplies the
  speed by 0.2 for that move. The lab: a picked effect waited for
  the next open; "replay" went back and opened the page again, so
  the page under was seen leaving, and was disabled on the start
  page; no Shift.
  USER SEES (the user, 2026-12-27): "clicking an effect in html
  plays it immediately, but not in the gogo lab", "replay button is
  enabled and replays the current page, which feels nice",
  "missing: hold Shift while clicking for slow motion", "remove
  reload from top-right corner even though it's in HTML. repeats
  the replay button".
  - SHIPPED (2026-12-27): TurboDot's `Nav::replay_page_transition()`
    (the page that asks) and `Nav::replay_page_transition_inside(box)`
    (the page on top in a box): `forward_exit`, then `forward_enter`,
    of the same page (`Way::PlaysAgain`,
    `crates/turbodot/src/program.rs`); no page under shows
    meanwhile, no shared item flies. The lab: an effect click and
    "replay" call it (`replay`, `examples/tour/src/transitions.rs`),
    with "Shuffle effects" another effect first; "replay" is never
    disabled; Shift held at a press plays that move at 0.2 of the
    slider's speed (`play_picked`); the round replay button of the
    title bar is removed; a line under the buttons says "Hold Shift
    while you click to play slowly." Checks:
    `replay_plays_the_page_on_top_again_where_it_stands` (red with
    no request, and with no enter after the exit),
    `shift_held_plays_a_move_slowly` (red with Shift not read). Not
    covered by a test: the replay of a page of the window itself
    (the lab's pages are in a box). Not seen in a window by a
    person.

- <span style='color:lightgreen'>DONE</span> **PT55: with `continuum`, a start tile whose page has several boxes of the label flies nowhere.**
  The demo: the hero is the clicked element; its twin is the FIRST
  `[data-ts-hero]` of the page that opens (`turnstile-demo.html`,
  `go`). So the people tile flies to the first person's picture, the
  messages tile to the first thread's name, the photos tile to the
  first photo, an app's tile to that page's block. gogo pairs by
  label, and of several boxes of one label the rule is: the one code
  named, else the one in the item pressed, else the one that flew
  last, else the only one (`page_shared_node`,
  `crates/gogo-ui/src/runtime.rs`); with several and none of these,
  nothing flies.
  USER SEES (the user, 2026-12-27): "continuum is not working. the
  item stays but does not animate towards its new position on
  forward": the pressed tile is held lit, then turns away.
  - SHIPPED (2026-12-27), a part: the me, weather and calendar
    tiles carry `page_shared_as=tile` as games, music, store and
    maps did, and fly to the app page's block. Check:
    `a_tile_that_opens_an_apps_page_flies_to_its_block`, red with
    the label taken off.
  - PROPOSED, not built, the user's call: one more rule at the end,
    "else the first on screen", as the demo has it. Then the people
    tile says `page_shared_as=avatar`, the messages tile
    `page_shared_as=name`, the photos tile `page_shared_as=photo`,
    and no code names a row.
  Check: a test per tile that the tile is held and a flight plays.
  DESIGN, confidence high on the cause.
  - DECIDED 2026-12-27 (the user): "build the first on screen rule".
  - SHIPPED (2026-12-27): `page_shared_node` ends with the first
    box on screen in the file's order
    (`crates/gogo-ui/src/runtime.rs`). The people tile says
    `page_shared_as=avatar`, the messages tile `page_shared_as=name`,
    the photos tile `page_shared_as=photo`
    (`examples/tour/ui/lab_start_page.gogo`). The page that opens is
    asked with no press, so the first row's box is the target; on
    Back the box that flew goes back to the tile. Checks:
    `a_tile_that_opens_a_list_flies_to_its_first_row`
    (`examples/tour/src/transitions.rs`), red with the old rule put
    back; `which_box_is_the_shared_one`
    (`crates/gogo-ui/tests/page_shared_item.rs`) now says the first
    of three. Not seen in a window by a person.
  - CHANGED (2026-12-28), the messages tile alone. The user, in a
    window: "when I click \"messages\" in Continuum mode, the
    \"messages\" icon goes to \"Anna\" instead of \"messages\" on
    top". The tile and the title of the messages page now share
    `page_shared_as=title`, so the tile flies to the word it carries.
    The demo flies it to the first thread's name. The people and
    photos tiles still fly to their first row. Check:
    `the_messages_tile_flies_to_its_pages_title`
    (`examples/tour/src/transitions.rs`), red with both lines as they
    were; frames `target/pictures/lab_messages_fly_*.png`
    (`pictures_of_the_lab`) looked at.

- <span style='color:lightgreen'>DONE</span> **PT56: what else the demo does that the lab does not.**
  From a line-by-line read of `turnstile-demo.html` against
  `examples/tour` on 2026-12-27 (a read, nothing run). Each is a
  thing a person can see; none is built.
  - PT56.1 Keys: 1 to 9 pick an effect, `[` and `]` the one before
    and after, R replay, Backspace or Esc back, H home, left and
    right flip the photo. The lab hears no key.
  - PT56.2 The flying item is see-through the whole way (PT40); the
    demo's old box is solid to 22 % of the flight and gone by 50 %,
    its new one clear to 18 % and solid by 45 %.
  - PT56.3 The item flies at one scale for both sides; the demo
    scales each side by itself when the two shapes are within 1.6
    times of each other. The lab's small photo and big photo differ
    in shape; the demo's are both 4:3.
  - PT56.4 The pressed row's name and status turn away with the
    row, and the new page's come in as items; in the demo they fade
    and slide 24 and 28 px.
  - PT56.5 The photo page's "previous" and "next" swap the photo at
    once; the demo plays the effect in place, forward or back, and
    Back then flies to that photo's place in the grid.
  - PT56.6 `zipper` on Back: the demo keeps the angles and swaps
    which items take which edge; the lab swaps the angles.
  - PT56.7 `tiles` starts each item 26 ms after the one before; the
    demo starts each by how far right and down it is. `ripple` and
    `burst` on Back start from the last press, which is the lab's
    Back button; the demo starts from the page's hero, or the tile
    that opened the page.
  - PT56.8 On Back the item that holds the page's hero leaves last
    in the demo (`heroLast`); in the lab none is held back.
  - PT56.9 `swivel` and `domino` land with one overshoot
    (`bezier(0.45,1.8,0.1,0.9)`); the demo's spring goes 12.6 %
    over, then 1.6 % back under.
  - PT56.10 The strips of `blinds` and `louvers` are 8 and 6; the
    demo has one for each 120 px of width (6 to 14) and each 90 px
    of height (5 to 12). `revolve` pulls back 240 epx; the demo
    0.28 of the page's width.
  - PT56.11 The "stagger" slider also scales each effect's
    `stagger_max_total=`; the demo's cap of 480 ms stays. The caps
    of `continuum` and `domino` are 0.4 and 0.5 s.
  - PT56.12 With "page transitions" off the lab cuts; the demo
    fades 140 ms out, 220 ms in.
  - PT56.13 "Shuffle effects": the demo picks another effect for
    back and home too and leaves the list's pick alone; the lab
    picks on an open and on replay, and moves the list's pick.
  - PT56.14 The bar: no line "effect, direction, N items, M ms"
    after a move; the last part of the path is not bold.
  - PT56.15 Looks: a hovered tile has no white ring, a hovered
    photo is not brighter, a pressed round button does not invert.
    The settings rows 3 to 7 and the person page's rows do not
    lean.
  - PT56.16 The accent page has 8 colors and recolors four tiles;
    the demo has 20, recolors everything, rings the pick and waits
    140 ms before it goes back.
  - PT56.17 No light theme switch, no banner for the system's
    "reduce motion".
  - PT56.18 An app's page shows a plain 190 block; the demo's block
    copies the tile's size, color and picture.
  - DECIDED 2026-12-27 (the user): "I'm mentioning only the things
    I want built or discussed, rest no need": PT56.1, .10, .13,
    .14, .16, .17 and .18 are CUT. PT56.12: "keep gogo behavior",
    CUT. PT56.5, .7, .8, .9, .15: "fix". PT56.2, .3, .4, .6, .11:
    "which is better?", Claude's answers given in the chat, each
    waits for the user's call.
  - SHIPPED (2026-12-27), of PT56.15: a photo of the grid is
    brighter under the mouse (`when hovered brightness=1.12`), a
    pressed round button is filled and its arrow takes the color
    behind it, and the settings rows 3 to 7 and the person page's
    four rows are Buttons that lean (`.RowPlate`) and open nothing.
    Still owed: the tile's ring under the mouse. A border takes room
    inside its box (`border_thickness=`), so a ring that comes and
    goes would move the tile's picture. PROPOSED: a line drawn over
    the box's edge that takes no room.
  - PT56.7, tried and taken out (2026-12-27): `tiles` with each
    item's start worked out from where it is (`offset=0.28 *
    $item.x + 0.28 * $item.y`). The first item started 0.1 s late,
    0.2 s on Back from a page whose items stand at its left: no
    item sits in the page's corner, and the lateness differs from
    page to page. The demo counts each start from the earliest
    item's. PROPOSED: the same in gogo, for an `each` whose
    `offset=` is a calculation.
  - PT56.9, measured (2026-12-27): the lab's
    `bezier(0.45, 1.8, 0.1, 0.9)` is within 0.03 of the demo's
    spring over the whole move (13.8 % over at 34 % of the time
    against 12.6 % at 36 %; 0.8 % under against 1.6 %). gogo's
    `elastic` with one swing is further off (0.09). The 1.6 % dip
    needs a spring of its own. PROPOSED: `easing=spring, bounce=`.

- <span style='color:lightgreen'>DONE</span> **PT57: an item's calculated `offset=` counts from 0, so a wave by place starts late.**
  The demo (`schedule`, `delayMode: 'value'`): each unit's delay is
  its share of the spread, counted from the earliest unit. gogo:
  `offset=0.28 * $item.x + 0.28 * $item.y` is taken as written, and
  no item sits in a page's corner.
  USER SEES: tried on `tiles` (PT56.7): nothing moved for 0.1 s,
  0.2 s on Back.
  - DECIDED 2026-12-27 (the user: "Do all items per your
    recommendation"): for an `each` whose steps' `offset=` are
    calculations, the earliest start among its items is 0: only the
    differences count. A step's own lead over another step of the
    same item (`0.24 + …`) is kept. Then `tiles` by place.
  Check: a wave by place whose first item starts in the first frame,
  forward and on Back.
  - SHIPPED (2026-12-27): `Player::for_items`
    (`crates/gogo-ui/src/anim.rs`) counts every step of the play
    from the earliest start any item's step has; a step with no
    calculation takes part with the start it has, so each step keeps
    its lead over the others. A calculated start may be under 0.
    `tiles` is a wave by place: `offset=0.28 * $item.x + 0.28 *
    $item.y`, on Back `0 - 0.28 * $item.x - 0.28 * $item.y`. Check:
    `calculated_offsets_count_from_the_earliest_item`
    (`crates/gogo-ui/tests/page_transition.rs`), red with the count
    taken out. Not seen in a window by a person.

- <span style='color:lightgreen'>DONE</span> **PT58: on Back, a wave from the press starts from the Back button.**
  The demo: on Back the wave of the page that leaves starts at its
  hero, that of the page that comes at the tile that opened it.
  gogo: `distance_from_tap` reads the last press (`Program`'s
  `pressed_at`), which on Back is the Back button, often outside the
  page.
  - DECIDED 2026-12-27 (the user, as above): on Back, where the
    person pressed is the press that opened the page that leaves,
    for both pages. TurboDot keeps that point with the page.
  Check: `ripple` on Back in the lab starts at the tile that opened
  the page, not at the bar's button.
  - SHIPPED (2026-12-27): `PageUi::opened_at` keeps the press of
    each page's open (`crates/turbodot/src/pages.rs`),
    `note_back_press` hands it to both pages as one leaves
    (`PageUi::back_press`), and `start_way` reads it for `back_exit`
    and `back_enter` (`crates/turbodot/src/program.rs`). Kept in the
    page's own record: a list of its own cost one allocation at the
    first press, which the counts caught. A page a key or
    code opened plays from its middle. Which box flies is still
    asked with the last press. Check:
    `a_wave_on_back_starts_where_the_page_was_opened_from`
    (`examples/tour/src/transitions.rs`), red with the last press
    read. Not seen in a window by a person.

- <span style='color:lightgreen'>DONE</span> **PT59: on Back no item leaves last.**
  The demo's `heroLast`: the unit that holds the page's hero leaves
  after the others, forward and on Back. gogo's `pressed_item=last`
  holds for the item pressed; on Back none of the page's items was.
  - DECIDED 2026-12-27 (the user, as above): on a Back exit the
    item that holds the box about to fly (`page_shared_as=`) counts
    as the pressed one. No new word.
  Check: on Back from a person's page with `continuum`, the item
  with the picture starts after every other item.
  - SHIPPED (2026-12-27): `play_page_items`
    (`crates/gogo-ui/src/runtime.rs`): in `back_exit` the item a
    held box is inside is the one that leaves last; in
    `forward_exit` the pressed one, as before. A box that is itself
    an item is held and moves by no slot, so the rule shows where
    the box is inside an item: a row's picture. Check:
    `on_back_the_row_that_holds_the_flying_picture_leaves_last`
    (the lab's people page), red with the rule taken out. Not seen
    in a window by a person.

- <span style='color:lightgreen'>DONE</span> **PT60: no spring easing.**
  The demo: `spring(0.45)`, a damped spring sampled into the time of
  the step: 12.6 % over at 36 % of the time, 1.6 % under at 73 %.
  The lab's `bezier(0.45, 1.8, 0.1, 0.9)` is within 0.03 of it
  (PT56.9).
  - DECIDED 2026-12-27 (the user, as above): `easing=spring`, with
    `bounce=` from 0.05 to 0.95 (0.45 when not written), the demo's
    formula: damping `1 - bounce`, settled inside the step.
    `swivel` and `domino` land on it.
  Check: the curve's highest and lowest points, against the demo's
  numbers.
  - SHIPPED (2026-12-27): `Curve::Spring`, `spring_out`,
    `SPRING_BOUNCE` (`crates/gogo-ui/src/anim.rs`); `spring` with no
    ending is `spring_out`. `swivel` and `domino` land on it. Check:
    `spring_goes_past_its_end_dips_under_it_and_rests`
    (`crates/gogo-ui/tests/godot_anim.rs`): 12.6 % over at 36 %,
    1.6 % under at 73 %; red with another stiffness. Not seen in a
    window by a person.

- <span style='color:lightgreen'>DONE</span> **PT61: a line over a box's edge that takes no room.**
  The demo: `.tile:hover{box-shadow:inset 0 0 0 .2em …}`. gogo: a
  border lies inside the box and what is in the box starts after
  it, so a border that comes and goes moves the box's content.
  - DECIDED 2026-12-27 (the user, as above): `outline_color=` and
    `outline_thickness=` on every box: drawn inside the box's edge,
    over what is in the box, taking no room. The lab's tiles show a
    white one, 30 % solid and 3 thick, under the mouse.
  Check: a box with an outline lays out as one without; the line is
  in the draw list after the box's content.
  - SHIPPED (2026-12-27): `PropKey::OutlineThickness` and
    `PropKey::OutlineColor` (`prop::OUTLINE_THICKNESS`,
    `prop::OUTLINE_COLOR`), on every box that has a plate; a shape
    is refused (G2002). `draw.rs` draws the line after the box's
    children, in the plate's corners, never dashed. Cards
    `outline_thickness`, `outline_color`; spec, REFERENCE. The lab's
    `.Tile` has `outline_thickness=3` and `when hovered
    outline_color=alpha(#FFFFFF, 0.3)`, which closes PT56.15.
    Checks: `crates/gogo-ui/tests/outline.rs` (5; red with the draw
    out) and the lab's
    `a_tile_under_the_mouse_has_a_line_inside_its_edge` (red with
    the `when` out). Not seen in a window by a person.
  - Found on GitHub (2026-12-27, at `6a70e59`): the `counts` job
    red. The draw read `outline_thickness` for every box of every
    page: draw of the list page +3.8 % instructions, a scroll step
    +3.0 %, a slider drag step +2.0 %, a mouse move +1.5 %.
    SHIPPED the same day: a page whose file writes no
    `outline_thickness` and whose code writes none reads nothing
    (`Resolved::outline_thickness`, as `brightness` does). Check:
    `an_outline_written_in_a_style_a_when_or_by_code_is_drawn` (red
    with the code write's flag out). GitHub at `feb874f`: draw of
    the list page +0.16 % against the commit before the outline,
    a scroll step +0.14 %; `counts` red once more, for opening the
    controls page (+0.9 %): `Runtime::new` made a third pass over
    the page's words. SHIPPED: one pass finds all three properties
    (`brightness`, `letter_spacing`, `outline_thickness`). GitHub at
    `9c28729`: every job green, `counts` too. Against `59383ca`, the
    commit before the outline: draw of the list page +0.16 %, a
    scroll step +0.14 %, opening the controls page -0.32 %, compiling
    it +0.31 %.

- <span style='color:lightgreen'>DONE</span> **PT62: a replay with a direction, and a moment for the page to change.**
  The demo: `nav.refresh(update, {direction})` plays the page out,
  calls `update`, plays it in; the photo page's previous and next use
  it, and Back then flies to that photo's place in the grid.
  gogo: `Nav::replay_page_transition()` plays forward only and the
  page is not told.
  - DECIDED 2026-12-27 (the user, as above):
    `replay_page_transition(direction)` (forward: `forward_exit`,
    `forward_enter`; back: `back_exit`, `back_enter`), the same for
    `_inside`; `Page::out_for_replay(host)` is called when the exit
    is over, before the enter. The lab's photo page flips with it and
    names the photo's box of the grid for Back's flight
    (`set_page_shared_item`).
  Check: the photo changes between the two halves, and Back from the
  third photo flies to the third box.
  - SHIPPED (2026-12-27): `turbodot::PageDirection { Forward, Back }`;
    `Nav::replay_page_transition(direction)` and
    `replay_page_transition_inside(box, direction)`;
    `Page::out_for_replay(host)`, called once the exit is over (at
    once where no exit plays). A replay counts as a new press for
    the back slots (`note_back_press`). The lab's `PhotoPage` flips
    with it, forward for "next" and back for "previous", and names
    the shown photo's box on `PhotosPage` (`set_page_shared_item`),
    so Back flies there. Check:
    `a_flip_of_the_photo_plays_the_effect_and_back_flies_to_that_photo`
    (`examples/tour/src/transitions.rs`): red when the page is not
    told, when back plays the forward slots, and when Back's flight
    is not named. Not covered: a replay of a page of the window
    itself (the lab's pages are in a box). Not seen in a window by
    a person.

- <span style='color:lightgreen'>DONE</span> **PT63: a flying item is two see-through copies the whole way.**
  The demo (`runContinuum`): the old box is solid to 22 % of the
  flight and gone by 50 %; the new one is clear to 18 % and solid by
  45 %. gogo fades both along the whole flight (PT40).
  - DECIDED 2026-12-27 (the user, as above): the demo's way, for
    every `fly`; no new word.
  Check: at 10 % of a flight the old box is solid and the new one
  clear; at 60 % the other way round.
  - SHIPPED (2026-12-27): `FLY_OUT_FADE` (0.22, 0.5) and
    `FLY_IN_FADE` (0.18, 0.45), shares of the way the box has flown,
    turned into shares of the flight's time by its easing
    (`fade_span`); `ChannelMove::span` times the fade
    (`crates/gogo-ui/src/runtime.rs`, `anim.rs`). Check:
    `a_shared_item_flies_from_one_pages_box_to_the_others`
    (`crates/gogo-ui/tests/page_shared_item.rs`), red with the fade
    over the whole flight. Not seen in a window by a person.

- <span style='color:lightgreen'>DONE</span> **PT64: a flying box keeps one scale and lands in another shape.**
  The demo: when the two shapes are within 1.6 times of each other,
  each side is scaled by itself, so the box lands exactly on its
  target; else one scale, `sqrt(sx * sy)`. gogo: one scale, fit
  inside.
  - DECIDED 2026-12-27 (the user, as above): each side by itself
    within 1.6 times, for a box that draws a plate or a picture; a
    Label's text keeps one scale.
  Check: a wide small photo lands exactly on a less wide big one.
  - SHIPPED (2026-12-27): `flight_between` scales each side by
    itself where the two shapes are within `FLY_STRETCH_MOST` (1.6)
    of each other; a Label, and a Button that is its text, keep one
    scale (`flies_as_text`). Further apart: as large as fits inside,
    as before (the demo takes `sqrt(sx * sy)` there). Check:
    `a_flying_photo_is_stretched_onto_the_shape_it_lands_on` (the
    lab's photos), red with one scale. Not seen in a window by a
    person.

- <span style='color:lightgreen'>DONE</span> **PT65: gogo carries the effects.**
  The 13 blocks are the tour's own `examples/tour/ui/turnstile.gogo`:
  a new app copies the file.
  - DECIDED 2026-12-27 (the user: "1. Yes", "3. Yes"): the file
    ships with gogo, and an app names an effect with no block of its
    own. Its values: `expo` at 7 for leave and arrive,
    `stagger_max_total=0.48` in every block, `pressed_item=last`
    wherever an item is pressed, the spring (PT60) where an effect
    lands.
  Check: a page that uses the shipped file and names `feather`
  builds and plays with no block in the app.
  - SHIPPED (2026-12-27): one file a block in
    `crates/gogo-ui/src/own_page_transitions/`
    (`own_page_transitions::OWN_PAGE_TRANSITIONS`), as gogo's own
    widgets are. `Compiler::own_page_transition` reads the one the
    page's root names, where no file of the program writes a block
    of that name: a page is built with that block and no other, and
    a block of the program takes gogo's place. No `uses` line, so
    no new word in the language. An unknown name's error (G4011)
    lists gogo's own; the editor offers them after
    `page_transition=`, each with its first line of comment.
    Values: `stagger_max_total=0.48` in the nine that move items
    (`continuum` said 0.4, `domino` 0.5), `pressed_item=last` in
    all nine (`feather`, `swivel`, `tiles`, `zipper`, `domino`,
    `flap` and `burst` are new to it), `expo` at 7 and the spring
    as before. The tour's `ui/turnstile.gogo` is a copy of the
    thirteen, kept word for word by the test
    `the_labs_blocks_are_gogos_own` (`TOUR_WRITE_TURNSTILE=1`
    writes it). Checks: `crates/gogo-ui/tests/own_page_transitions.rs`
    (5: each of the thirteen builds alone on a page that names it,
    `feather` plays, the program's block wins, the error lists
    them, code that picks another stops a debug build; red with
    the read out and with the read made beside a program's block),
    `the_page_transitions_a_file_can_name` (completion). Not seen
    in a window by a person.
  - <span style='color:lightgreen'>DONE</span> PT65.1: code cannot pick
    among gogo's own while the program runs: a page is built with
    the one its root names. The tour's lab does pick, so it keeps
    a copy of all thirteen that its pages `uses`. An app with a
    "page turn" setting would copy too. PROPOSED (Claude), for
    the user: a `uses` line that names gogo's own, such as
    `uses gogo.page_transitions`, which brings all thirteen into
    the page; the lab's copy and its test are then deleted. A new
    form of `uses`, so not built before the user says.
    - DECIDED 2026-12-27 (the user): "yes, build the uses line for
      gogo's own page transitions. let's have autocomplete for uses
      gogo.* and also see how other uses work with gogo today. and
      make sure to have these in the cookbook".
    - SHIPPED (2026-12-27): `uses gogo.page_transitions`, with no
      quotes, in a page's file or one it uses: the page is built
      with all thirteen, less those the program has a block of the
      same name for (`Compiler::uses_own`, read at the end by
      `own_page_transition`). Code names one by
      `gogo_ui::OwnPageTransition` (`OwnPageTransition::Tiles`),
      which one macro writes with the list of files
      (`OwnPageTransitionFile`, before `OwnPageTransition`), so the
      two cannot differ. Refused (G0023): `uses gogo.<other>`, a
      path with no quotes, a second thing on the line. The editor's
      list after `uses` offers `gogo.page_transitions`, then the
      program's `.gogo` files, which a pick puts in quotes
      (`Place::Used`). How the other things of gogo's own are used
      today: its widgets and the block a View names need no `uses`
      line; this is the only part a `uses` line names. The tour's
      lab: its copy of the blocks and the test
      `the_labs_blocks_are_gogos_own` are deleted;
      `ui/turnstile.gogo`, which its ten pages use, holds the one
      line, and is where a person writes a block of their own for
      the lab. Docs: cookbook recipe "How do I let a person pick
      how pages turn?", spec, REFERENCE, cards `uses` and
      `page_transition`, G0023, CHANGELOG. Checks:
      `own_page_transitions.rs` (5 new: all thirteen with the line,
      the line in a used file, the program's block wins with the
      line too, the enum names each file, the three refusals; red
      with the line reading nothing and with gogo's read beside the
      program's), `completion::what_a_uses_line_names` (red with no
      list after `uses`), the tour's lab tests on the new line.
      Not seen in a window by a person.
    - SHIPPED (2026-12-27, `0069fa2`): `OWN_PAGE_TRANSITIONS` is a
      `static`. As a `const` it was written again where it is named,
      and a program held the blocks' text twice (20 KB; found in a
      phone build's library, which grew by 26 KB). GitHub: every
      test job and `counts` green at `00be4de` and `0069fa2`; the
      Mac release build job of `0069fa2` was cancelled, cause not
      known.
    - SHIPPED (2026-12-28; the user: "do it and lmk to delete it"):
      the lab's line is in `ui/lab_look.gogo`, which its thirteen
      pages use; `shop_page.gogo` and `world_page.gogo` only name one
      on their View and need no line. No page uses
      `ui/turnstile.gogo` any more: PENDING - the user deletes the
      file (`git rm` is blocked for Claude); the tour's build warns
      of it until then.
    - OPEN (the user, 2026-12-28: "why do we need uses
      gogo.page_transitions then? as opposed to 'just works?'"). The
      line is there for cost alone: blocks are compiled into each
      page, and the compiler does not see the code that picks.
      Measured: a page with all thirteen is 72 KB more of built
      source and 0.9 ms more to compile than a page with none.
      PROPOSED (Claude): compile gogo's thirteen once for the
      program and let every page read them from there; a block names
      no node of a page, so one copy serves all pages. Then
      `set_page_transition(OwnPageTransition::Tiles)` works on any
      page, a `View` names one as now, and the `uses` line is
      deleted before 0.7.4 is published. For the user to say.
    - DECIDED 2026-12-28 (the user): "yes, build compile once and
      share, delete the uses line"; the user deleted
      `ui/turnstile.gogo` (`4bb0071`).
    - SHIPPED (2026-12-28): the `uses gogo.page_transitions` line,
      its flag in the compiler, its two refusals and the editor's
      list after `uses` are deleted. Code gives any page any of
      gogo's own: `Runtime::set_page_transition(&mut page,
      OwnPageTransition::Tiles)` (breaking: `&mut Page`; TurboDot's
      `host.ui.set_page_transition` is as before). A block is
      compiled by itself the first time code asks for it
      (`OwnPageTransitionFile::with_compiled`, once for the thread a
      program's pages are on: a `Page` is not shared between
      threads), and the page takes a copy
      (`Page::take_page_transitions`: its steps, their heads, their
      calculations and the block, with each text named as the page
      names it). A page that is never asked holds the one its View
      names, as before. A block of the program's files with the same
      name is picked in gogo's place. A `uses` path with no quotes
      is still refused (G0023), and the error now shows the path in
      quotes. The tour's `lab_look.gogo` writes no line. Checks, in
      `own_page_transitions.rs`:
      `a_block_code_gives_plays_as_one_the_view_names` (all
      thirteen, four slots each, twelve frames: every item's motion,
      every draw and every strip are those of a page built with the
      block; red with the calculations not moved and with the curve
      not copied), `code_gives_a_page_any_of_gogos_own` and
      `code_picks_a_block_of_the_program_in_place_of_gogos` (red
      with a copy at every pick). Not seen in a window by a person.

- P2 · <span style='color:lightgreen'>DONE</span> · **PT67: a person cannot find the block of one of gogo's own page transitions.**
  The cookbook showed `feather` and linked to a folder on GitHub; the
  editor's list named the thirteen. Ctrl+click on `feather` went
  nowhere (`compile.rs`: "gogo's own widgets have no file a person
  could go to"), and the tour showed no block.
  USER SEES: a name that works and no way to read what it does, or to
  start a block of their own from it.
  Check: `typing::one_of_gogos_own_shows_its_lines_and_copies_into_the_project`.
  DESIGN, confidence high.
  - DECIDED 2026-12-28 (the user): of four ways offered, "do 1" (the
    editor) and "also do 4 - in cookbook explain the different
    transitions and say to Ctrl+click or Cmd+click to find source".
    Not built: a snippet in the editor's list (2), a source page in
    the tour's lab (3).
  - SHIPPED (2026-12-28): gogo: a name that no file of the program
    writes and gogo has itself leads to gogo's own file
    (`WrittenNames::at`, `own_line`): a page transition after
    `page_transition=`, a widget (`ProgressBar`). A tool reads that
    file's text from `own_widgets::own_file_text`. Storvald: Ctrl+click
    or F12 on such a name shows its lines in the docs under the text,
    all of them, with the docs turned on when they were off
    (`FilePage::show_own_in_docs`); the caret on the name shows them
    too. Under a page transition, "Copy into my project" writes gogo's
    file to `page_transitions/<name>.gogo` in the project's pages
    folder, adds the `uses` line after the file's last one, saves and
    opens the copy (`FilePage::copy_own_into_project`); a file that is
    there is not written again. A widget shows its lines and offers no
    copy: a widget of the project with the name of one of gogo's own
    stops the build of every other page that places gogo's. The
    cookbook's table of the thirteen is kept by
    `docs_tables::own_page_transitions_table_is_current`, each row the
    first sentence of the block's own comment
    (`OwnPageTransitionFile::says`). Checks: `written_names::one_of_gogos_own_leads_to_gogos_file`,
    the Storvald test above, `names::tests` for where the `uses` line
    goes. Not seen in a window by a person.
  - DECIDED 2026-12-28 (the user): "Build Ctrl+click on everything -
    e.g. Column, properties etc etc. If docs not found, show a default
    'Docs not found' card with link to cookbook"; "Ctrl+click on every
    word that doesn't have it. e.g. for $var we go to definition by
    design still"; the words under one of gogo's own in lower case:
    "This widget is made available by gogo."
  - SHIPPED (2026-12-28): gogo: `GogoWord::word_at(text, at)` gives the
    word under a byte and the word of gogo's it is: a kind, a property,
    a state by itself, a value by the property that gets it, a name by
    what its line makes; nothing for a property or a kind written
    wrong, and no word in a number, a text, a comment. Storvald: with
    Ctrl held such a word is a link, and a click or F12 shows its docs
    under the text (`FilePage::show_word_in_docs`). A word with no
    docs shows "Docs not found. Is there a misspelling in `widht`?"
    and a link to the cookbook's questions. A name of the project
    leads to its line as before. Checks:
    `typing::a_word_that_is_no_name_leads_to_its_docs`, gogo's
    `a_clicked_word_is_itself_or_nothing`. Not seen in a window by a
    person.
  - GitHub's `counts` job at `6102846` (2026-12-28): red for
    `color_code` alone, +0.55 % instructions against `0c48c5c`
    (`open_code_page` -0.21 %). The scenario colors Rust, C#, JSON and
    Markdown text (`Syntax::words`, `gogo-edit`); the commit changed
    `written.rs`, `own_widgets.rs`, `own_page_transitions.rs` and
    Storvald, none of them on that path. Cause as far as known: the
    compiler built the same code another way. Not chased.
  - GitHub's `counts` job at `c82b73f` (2026-12-28): red for
    `open_code_page` alone, +0.24 % against `6102846`, which puts it
    back where it was at `0c48c5c` (127,181,704, then 126,917,382,
    then 127,216,923 instructions); `color_code` read 91,518,698,
    then 92,026,419, then 91,919,071. Neither commit changed code on
    those paths: the two scenarios move by a few tenths of a percent
    from one build to the next. Open: the job's 0.2 % limit is under
    that for these two.
  - SHIPPED (2026-12-28; the user: "widen the counts limit for
    open_code_page and color_code"): those two have 1 % of room
    (`perf/src/history.rs`, `WIDE_SPREAD_SCENARIOS`); every other
    scenario keeps 0.2 %. Checked by `cargo check` alone, as asked.
  - Open: Storvald reads Ctrl alone, also on a Mac, where a person
    expects Cmd+click (`turbodot/src/start.rs` hands on no Cmd key).
    The cookbook says Ctrl+click and F12.

- <span style='color:red'>PENDING - 0.7.4 on crates.io first</span> **PT66: an effect for a new app that names none.**
  - DECIDED 2026-12-27 (the user: "Ok, for now"): a new app has one.
  - To settle before it is built (Claude, 2026-12-27): a default for
    every page that names none would also turn the pages of an app
    that exists and moves its pages by its own anims. PROPOSED: the
    new app's starter writes the line (one place, in its look file);
    `feather` serves both a page with marked items and one with
    none, which is one item and turns as `turnstile` does.
  - Default 4, "each direct child is an item" (the user:
    "unexpected action at distance? Not rust-y?"): Claude's answer:
    yes, it is; a box would move because of where it stands, with
    no word on it. Not built. `page_item=true` stays the one way.
  Check: a new project from the starter turns its pages.
  - Found (2026-12-27): a new project starts from
    `templates/turbodot-app` or `templates/turbodot-game`, which
    take `turbodot = "0.7"` from crates.io, and GitHub builds
    both with the published crates at each push
    (`scripts/test-templates.sh --published`). The published 0.7.3
    has no `feather`: the line would fail that job until 0.7.4 is
    out. To do then: `page_transition=feather` on the `View` of
    `ui/home_page.gogo` and `ui/game_page.gogo`, and a line in
    each template's `CLAUDE.md` that a new page's `View` says the
    same and marks its rows `page_item=true`.

- PT56.4 (the pressed row's text slides): LATER, the user's "Do all
  items per your recommendation" and Claude's "leave it for later".
  PT56.6 (`zipper` on Back) and PT56.11 (the slider and the cap):
  gogo's way stays, CUT.

## The lab against the demo (2026-12-27)

- 2026-12-27 (the user): "also compare visuals for the html turnstile
  lab and gogo-s. Gogo's clearly inferior - timings are off, font sizes
  are disproportional, tiles are showing too long (pixel width) compared
  to the html, UI for timing is on the turnstile page which makes it
  weirder than on teh right etc. make ours feel and look more like the
  html one. IT's a metro style wp inspired", and "any changes that can
  benefit default gogo control style lmk".
- Found, timings. Three things made ours feel off:
  - The curves. The demo leaves by `cubic-bezier(0.7, 0, 0.84, 0)` and
    arrives by `cubic-bezier(0.16, 1, 0.3, 1)`. Ours said `expo_in` and
    `expo_out`, which are WPF's with exponent 2: half way through its
    time `expo_in` is at 27 % of its way, the demo's curve at 3 %.
  - The fades. The demo writes an item's opacity against how far its
    turn is, not against time: a leaving item is solid until 60 % of
    its way, which that curve reaches at 92 % of its time. Ours faded
    from 61 % of the time, so an item was nearly gone before it had
    turned 10 degrees. The same on the way in: solid after 3 % of the
    time, where ours took 20 %.
  - The camera. The demo's stands 1.6 widths of the stage away (no
    nearer than 600). Ours is set by `field_of_view=` on the page's
    HEIGHT (57 degrees): for a stage 930 wide and 560 high it stood 516
    away, a third of the demo's distance, nearer than the page is
    wide.
- SHIPPED (2026-12-27):
  - `turnstile.gogo`: every block on the demo's curves, written as
    `bezier(…)`; fades of one or two frames at the end of a leave and
    the start of an arrival; `swivel` and `domino` land by
    `bezier(0.45, 1.8, 0.1, 0.9)`, fitted to the demo's spring;
    `continuum` flies 0.56 s by `bezier(0.2, 0, 0, 1)` and the rest of
    its page starts 0.11 s later; `revolve` pulls back and darkens in
    two halves, deepest in the middle; `domino` falls toward the person
    on Back, as the demo's; `burst` leaves on the demo's softer curve
    and fades over its last quarter.
  - The lab's "depth" slider (0.8 to 4 widths, 1.6 at first) takes the
    place of "Field of view": the lab works out the degrees from the
    stage's size (`place_camera` in `examples/tour/src/transitions.rs`).
  - The lab's look: a bar 316 wide on the left with the title, the
    effects as a numbered list (the one picked says what it does), two
    switches, the three sliders under "TIMING", and back, replay and
    home; a round Back and a round Replay over the stage; pages on
    black with a line in capitals over a thin title 64 high; start
    tiles 150 a side with icons and numbers, in blocks of two by two
    that wrap; rows with a thin name and a grey second line. The slider
    and the switch are widgets of the lab (`LabSlider`, `LabSwitch` in
    `lab_look.gogo`), drawn as Windows Phone drew them. Twelve icons in
    `examples/tour/assets/icons/lab_*.svg`.
  - Checks: the tour's `transitions` tests (14, and 4 with a GPU), with
    `the_depth_slider_moves_the_camera` in the place of the field of
    view one; pictures `target/pictures/lab_*.png` looked at beside the
    user's two screenshots. Not seen in a window by a person.
- Not built, each a thing a person can see beside the demo:
  - The tilt of a pressed tile.
    - SHIPPED (2026-12-27): PT48.
  - The line under the buttons that says what played and how long.
  - Letters set apart in the lines in capitals: gogo has no word for
    the room between letters.
    - SHIPPED (2026-12-27): PT49.
  - The demo's light theme. Ours has "page transitions" in that place.
  - `tiles` and `burst` start their items by place in the order, the
    demo by distance (see the note on `ripple` under PT42).
    - SHIPPED (2026-12-27): `burst` starts its items by their distance
      from the press. `tiles` stays by place in the order: written as
      `offset=0.25 * ($item.x + $item.y)` it waited before its first
      item moved, because a line as wide as the page has its middle
      half way across, and the earliest start is kept as written. A
      wave by a box's corner needs the corner as a number of `$item`.
  - The demo plays `blinds`, `louvers` and `tiles` in the other order
    on Back; a block has one `order=`.
    - 2026-12-27 (the user): "Design opposite order on back". PT47.
- For the user:
  - `field_of_view=` is measured on the page's height. On a page wider
    than high, the far side of a page that swings on its left edge
    comes past the camera. PROPOSED (Claude): measure it on the
    page's longer side, or add `camera_distance=` in widths as the
    demo has it.
    - DECIDED 2026-12-27 (the user): "go with your picks for PT11 and
      both rulings". SHIPPED: on the longer side. A page higher than
      wide looks as before.
  - What the lab had to build as widgets because the built-in ones do
    not take the words: a Slider's thumb (its shape, size and color),
    and a Toggle's look as a whole.

## From the demo

- An effect names its units (items, the page, strips), an order, a stagger,
  the two durations, and per unit a pivot, frames of turn, move, scale and
  brightness, an opacity curve and an easing.
- One camera at the stage's center, 1.6 times the stage's width away.
- Only items on the stage move.
- Back mirrors the angles of forward.
- `feather`: exit turns 0 to 80 degrees in 0.28 s, `expo_in`, and fades in
  the last 40 %; enter turns -48 to 0 in 0.5 s, `expo_out`; on Back the two
  angles swap sides; 0.042 s between items; the hinge is the page's left
  edge.
- Not in the design above: depth (`tz`) and brightness per item.

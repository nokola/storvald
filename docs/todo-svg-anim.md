# SVG animations — small animated SVGs played by gogo, from the file a chat writes to what a phone draws (2026-12-24, refreshed 2026-12-26)

This file exists because a design talk with the user on 2026-12-24 asked
how small animated SVGs ("thinking" animations made in a Claude chat)
could play in gogo. It serves the rule that a design point goes into a
tracker the turn it is said, and holds the findings, the picks still
open and the order to build in one place.

How it was produced: a read-only session. Read: how gogo shows an SVG
today ([assets.md](assets.md), `crates/gogo-ui/src/outlines.rs`,
`crates/turbodot/src/import.rs`, `crates/gogo-text/src/outline_pictures.rs`),
the `anim` rules in [gogo-spec.md](gogo-spec.md), and a set of 69 example
animations the user handed over (not in this repository), counted with
text searches. A second session answered the same question without
seeing this repository; its ideas are merged in and marked. Nothing was
built, run or measured: every cost in this file is a guess until timed.

Refreshed 2026-12-26, in a session that built it: see "What is built"
below for what exists, what was run, and what was not.

Sources of truth: the user's words quoted below;
[todo-assets.md](todo-assets.md) (AS9 blur, AS11 GPU vectors, AS12 art
that arrives after the build), which this file builds on.

Statuses: <span style='color:red'>TODO</span> /
<span style='color:lightgreen'>DONE</span> /
<span style='color:deepskyblue'>DECIDED</span> /
<span style='color:orange'>LATER</span> (deliberate future work) /
<span style='color:gray'>CUT</span> (decided against).
Flip TODO→DONE keeping the original text; the resolution goes in an indented
sub-line.

## What the user said (2026-12-24)

- The goals: "performance easy to read write understand, rust-y
  ergonomics, delightful dev experience".
- "running on oneplus [is] a goal". The OnePlus One has GL only, no
  compute shaders, and a 32-bit CPU.
- On the name of the anim line: "what about `anim x for y` instead of
  "of"? we use "for" in other places in gogo".
- On when an SVG is read: "compiling svgs at build time vs runtime load
  (might be good eventually)".
- On the example set: "example animations we might use (and likely a lot
  more and varied)".

- On the picks SA-P1 to SA-P7 below: "P1-7 picks sound good".
- On SA-P8 and SA-P9: "P8 and P9 sound good too".
- On two controls: "potential ergo issue - both Image and Drawing can set
  to SVG", then "yes, drop Drawing and use Image".

- On where a part is named (SA-P11): "1 sounds good".
- On how it will be built: "I'll likely build for ideal end case and all
  at once".

- On a color that changes, morph, SVG's own animation elements and
  Lottie: "can we add those too?".

- On how a file's colors mix (SA-P12): "mix in Oklab."

- 2026-12-26, on Claude's picks for parts named from gogo, the
  `bezier` spelling, tied starts and a key in the page's color: "yes to
  all except" the two below. On a start on an event: "go with your
  suggestion A".
- On the tab that opens an `.svg` by itself: "play and redraw each
  frame, have play/pause and time slider".
- On the rest pose when motion is off: "I thought there is? one that
  had on/off/system or something like taht". There is, decided and not
  built: PT10 in [todo-page-transition.md](todo-page-transition.md)
  (`MotionSetting`: `On`, `Off`, `OsPreferred`). Its rule covers an
  `anim … for=` as any anim: one with an end goes to its end at once,
  one with `repeat=forever` stops where it is or does not start. So a
  picture needs no setting of its own, and follows PT10 when PT10 is
  built.
- On Lottie (SA-P13): "Lottie - make the format now, keep the last part
  in separate SA".

SA-P1 and SA-P3 to SA-P15 are decided, SA-P2 is cut.
gogo's rule: a design change is run by the user before it is built, so a
new one found while building goes to the user first.

## What exists today (read, not run)

- **An SVG is read at the build** by `svg_outlines` in `turbodot::import`
  (with `usvg`) into outlines, gogo's own bytes: they start with `GGOL`,
  a version number and two spare bytes. A shipped program carries no SVG
  reader. The same function runs while a program runs, behind the cargo
  feature `import` (Storvald, a previewed page).
- **Nothing in the outlines can move.** Every transform is applied to
  the points, a stroke is turned into a filled shape, no `id` is kept.
- **Pixels are made once for each size** by `vello_cpu`, into the color
  atlas next to emoji; a frame copies them from there.
- **An animated SVG shows still, with no message.** The import looks for
  `<text>`, `<image>`, a filter, a mask and the like, and refuses those
  (A0002 to A0008). It never looks at animation.
- **`anim` has most of the motion**: `translate.x/.y`, `scale`, `rotate`,
  `opacity`, colors, `key` lines, easings by name, `repeat=forever` on
  the whole anim, `autoreverse=`. It has no free easing curve, no skew
  and no repeat for one line.
- **`Arc` and `Circle` are drawn in the shader**, so a plain ring
  spinner needs no SVG.

## The example set: what 69 animations use (2026-12-24)

Counted with text searches over the files. A file's name is given where
only one or a few use a thing.

| What | Count | What it means for gogo |
|---|---|---|
| Size 72 by 28 | 68 of 69 (one is 160 by 84) | tiny: a whole drawing is about 216 by 84 pixels on a phone |
| Line art: `stroke="currentColor"`, width 1.4, round ends; dots with `fill:currentColor` | all 69 | one color, from the theme: a color word on the control is needed from the first day |
| Gradients, clips, masks, filters, other colors | 0 | a drawing is coverage only, as a letter is |
| Shapes: `path` (367), `circle` (252), `ellipse` (10), `rect` (5) | every file has paths with arcs | not rings and dots: shader shapes would cover almost none of it |
| Motion written as CSS: `@keyframes` in `<style>`, started by `animation:` in a `style=` | all 69 | one reader, for CSS keyframes |
| SVG's own animation elements (`<animate>` and the like) | 0 | no reader for them in the first version |
| What moves: `transform` (748 key stops), `opacity` (594) | all 69 | turn, grow, slide and fade are nearly everything |
| `translate`, `rotate`, `scale` (also two-sided, such as `scale(1,.1)`) | all 69 | a part's transform is a full matrix |
| `skewY` | 1 file (`superhero.svg`) | gogo's motion words have no skew |
| `stroke-dashoffset` (a line that draws itself), with `pathLength` | 1 file (`untangling.svg`) | the only shape that changes |
| Dashed lines that do not move (`stroke-dasharray`) | 6 files | none: the import turns them into shapes |
| `vector-effect="non-scaling-stroke"` | 6 files | a line that keeps its width while its part grows: a stretched picture of the part would be wrong |
| Color, `d` or stroke width that changes | 0 | no morph and no color lane in the first version |
| `transform-origin`, in pixels | 67 uses | the fixed point of a turn comes from the file |
| An animated group inside an animated group | 39 files | parts are a tree, not a list |
| Animated elements in one file | 2 to 9 | small |
| Loop lengths in one file | 22 files have one, 47 have 2 to 6 | each lane repeats on its own |
| Easing words: `linear` (120), `ease-in-out` (57), `ease-out` (6), `ease-in` (3), none written (about 130, which means CSS `ease`) | all 69 | four fixed curves gogo's easing names do not have |
| An easing written inside one key stop | 4 files | gogo's `key … easing=` already does this |
| `steps()`, `cubic-bezier()` | 0 | not in the first version |
| `alternate` (70), `alternate-reverse` (10) | many | there and back; back first |
| A delay; a negative delay (starts partway in) | 15 files; 12 files | a lane has a start shift, also below zero |
| Plays once and holds its end (`forwards`, `both`, a count of `.9` or `3`) | 5 files; the set's list marks 3 as "once" | an anim that ends holds its end pose, as gogo's does |
| `<text>` | 1 file (`caption-thief.svg`) | refused today (A0003) |
| An `<svg>` inside the `<svg>` | 6 files | not checked how the import reads it |
| `aria-label` on every file | all 69 | could be the words a screen reader reads |

Two guesses this set proved wrong:

- "Most spinners a chat writes are circles and arcs, so shader shapes
  cover them": they are line-art figures made of free paths.
- "Shape changes decide the design": one file of 69 has one.

## Ways weighed

Where the motion is written:

| Way | Good | Bad |
|---|---|---|
| In the SVG; the build compiles it to an anim | drop in what the chat made, and it plays; fits 69 files and more to come | motion is tuned in the SVG, not in gogo |
| In a gogo `anim` on named parts of the SVG | readable in the page, reacts to state | each new SVG needs translating by hand |

How a moving drawing is drawn:

| Way | Work for each frame | Good | Bad |
|---|---|---|---|
| Whole drawing redrawn by `vello_cpu` into one atlas slot | one small draw and upload | exact: skew, a line that keeps its width, a line that draws itself all work; one code path; the CPU first frame shows the same | CPU work every frame, not timed |
| Each part drawn once, its quad moved by the GPU | none on the CPU | free | a turned or stretched picture of a 1.4 pixel line may look soft; 7 files need a redraw anyway |
| Shapes in the shader (`Arc`, `Circle`) | none | free and sharp | covers almost none of the set |
| Parts as meshes (the second session: `lyon`, a new pipeline) | none on the CPU | sharp when turned | a second way to smooth edges beside `vello_cpu`'s; splits the batches of quads |
| `vello_gpu` (was `vello_hybrid`): the CPU finds edges, the GPU fills | small | same family as `vello_cpu`; for large or many shapes | not proven on GL like the OnePlus's; not needed at this size |
| Frames drawn at the build | none | anything a player can draw | sharp only at the sizes drawn; the build needs a player |

When an SVG is read:

| Way | Program carries | Good for |
|---|---|---|
| Compiled at the build | outlines bytes | everything shipped: errors at the build, names checked |
| Compiled bytes loaded while running | the bytes reader it has | art that arrives after the build |
| Raw SVG read while running | `usvg` and an XML reader | a program that opens people's SVGs (Storvald); the `import` feature |

Which control shows a moving SVG:

| Way | Good | Bad |
|---|---|---|
| One control: `Image` shows any picture; `anim … for=` plays an SVG's motion (picked) | no "which one"; a file that gains motion needs one new line and no rename; one key type | an animated SVG on an `Image` with no anim shows still |
| Two: `Image` still, `Drawing` moves | the control's name says it can move | a still SVG fits both; code can put a moving file on an `Image`; two controls kept in step |
| Split by file: `Image` for pixels, `Drawing` for every SVG | no overlap | the page must know how a file is stored, against "gogo names, TurboDot owns" ([todo-assets.md](todo-assets.md)); a list of PNG and SVG rows needs two controls |

## Picks for the user

Each is Claude's proposal until the user says yes or picks another.

**`Drawing` was cut on 2026-12-24 (SA-P2).** Where a pick below says
`Drawing`, the control is `Image`; each such pick has a sub-line that
says so.

- <span style='color:deepskyblue'>DECIDED</span> **SA-P1: the SVG holds its motion,
  gogo plays it.** Moving named parts from a gogo `anim` comes later
  (SA10). Why: 69 files today and more to come; nobody translates each
  by hand.
  - DECIDED 2026-12-24 (user): "P1-7 picks sound good".
- <span style='color:gray'>CUT</span> **SA-P2: a control of its own,
  `Drawing`.** `Image` stays a still picture and takes no new words. An
  animated SVG on an `Image` is a build error that names `Drawing`.
  Other names weighed: `Motion` (the spec already says "motion channel"),
  `Vector`. Against: `fit=`, `aspect=` and the like are kept in step on
  two controls.
  - DECIDED 2026-12-24 (user): "P1-7 picks sound good".
  - CUT 2026-12-24 (user): "potential ergo issue - both Image and Drawing
    can set to SVG", then "yes, drop Drawing and use Image". Why: the
    `anim … for=` line of SA-P3 already says that a picture moves, as
    an `anim` does for every node; `Drawing` had no word of its own but
    `color=`, which still icons need too; code sets the file through one
    key type (`ImageKey`), so the build could not keep the two apart.
    `Image` shows any picture. An animated SVG on an `Image` shows its
    rest pose until an `anim … for=` that node is played: a picker of
    many can show them still. Where a page's written `source=` names a
    file with motion and no `anim … for=` names that node, the build
    warns; a file set from code gets no warning.
- <span style='color:deepskyblue'>DECIDED</span> **SA-P3: `anim think for=spark`**
  names the motion the file of `Drawing` `spark` carries, so `play`,
  `stop`, `speed=` and the page's `enum Anim` work as for any anim. With
  `=` and first on the line, as `for=` is on `style` and `widget`; a bare
  `for spark` would be a second spelling. New: `for=` names a node here,
  a kind there. A body on such an anim is refused. The first sketch had
  `anim think of spark`.
  - DECIDED 2026-12-24 (user): "P1-7 picks sound good".
  - CHANGED 2026-12-24 (user, SA-P2 cut): `for=` names an `Image`. One
    that names another kind of node is refused.
- <span style='color:deepskyblue'>DECIDED</span> **SA-P4: `color=` on a `Drawing`**
  is what `currentColor` in its file shows. A drawing of one color is
  kept as coverage, as a letter is, so a theme change costs nothing.
  - DECIDED 2026-12-24 (user): "P1-7 picks sound good".
  - CHANGED 2026-12-24 (user, SA-P2 cut): `color=` is on `Image`, for
    any SVG that uses `currentColor`, still or moving.
- <span style='color:deepskyblue'>DECIDED</span> **SA-P5: redraw the whole drawing
  each frame first**; parts as moved quads only as a later speedup
  (SA11). Decided by the timing in SA2. This reverses Claude's first
  answer (parts as quads first): the set is thin line art, and 7 files
  need a redraw whichever way is picked.
  - DECIDED 2026-12-24 (user): "P1-7 picks sound good". The timing in
    SA2 is still owed: it says whether SA11's speedups are needed.
- <span style='color:deepskyblue'>DECIDED</span> **SA-P6: compiled at the build, by
  the one importer** that also runs behind `import`. Bytes loaded while
  running come later (SA12).
  - DECIDED 2026-12-24 (user): "P1-7 picks sound good".
- <span style='color:deepskyblue'>DECIDED</span> **SA-P7: the rule for old bytes.**
  Keep `GGOL` and the version. In version 2 each command and section
  carries its length and a "may skip" mark; a tag's number never changes;
  the version changes only when an old reader would draw the picture
  wrong. Motion is a section of the same bytes, marked "may skip": an
  old program shows the picture still. Against bare bytes, or a copy of
  the Rust structs: they do not say which layout they are, and a 32-bit
  and a 64-bit phone may lay structs out differently.
  - DECIDED 2026-12-24 (user): "P1-7 picks sound good".
- <span style='color:deepskyblue'>DECIDED</span> **SA-P8: what the import does not
  read is refused**, with a code, the file and the line, never shown
  still without a word.
  - DECIDED 2026-12-24 (user): "P8 and P9 sound good too".
- <span style='color:deepskyblue'>DECIDED</span> **SA-P9: code picks which of many
  drawings a `Drawing` shows.** The anim of SA-P3 then plays whatever
  file the node shows now. Not checked: whether code can set an `Image`'s
  `source=` today.
  - DECIDED 2026-12-24 (user): "P8 and P9 sound good too". The check of
    what code can set today is still owed, in SA7.
  - CHECKED 2026-12-24 (read, not run): code can.
    `rt.set_prop(node, prop::SOURCE, ui::assets::icons::STAR)` sets an
    `Image`'s picture, an SVG too ([assets.md](assets.md), "Every asset
    has a Rust name"; `crates/gogo-ui/tests/reload.rs` sets one). A row
    of a `repeat` takes a picture as a field as well. Each file gets its
    Rust name once `assets/` holds an `assets.toml`. A `Drawing` needs
    the same key, nothing new.
  - CHANGED 2026-12-24 (user, SA-P2 cut): the control is `Image`, so
    this key is the one that exists.
- <span style='color:deepskyblue'>DECIDED</span> **SA-P10: what a playing `Drawing`
  does when code changes its file.** Claude's proposal: the anim
  `for=` that node starts the new file's motion from its beginning; with
  a file that has no motion it ends at once, and `take_finished` says
  so. Found by the check above; not yet put to the user.
  - CHANGED 2026-12-24 (user, SA-P2 cut): the control is `Image`. The
    proposal was shown to the user on 2026-12-24 and is not answered
    yet.
  - DECIDED 2026-12-24 (user): "sounds good".
- <span style='color:deepskyblue'>DECIDED</span> **SA-P11: where a page names a part
  of an SVG** (for SA10, later). A part is an element of the SVG with an
  `id`, kept apart at the import so a gogo `anim` can move it. Three
  places weighed, shown to the user on 2026-12-24, not picked:
  - Dotted words, as a control's slots are written
    (`slot.track.height`): `part.core.opacity=0.5` on the `Image`'s
    line, `spark.part.rays.rotate` in an anim. No block, no new grammar,
    names belong to their `Image`, the line says which picture and which
    `id`. Longer lines. New: any anim of the page may name a part, where
    only a widget's own anims may name a slot. Claude's proposal.
  - `part rays` lines in a block of the `Image`: short anim lines
    (`rays.rotate`), but an `Image` gets a block that means something
    for an SVG only, and two `Image`s of one file give one name twice.
  - A line of its own, `part rays for=spark`, like `anim … for=`: no
    block, short anim lines, but the part sits away from its `Image`
    and its name is the page's.
  - With no new word at all: the SVG cut into one file for each moving
    piece, an `Image` for each in a `Layers`, moved by a normal `anim`.
    Works today; the pieces are lined up by hand.
  - DECIDED 2026-12-24 (user): "1 sounds good": dotted words,
    `part.<id>.<word>` on the `Image`'s line and
    `<image>.part.<id>.<word>` in an anim. The word stays `part`, not
    `slot`: a slot is declared by a gogo widget and takes any box word; a
    part comes from a file and takes the motion words and `opacity`.
- <span style='color:deepskyblue'>DECIDED</span> **SA-P12: how a file's colors mix
  between two keys** (for SA13.2). gogo's law mixes authored colors in
  premultiplied Oklab; a browser mixes a keyframe's colors in sRGB.
  Claude's proposal: as the browser does, for motion a file carries,
  since the file was made and looked at there; a gogo `anim` on a part
  keeps gogo's law. Either way it is a written difference.
  - DECIDED 2026-12-24 (user): "mix in Oklab." Not Claude's proposal:
    gogo's law holds for every color, a file's keys too, in one
    implementation. The written difference: between two keys, a file's
    color is not the one a browser shows for the same file.
- <span style='color:deepskyblue'>DECIDED</span> **SA-P13: Lottie in the one
  build** (for SA13.5). Claude's proposal: outlines version 2 is laid
  out now so a Lottie file fits (shape numbers as lanes; trim start, end
  and offset; a curve for each key; a tree of parents; the time in which
  a layer shows), and the reader is the build's last step. Why last: it
  is the largest reader, no Lottie file was handed over, and nothing in
  this repository draws a Lottie pose to compare with. It needs about
  ten real files from the user. A large Lottie redrawn whole on the CPU
  may be slow on the OnePlus: that is what SA14 is for.
  - DECIDED 2026-12-24 (user): "Lottie - make the format now, keep the
    last part in separate SA". The bytes are made ready in SA5; the
    reader is a step of its own, SA18, outside the one build.

- <span style='color:deepskyblue'>DECIDED</span> **SA-P14: an animation element that starts
  on another one or on a click** (`begin="a.end"`, `begin="click"`),
  refused today with A0011. Shown to the user on 2026-12-26.
  DECIDED 2026-12-26 (the user): tied starts are worked out at the
  import ("yes to all"); on an event, "go with your suggestion A": the
  page starts it.
  - SHIPPED (2026-12-26): `svg_smil::runs_of` works the starts out;
    `Timing::starts_again_every` is a track that starts again each time
    round a ring. Tests
    `animation_elements_that_start_each_other_run_in_turn`,
    `a_start_on_an_event_is_the_start_of_the_pictures_clock`. Also read
    now: `end=`, `repeatDur=`, and two `<animateTransform>` of one
    element that do not add.
  Two cases, apart:
  - *Tied to another animation* (`a.end`, `a.begin+0.5s`,
    `a.repeat(2)`, a list such as `0s; c.end`, and `end=`,
    `repeatDur=`). Claude's proposal: the import works each start out
    to a fixed time, so the bytes and the runtime stay as they are. A
    chain becomes a delay on each track. A ring (`a` starts at
    `0; c.end`, `b` at `a.end`, `c` at `b.end`) becomes tracks as long
    as the whole ring that repeat without end, each with its keys in
    its own share of that time. Still refused: a start tied to an
    animation whose own time is not fixed.
  - *On an event* (`click`, `mouseover`, `focus`, `btn.click+1s`,
    `indefinite`). The time is not in the file: someone presses. Three
    ways:
    - The page starts it, and the file has one start. When every
      animation of the file waits for the same event, that event is
      the start of the picture's clock: `anim burst for=spark` plays
      it, and the page says when (`on:activate=play(burst)` on a Button). A file where
      some animations run by themselves and others wait is refused,
      with a message that says so. No new bytes, no new word. Claude's
      proposal.
    - Named starts: each event of a file is a clock of its own with a
      name (`click`, `btn.click`), and an anim says which it plays.
      Reads any file, but an `Image` then has several clocks, the
      bytes group tracks by clock, and gogo gets a new word.
    - Stay refused.
- <span style='color:deepskyblue'>DECIDED</span> **SA-P15: a color that changes on an element
  whose own color is `currentColor`** (refused today with A0012). Shown
  to the user on 2026-12-26. DECIDED 2026-12-26 (the user): "yes to
  all": a key may say "the page's color".
  - SHIPPED (2026-12-26): `KeyColor::Current`, in a
    `TrackKeys::PaintColor` key and as a `Paint::Tracked`'s own color;
    checked in `a_color_that_an_animation_changes_is_drawn_mixed_in_oklab`. Why refused: a key holds a
  written color, and the page's color is known only when the picture is
  drawn. Claude's proposal: a key may say "the page's color", mixed
  with the `Image`'s `color=` at the frame that draws it, so an icon in
  the page's color can pulse to a written color and back. A gradient
  as the element's own color stays refused: CSS does not mix a gradient
  with a color either, a browser jumps from one to the other.

## Milestones, in the order to build them

| id | scope | status |
|---|---|---|
| SA1 | **Count what the real animations use**, to fix what the import must read | <span style='color:lightgreen'>DONE</span> 2026-12-24: 69 files counted, table above |
| SA2 | **One timing that picks the way to draw**: one drawing of the set, drawn whole by `vello_cpu` at phone size, each frame, on the OnePlus and on a PC; and a look at a turned picture of a part beside the redrawn one | <span style='color:red'>TODO</span> DEVICE. On a PC, 2026-12-26 (`svg_motion.rs`, `how_long_a_redraw_of_each_example_takes`, built for speed): one redraw of an example at 216 x 84 pixels takes 0.055 ms for the middle file, 0.077 ms for the slowest tenth, 0.099 ms for the slowest. On the OnePlus One, 2026-12-26 (the same test built for 32-bit ARM and run on the phone from `adb shell`, with `TURBODOT_SVG_MOTION_EXAMPLES`): 0.80 ms for the middle file, 1.11 ms for the slowest tenth, 1.28 ms for the slowest, of a frame's 16.7 ms. The numbers are the drawing alone: sending the pixels to the GPU is not in them. Not made: the look at a turned picture of a part |
| SA3 | **The user's picks** SA-P1 to SA-P9 | <span style='color:lightgreen'>DONE</span> 2026-12-24: all nine decided as proposed; later that day SA-P2 (`Drawing`) was cut for one control, `Image`; SA-P10 is open |
| SA4 | **The profile**: one short text of what the import reads and what it refuses, which also goes into the chat that writes the SVGs. The warning for a written `source=` whose file has motion that no `anim … for=` plays, and codes for animation the import does not read | <span style='color:lightgreen'>DONE</span> 2026-12-26: the profile is in `assets.md` ("An SVG that moves"), the codes are A0011 to A0016 with their entries, the build's warning is G4006. A page that wants a moving SVG still has no word to say so, and keeps its warning |
| SA5 | **Outlines version 2**: lengths and "may skip" marks, parts as a tree with each part's own transform and fixed point, strokes kept as strokes where a part needs them, a motion section. Laid out so a Lottie file fits too (SA-P13): shape numbers as lanes; trim start, end and offset; a curve for each key; a tree of parents; the time in which a layer shows. With AS9 (blur) if both are ready, so the bytes change once | <span style='color:red'>TODO</span>: version 2 is built with records, parts, tracks for a part's transform and opacity, limits, and how long the motion lasts in the first bytes. Since then (2026-12-26): strokes kept as strokes, and tracks for a paint's color and opacity, a shape's points, a line's width, dashes and where its dashes start (a trim is dashes that move). Not built: the time in which a layer shows, blur |
| SA6 | **The import reads CSS keyframes** into lanes: `@keyframes`, the `animation:` words (length, easing, delay also below zero, count, `alternate`, `alternate-reverse`, `forwards`, `both`), `transform-origin`, an easing inside a key stop. Check: every file of the set imports but the one with `<text>`, counted | <span style='color:lightgreen'>DONE</span> 2026-12-26: 121 of 123 files import (`crates/turbodot/tests/svg_motion.rs`); `caption-thief.svg` has `<text>` (A0003), `untangling.svg` waited for SA8 (A0013), which read it: 122 now. `steps()` and `cubic-bezier()` are read too |
| SA7 | **An `Image` plays its SVG's motion: `anim … for=`, and `color=`**, redrawn whole each frame while it plays (SA-P5) and kept as today's one picture while it does not. The anim engine gets a repeat for each lane, a start shift, and the four CSS curves. Checks: pixels at a few times against `resvg` drawing the same pose (the import writes that pose as a still SVG); a hidden or stopped `Image` asks for no frames; no allocation in a frame while one plays | <span style='color:lightgreen'>DONE</span> 2026-12-26. A repeat for each lane, a start shift and the CSS curves live in the picture's own tracks (`outlines::motion`), not in the anim engine: an anim plays the picture's clock. Allocations in a frame: none in gogo's runtime (`anim_allocations.rs`) and none in the text engine's own code; `vello_cpu` 0.5.0 makes 4 each time it draws and 4 more for each see-through or clipped group, and `kurbo` 0.13 makes 1 for each line kept as a line and about 2 more when its dashes move (`outline_allocations.rs` pins the counts) |
| SA8 | **The rare ones**: a line that draws itself (`untangling.svg`), a line that keeps its width (6 files), `skewY` (`superhero.svg`), the `<svg>` inside an `<svg>` (6 files) | <span style='color:lightgreen'>DONE</span> 2026-12-26: a stroke stays a stroke (`Command::Stroke`) where its dashes move (`stroke-dashoffset` keys, `pathLength` too) or where it keeps its width inside an element that moves (18 files, not 6, have the word). 122 of 123 files import. `skewY` and the inner `<svg>` needed nothing. A line that keeps its width outside an element that moves is still a filled shape: at a view box of another size than the picture it is as wide as the view box makes it, not as a browser's |
| SA9 | **Working with it**: a saved SVG moves in the running preview; a time slider in Storvald's preview; the rest pose when motion is turned off; `aria-label` as the words for a screen reader | <span style='color:orange'>LATER</span> for the rest pose alone, the rest DONE: a saved SVG moves in Storvald's preview of a page that plays it (`project.rs`, `a_previews_svg_plays_its_motion`). Not built: the time slider, the rest pose when motion is turned off (no such setting exists yet), `aria-label` as the words for a screen reader, and motion in the tab that opens an `.svg` by itself. SHIPPED (2026-12-26): the tab that opens an `.svg` plays it from its start, drawn again each frame at 512 px at most, with a Play / Pause button and a slider for the time, which holds the clock while it is dragged (`crates/storvald/src/file_page/picture_play.rs`; checks `project.rs` `an_opened_svg_that_moves_plays_and_pauses_and_goes_to_a_time` and two in `picture_play.rs`). The user's words: "play and redraw each frame, have play/pause and time slider". `aria-label` on the `<svg>` is the Image's name for a screen reader when its line has no `accessibility_name=` (`Outlines::accessibility_name`, the bytes' first record, which a program that does not know it skips; checks `access.rs` `an_image_is_named_by_its_pictures_words`, `svg_motion.rs` `an_svgs_aria_label_is_the_pictures_name_for_a_screen_reader`, `project.rs` `a_previews_image_is_named_by_its_svgs_aria_label`); an SVG's `<title>` is not read. Still not built: the rest pose when motion is off waits for `MotionSetting` (`docs/todo-page-transition.md` PT10), whose rule covers an `anim … for=` like any anim. Not looked at in a window |
| SA10 | **Parts moved from gogo**: a part of an SVG named by dotted words (SA-P11): `part.<id>.<word>` on the `Image`'s line, `<image>.part.<id>.<word>` in a normal `anim`; `cargo turbodot assets motion <file>` prints a file's motion as gogo text; `easing=bezier(…)` as a word a page can write | <span style='color:lightgreen'>DONE</span> (joined the one build, see below): `cargo turbodot assets motion <file>` is built. Not built: parts named from gogo, `easing=bezier(…)`. DECIDED 2026-12-26 (the user, "yes to all" of Claude's picks): every element with an `id` is a part; a part takes `opacity`, `rotate`, `scale`, `scale.x`, `scale.y`, `translate.x`, `translate.y`; a page's value takes the place of the file's own track for that word; a part turns about its own middle unless the SVG writes a `transform-origin`; the curve is written `easing=bezier(0.42, 0, 1, 1)`. The questions as they were asked: Parts: which elements the import keeps apart (every one with an `id`, or only those a page names, which the build must then tell the import), which words a part takes (`opacity`, `rotate`, `scale`, `translate.x`, `translate.y`, `color`), and whether a page's value takes the place of the file's own motion or adds to it. `bezier`: four numbers with commas inside one header value is new grammar (`easing=bezier(0.42, 0, 1, 1)`), where today's curves take their numbers as words of their own (`easing=back_out, amplitude=2`). SHIPPED (2026-12-26): parts named from gogo and `easing=bezier(…)` are built, see "Parts a page names" under What is built. Where it differs: the first frame, which the CPU draws, shows the parts as the file writes them; an Image takes 64 part words a frame, and parts sit up to 16 inside each other; code has no door of its own for a part's value; a part the file lacks is a warning of the build (G4008), not an error. SHIPPED (2026-12-27; the user: "I'm ok with part.\"...\"", "Buold the quoted parts and number check"): an `id` that is no plain word goes in quotes (`part."left-eye".opacity`), a bare one is one error that shows the quotes, and a value that is no number is refused (G4007); checks `picture_anim.rs` `an_id_that_is_no_plain_word_goes_in_quotes`, `a_parts_word_takes_a_number` |
| SA11 | **Speedups, only if SA2's timing asks**: parts that only slide or fade drawn once and moved as quads; still parts kept as one layer; a short loop's frames kept in the atlas | <span style='color:orange'>LATER</span> |
| SA12 | **Bytes loaded while running** (with AS12): a door in code that hands bytes to an `Image`, limits on parts, lanes and points, a rule for a name the page writes and the file lacks | <span style='color:orange'>LATER</span> |
| SA13 | **More to read**: `steps()`, `cubic-bezier()`, a color that changes, `trim_start`, `trim_end` and `morph` as words, SVG's own animation elements, a Lottie file read onto the same bytes | <span style='color:orange'>LATER</span> (none is in the set). 2026-12-24, the user: "can we add those too?": the sub-steps below; `trim_start`, `trim_end` and `morph` as words a page writes stay later |
| SA13.1 | **`steps()` and `cubic-bezier()`** easings. Check: one small SVG each | <span style='color:lightgreen'>DONE</span> 2026-12-26: read with the rest of SA6; `svg_motion.rs`, `a_css_curve_bends_the_time_between_two_keys` |
| SA13.2 | **A color that changes**: `fill`, `stroke`, `color` and their opacities in keyframes. A drawing with one is kept in color, not as coverage. Check: one small SVG | <span style='color:lightgreen'>DONE</span> 2026-12-26 (the colors mix in Oklab: SA-P12; `Paint::Tracked`, `TrackKeys::PaintColor` and `PaintOpacity`; tests `a_color_that_an_animation_changes_is_drawn_mixed_in_oklab`, and `color-pulse.svg` among the examples compared with resvg). Deviations: an element whose own color is `currentColor` or a gradient is refused (A0012), as is a gradient's stop in a color that changes; a `fill-opacity` that changes over a color written with alpha (`rgba(…)`) is not found and stays still |
| SA13.3 | **Shape numbers that change**: `d`, `r`, `cx`, `cy`, `rx`, `ry`, `x`, `y`, `width`, `height`, `stroke-width`, `stroke-dasharray`. A shape with one is kept as its numbers and built again each frame; two `d` shapes must have the same commands in the same order, else the file is refused. Check: small SVGs | <span style='color:lightgreen'>DONE</span> 2026-12-26 (`TrackKeys::FillPoints`, `StrokePoints`, `StrokeWidth`, `StrokeDashes`; tests `a_shapes_numbers_that_an_animation_changes_are_drawn_at_each_time`, `a_shape_the_import_cannot_mix_is_refused`). How: the import adds a hidden copy of the shape for each key value, `usvg` gives each copy's outline, and a key holds how far each point is from the shape as written. Deviations: two animations of one number of one shape add up where CSS lets the later one win; the numbers change on the shape itself, not on a group around it (A0012); `svg_still_at` leaves such a shape as written, so no example with one is compared with resvg; `x1`, `y1`, `x2`, `y2` and `points` are read too |
| SA13.4 | **SVG's own animation elements**: `<animate>`, `<animateTransform>`, `<set>`, `<animateMotion>` (its path cut into keys at the import), read onto the same lanes as CSS keyframes. Refused with a code: a start on a click or another event; a start tied to another animation where that gives no fixed time. Check: small SVGs | <span style='color:lightgreen'>DONE</span> 2026-12-26 (`crates/turbodot/src/import/svg_smil.rs`; tests `an_svgs_own_animation_elements_move_a_square`, `a_turn_by_an_animation_element_is_drawn_as_that_turn_in_css`, `an_animate_motion_carries_a_square_along_its_path`, `an_animate_motion_turns_its_element_the_way_the_path_goes`). Deviations: every start tied to another animation is refused, also one that gives a fixed time; `end`, `repeatDur`, `by`, `accumulate="sum"` and a list of starts are refused; two elements that move one element's transform are refused; `<animateMotion>` reads `calcMode` `paced` and `linear` only; `<animate>` and `<set>` change `opacity` and `stroke-dashoffset` until SA13.2 and SA13.3. A0011 now names what is not read on an element |
| SA13.5 | **A Lottie file** read onto the same bytes: shape layers, parents, fills, strokes, trim, keys with their curves. Refused with a code: expressions, mattes, merged paths, time remap, text, pictures. Check: real Lottie files, and something that draws one pose to compare with | <span style='color:orange'>LATER</span>: now SA18, a step of its own (the user, 2026-12-24, SA-P13) |
| SA14 | **Large or many moving shapes** (with AS11): a trial of `vello_gpu` on the OnePlus's GL; meshes if it fails there | <span style='color:orange'>LATER</span> |
| SA15 | A second player in the program: Rive, ThorVG, Skia, `velato` | <span style='color:gray'>CUT</span>: a second animation system beside `anim`; `velato` draws only through the GPU `vello`, which needs compute shaders |
| SA16 | A Rust builder (`ui.anim(…).size(…)`) and a second compiler beside `turbodot::import` (the second session) | <span style='color:gray'>CUT</span>: a gogo page is a `.gogo` file; the importer and its bytes exist |
| SA17 | Shader shapes picked by the import for circles and arcs | <span style='color:gray'>CUT</span> for this set: its shapes are free paths (SA1) |
| SA18 | **The Lottie reader** (was SA13.5): a Lottie file read onto the outlines bytes SA5 made ready for it: shape layers, parents, fills, strokes, trim, keys with their curves. Refused with a code: expressions, mattes, merged paths, time remap, text, pictures. Check: about ten real Lottie files from the user, and something that draws one pose to compare with | <span style='color:orange'>LATER</span>: a step of its own, outside the one build (the user, 2026-12-24) |

## What is built (2026-12-26)

Checked by tests that ran green on a Windows PC with a GPU (Vulkan):

- **The bytes** (`crates/gogo-ui/src/outlines.rs`, `outlines/motion.rs`):
  version 2. After `GGOL`, the version and the size come 9 bytes that
  say how long the motion lasts (`MotionEnd`: ends at a time, repeats
  from a time on each so many seconds, or never repeats), then records:
  a kind, a mark "may skip", a length, the payload. A reader that does
  not know a kind skips it when marked, and refuses the picture when
  not. Tracks are marked: a reader that skips them shows the picture
  still.
- **The import** (`crates/turbodot/src/import/svg_motion.rs`): reads the
  CSS, wraps each element that moves in a group of its own before
  `usvg` reads the file, and gives the root a color no shape of the file
  has, so a `currentColor` paint is told from a written one.
- **A color that changes**: the import gives the element a color no
  shape has in the color's place (`svg_motion::PlannedColor`), `usvg`
  then says which shapes take it, and each becomes a
  `Paint::Tracked` that a `TrackKeys::PaintColor` or `PaintOpacity`
  changes. The same for `fill-opacity` and `stroke-opacity`, with an
  opacity no shape has.
- **A shape's numbers that change**: at the end of the text the
  import adds a group, not drawn, with a copy of the shape for each
  value an animation gives a number (`svg_motion::key_copy_id`). `usvg`
  turns each copy into an outline, and a key of
  `TrackKeys::FillPoints` or `StrokePoints` holds how far each point
  is from the shape as written. A line of such a shape stays a line
  (`Command::Stroke`), so it follows the outline.
- **SVG's own animation elements**
  (`crates/turbodot/src/import/svg_smil.rs`): `<animate>`,
  `<animateTransform>`, `<set>` and `<animateMotion>` become the same
  tracks as CSS keyframes. A motion path is cut into keys at the import:
  16 for each curve, two at a corner so `rotate="auto"` turns at once.
- **Drawing** (`crates/gogo-text/src/outline_pictures.rs`): a picture
  with a time is a big glyph of its own, drawn again in place when the
  time differs, and its texture written again
  (`gogo-wgpu`, `SentBigGlyph`). At rest it is in the color atlas, as
  before.
- **The language**: `anim <name> for=<Image>` (G4005), `color=` on an
  `Image`, `prop::PICTURE_TIME` for code.
- **Checks**: `svg_motion.rs` draws each of the 122 files at five times
  and compares with `resvg` drawing the same pose as a still SVG;
  `crates/gogo-ui/tests/picture_anim.rs` (ten tests: the clock, the end
  the host says, `speed=`, `repeat=forever`, a hidden Image, another
  `source=`, what is refused); `draws_a_page.rs`
  `a_picture_that_plays_is_drawn_again_at_each_time`, on the GPU, which
  goes red when the texture is not written again.

- **Parts a page names** (SA10, SA-P11): the import keeps each element
  with an `id` apart as a part (`svg_motion::NamedElement`,
  `Walk::named_part` in `import.rs`), with no change to the SVG's text;
  a part holds the point it turns about (`Part::turns_about`). The
  compiler reads `part.<id>.<word>` on an Image's line, in a `when` and
  in an anim as a prop named by its whole text (G4007), the draw list
  carries each as `Draw::PicturePart` before the Image, and the drawer
  puts them over the picture's own pose (`Motion::give_parts`). The
  compile lists the parts a page names (`Compiled::named_parts`) and
  the build, which has the import's bytes, warns of one the file lacks
  (G4008). Checks: `svg_motion.rs`
  `a_page_fades_turns_sizes_and_moves_the_parts_of_an_svg` (pixels),
  `picture_anim.rs` `a_page_places_a_part_of_an_images_picture`,
  `what_a_part_word_refuses`,
  `the_parts_a_page_names_are_listed_for_the_build`, and on the GPU
  `draws_a_page.rs`
  `a_part_a_page_places_is_drawn_where_the_page_puts_it`. The build's
  warning itself was seen once by hand, in the output of a build of a
  page with a misspelled id; no test reads it.
- **A quarter turn** (`Affine::rotate`) has a sine and a cosine of
  exactly 0 and 1. Found by the parts' pixel test: `vello_cpu` drew a
  shape turned by 90 degrees with its top rows missing, because the
  cosine was -0.00000004. A file's own animation goes through the same
  function, so one that stood at a quarter turn would have drawn the
  same way; that was not looked at.
- **Tied starts, a start on an event, the page's color as a key**
  (SA-P14, SA-P15) and **`easing=bezier(…)`**: see the picks.

Names Claude decided (the user reviews them at the end):
`PartWord` (`Opacity`, `Rotate`, `Scale`, `ScaleX`, `ScaleY`,
`TranslateX`, `TranslateY`), `PartGiven`, `Part::turns_about`,
`Motion::give_parts`, `Draw::PicturePart`, `picture_parts`,
`MAX_PICTURE_PART_WORDS`, `anim::lane_of`, `NamedElement`, `NamedPart`,
`Compiled::named_parts`, `no_such_part`, `OutlineDrawer::pixels_given`,
codes G4007 and G4008, `KeyColor` (`Written`, `Current`), `ColorMix`,
`Timing::starts_again_every`, `Curve::Bezier`, the word `bezier(…)`,
`Runs`, `EventStart`, `Outlines::accessibility_name`,
`Outlines::accessibility_name_of`, `MAX_NAME_BYTES`,
`Runtime::set_picture_accessibility_names`,
`Runtime::picture_accessibility_name`, `PicturePlay` (Storvald's tab),
`PageUi::debug_picture`, and from before:
`Seconds`, `Affine`, `PartId`, `Part`, `PartPose`, `Pose`,
`TransformStep`, `KeyEasing`, `StepPlace`, `Direction`
(`Forward`, `Backward`, `ThereAndBack`, `BackAndThere`), `Outside`
(`Rest`, `HoldEnd`, `HoldStart`, `HoldBoth`), `Timing`, `Key`,
`TrackKeys`, `MotionTrack`, `Motion`, `MotionEnd` (`At`, `Loops`,
`Never`), `Command::Part`, `Paint::Current`, `OutlinesError::NewerRecord`,
`Outlines::still`, `PictureLook`, `Draw::PictureLook`, `OutlineDrawer`,
`PropKey::PictureTime`, `prop::PICTURE_TIME`,
`Runtime::set_picture_motion_ends`, `PictureClock`, `svg_still_at`,
`UnplayedPicture`, `Command::Stroke`, `Stroke`, `Cap`, `Join`,
`StrokeId`, `TrackKeys::StrokeDashOffset`, `PaintId`, `PaintPose`,
`Paint::Tracked`, `TrackKeys::PaintColor`, `TrackKeys::PaintOpacity`,
`MAX_PAINTS`, `FillId`, `TrackKeys::FillPoints`, `TrackKeys::StrokePoints`,
`TrackKeys::StrokeWidth`, `TrackKeys::StrokeDashes`, `MAX_KEY_NUMBERS`,
`svg_motion_story`, the
command `assets motion`, codes A0011 to A0016, G4005 and G4006.

Where it differs from the picks:

- **SA-P4, second sentence.** A drawing with `currentColor` alone is not
  kept as coverage in one channel: its pixels are drawn in the color,
  and kept under the color. Two colors of one icon at one size are two
  entries of the atlas.
- **SA-P5.** The whole picture is redrawn, also for a picture whose
  still parts are most of it.
- **A picture with no color given shows `currentColor` as black**, as a
  browser does, where a page's text color might be expected.
- **The first frame, which the CPU draws, shows a playing picture at
  rest.** The motion starts with the first frame of the GPU.
- **A gradient stop in `currentColor` is black.**
- **`submarine.svg`** is one row of pixels darker than `resvg` where two
  lines lie on each other: `vello_cpu` adds their cover.
- **A line that keeps its width** (`vector-effect="non-scaling-stroke"`)
  is twice as wide in a picture shown at twice its size. A browser
  keeps it as wide on the screen whatever the picture's size. `resvg`
  does not read the word, so the check against it runs without the
  word, and a test of its own checks the width.

What changed for a program that builds these crates:

- `gogo_ui::outlines::Outlines` has the field `motion`; `VERSION` is 2,
  and bytes of version 1 are refused: a build makes them again.
- `gogo_ui::Draw` has the variant `PictureLook`.
- `gogo_text::outline_pixels` is `OutlineDrawer::pixels`;
  `TextEngine::outline_quad` takes a `PictureLook`; `BigGlyph` has the
  field `version`.
- `color=` on an `Image` whose picture is an SVG no longer multiplies
  its pixels: it is the picture's `currentColor`.
- `gogo_ui::Draw` has the variant `PicturePart` too;
  `TextEngine::outline_quad` takes the parts a page gives as its last
  argument (`gogo_ui::picture_parts` reads them from the draw list);
  `Part` has the field `turns_about`, `Timing` the field
  `starts_again_every`, and `Easing::params` holds four numbers.
- `Outlines` has the field `accessibility_name`. The version stays 2:
  the name is a record a program built before skips.

Parked for one pass over speed at the end (GitHub's `perf` job, counts
of instructions, commit `2768dae` against the one before):
`slide_frame` 2992 to 3043 (+1.7 %), `leave_and_come_back` 111784 to
113404 (+1.45 %), `still_frame` 2369 to 2383 (+0.59 %),
`open_controls_page` +0.38 %. By function: `Runtime::tick` asks each
player whether it plays a picture, `Runtime::is_moving` looks at each
player where it asked whether the list is empty, `PageUi::frame`
compares one number, and a `Player` is 16 bytes larger to move. One
loop of `resolve_retained` was taken out after that run.

The job was red again at commit `81f8f60` against `b79ef60`:
`dock_drop` +0.38 %, `open_code_page` +0.27 %, `many_carets_down`
+0.26 %. By function the rise is in `memcmp` (13840530 to 14172671 in
`open_code_page`) and in parley's text shaping, which the compiler
built from other pieces in that build; no function of the picture code
is in the difference, and `Runtime::resolve_retained` fell from 139 to
121. Green at the next commit, `33ab5d1`, which it is compared with.

Red once more at `f6f9247` against `2f3474c`: `many_carets_down`
+0.26 %, `field_letter_typed` +0.24 %, both scenarios of typed text
that draw no picture.

Red at `012cb8a` against `f6f9247`: `start_program` 798062 to 813244
(+1.9 %), `color_code` +0.30 %. In `start_program` the rise is
`memcpy`, 92412 to 107538: `Pose` holds four more lists since that
commit, it is inside `OutlineDrawer` inside `TextEngine`, and a
program's start moves the `TextEngine` by value. Once a start, not a
frame. A fix to try: the drawer's `Pose` in a `Box`, or the
`TextEngine` made in place.

Red at `0e38201` against `86d0c29`: `slide_frame` 3043 to 3059
(+0.53 %), `leave_and_come_back` +0.32 %, `color_code` +0.26 %. In
`slide_frame` the rise is `Player::apply_at`, 118 to 129, and
`Easing::apply`, 44 to 50: since `easing=bezier(…)` an `Easing` holds
four numbers where it held two, and each step of an anim copies it. A
fix to try: the four numbers of a `bezier` kept beside the anim's
tracks, and a place in that list in the `Easing`.

Red at `9a56f5b` against `0e38201`: `dock_drop` 2222389 to 2230836
(+0.38 %), `open_code_page` +0.21 %; seven scenarios fell, `color_code`
by 0.92 %. In `dock_drop` the whole rise is `memcmp`, +8477, as at
`81f8f60`, and it fell by as much at `012cb8a`. Claude's reading, not
checked: the count of that function changes with where the build puts
the bytes it compares. No function of the picture code is in the
difference.

Red at `e19992e` against `9a56f5b`: `dock_drag_step` 541928 to 546744
(+0.89 %), and eight scenarios up by 0.2 to 0.3 %. In `dock_drag_step`
the rise is `gogo_ui::layout::LookCopy::diff`, +4732, whose text that
commit did not change; at the next commit, `f5a862f`, the scenario is
back at 542039. Red at `f5a862f` too: `dock_drop` +0.25 %, the scenario
whose `memcmp` count goes up and down from commit to commit. Claude's
reading, not checked: the compiler builds these two functions from
other pieces from build to build.

## If it is built all at once (Claude's proposal, 2026-12-24)

The user: "I'll likely build for ideal end case and all at once". The
table above stays the order inside that one build. What changes:

- **Joins the build:** SA10 (parts, the command that prints a file's
  motion, `easing=bezier(…)`); the bytes side of SA12 (limits on parts,
  lanes and points), since outlines version 2 is written once; SA13.1
  to SA13.4 (the user, 2026-12-24: "can we add those too?"), each with
  SVGs written for its check, since no file of the set uses them.
- **The outlines bytes are the part to get right the first time.**
  Everything else can change later without breaking a file.
- **SA2's timing runs inside the build**, on the OnePlus. It gates only
  SA11.
- **Stays out, each for want of a check:** SA11 until SA2's timing asks
  for it; `trim_start`, `trim_end` and `morph` as words a page writes;
  SA14, a trial that may fail on the OnePlus's GL; the Lottie reader
  (SA18), whose bytes SA5 makes ready.
- **Needed before the build starts:** the 69 example files in this
  repository. SA6's check counts them, and they are not here yet.

## Not checked, not measured

- No time or size in this file is measured, but SA2's one timing on a
  PC. What a redraw costs on a phone was not timed, and neither was the
  write of the picture's texture each frame.
- Nothing was run on a phone, and nothing was looked at in a window: the
  checks read pixels back from the GPU.
- Whether `usvg` keeps a group that only a `style=` marks as animated,
  and how it reads `transform-origin` and an inner `<svg>`. The animated
  elements of the set have no `id`.
- Whether a `repeat=forever` anim on a hidden node asks for frames
  today.
- Whether `vello_cpu` has fast paths on a 32-bit ARM CPU.
- Whether the `import` feature builds and runs on a phone.
- Whether `vello_gpu` runs on GL like the OnePlus's. Its docs list a
  WebGL2 renderer; no release state was confirmed.
- The second session's hot reload and pin tests were proposals, not
  things it had seen in this repository.

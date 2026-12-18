# Assets — the pictures, SVGs and sounds a TurboDot program carries, from the file a person edits to what the program loads (2026-12-17)

This file exists because a talk with the user on 2026-12-17 about icons
for Storvald's file tree (GT46 in [todo-gogo-tools.md](todo-gogo-tools.md))
grew into the design of how TurboDot imports a program's assets. It serves
the rule that a design point goes into a tracker the turn it is said, and
holds the whole agreed design and its build order in one place.

How it was produced: from that talk (the user's words are quoted in GT46)
and a read of what exists today: gogo's `Image` and its `res://` pictures
(`IMAGE_EXTS` and `HOST_PICTURE_EXTS` in `crates/gogo-ui/src/compile.rs`:
an `.svg` is named but neither read nor carried), TurboDot's picture
decoding (`crates/turbodot/src/pictures.rs`), its CPU first frame
(`crates/turbodot/src/cpu_frame.rs`, drawn with `vello_cpu`), gogo-wgpu's
two letter atlases (one channel, and color for color letters such as
emoji, `crates/gogo-wgpu/src/ui.rs`), and `cargo-turbodot`'s use of
`resvg` for app icons. Nothing was built or measured for it: every time
or size in it is a guess until measured.

Sources of truth: GT46 (the user's words and picks, word for word); the
claude.ai page "Storvald file icons" (the icon set the user picked: v4).

Statuses: <span style='color:red'>TODO</span> /
<span style='color:lightgreen'>DONE</span> /
<span style='color:deepskyblue'>DECIDED</span> /
<span style='color:orange'>LATER</span> (deliberate future work) /
<span style='color:gray'>CUT</span> (decided against).
Flip TODO→DONE keeping the original text; the resolution goes in an indented
sub-line.

## What the user decided (2026-12-17)

- **The file a person edits and what the program loads are apart.** An
  import step turns one into the other. It is one library: the build runs
  it (`cargo-turbodot`), and Storvald runs it live, for its previews of a
  project's pages and for opening a project's files. A shipped game does
  not carry it.
- **gogo names, TurboDot owns.** gogo names an asset (`res://…`), takes
  the few facts layout needs (its own size, whether it is outlines) and
  draws what it is given. TurboDot owns the import, the settings, packs,
  loading, the atlas and the CPU first frame.
- **An SVG is drawn as letters are.**
  - `usvg` reads it, at the import.
  - The program carries it as outlines in gogo's own compact format:
    fills only (an outline's stroke is turned into a filled shape at the
    import), transforms applied, solid colors, linear and radial
    gradients, see-through groups, clip shapes; with a version number.
    No SVG is read when a program starts.
  - `vello_cpu` (already in TurboDot) makes its pixels once for each
    picture and size it is shown at; they are kept in the color atlas
    next to letters, and drawn in batches as letters are, so thousands
    on screen stay cheap.
  - The CPU first frame shows those same pixels, so nothing moves or
    changes when the GPU takes over.
  - While a scale changes (a zoom), the nearest size made is stretched;
    the exact size is made once the scale is still.
- **Refused, with an error code that names the element and its line:**
  an SVG filter (blur, shadow, …) for now, and text in an SVG ("turn
  text into outlines in your editor"). The setting `svg = "picture"`
  makes pixels at the build with `resvg` instead, at the sizes it lists.
- **Blur and drop shadow soon, and small** (`feGaussianBlur`,
  `feDropShadow`, the offset, flood and composite chain Figma writes for
  a shadow): applied when the pixels are made, so they cost nothing per
  frame. A fast pass (large art shown first without its filter, its
  filter after) only if measuring shows a need: a loading rule, not an
  SVG feature.
- **Import settings live in one file kind**, `assets.toml` (name not
  final), at the project's root and in any folder:
  - each setting is decided on its own: the file's own entry, else the
    last matching rule of the nearest `assets.toml`, else the folders
    up, else TurboDot's default for the kind of file;
  - `cargo turbodot assets why <file>` and Storvald's import panel show
    each setting with the `file:line` it came from;
  - an unknown setting is an error with a code; a rule that matches no
    file is a warning.
- **Typed Rust names for assets**, as gogo's `NAMES` for boxes: a
  renamed or misspelled asset is a compile error.
- **Load groups in the first design:** `load = "start"`, `"lazy"` or a
  group's name (a level); a pack for each group; a start reads the index
  and what the first frame shows; a limit on GPU uploads a frame, so
  pictures that land late do not stutter a frame.
- **Storvald's file icons (GT46):** the v4 set, gogo's icon the G with a
  text caret; a folder's row keeps its arrow, drawn as an icon, then the
  folder's icon, closed or open; a todo file shows the checked box when
  all its items are done (100 %); the same icon in the tree, on the
  file's tab and in the Ctrl+P list.

## Milestones, in the order to build them

| id | scope | status |
|---|---|---|
| AS1 | **The SVG import, a library**: `usvg` reads an SVG into gogo's outline format; filters and text refused with error codes naming the element and its line; `svg = "picture"` makes pixels with `resvg` at the build | <span style='color:lightgreen'>DONE</span> 2026-12-17: `turbodot::import`, cargo feature `import`; strokes become fills and transforms are applied at the import; also refused, with codes: a mask (A0005), a pattern (A0006), a blend mode (A0007), a clip of shapes that overlap (A0008); `svg = "picture"` pixels are carried inside the outline file (`Command::Pixels`, one size per `picture_scales`) |
| AS2 | **Outlines drawn**: `vello_cpu` makes the pixels at the size shown, into the color atlas next to letters; the CPU first frame shows the same pixels; the zoom rule. A test draws a set of real SVGs both ways, AS1 then AS2 and `resvg`, and compares the pixels | <span style='color:lightgreen'>DONE</span> 2026-12-17: `gogo_text::outline_pixels`; curves flattened at 0.02 px (`vello_cpu`'s own 0.25 px made edges a third lighter); gradients mixed as `resvg` does; test `svg_pixels`: 23 SVGs at 3 scales, the largest difference over 3x3 pixels at most 32 of 255 (worst 24); the zoom rule: a picture last drawn only at other sizes stretches the nearest made, and one more frame makes its own |
| AS3 | **gogo carries an `.svg`** as it carries a PNG (out of `HOST_PICTURE_EXTS`): its own size from its view box, for `width=hug` and `aspect=natural` | <span style='color:lightgreen'>DONE</span> 2026-12-17: `.svg` joined `IMAGE_EXTS`; `HOST_PICTURE_EXTS` deleted; its own size is its `width` and `height`, or its `viewBox`, rounded, 1 at least |
| AS4 | **Storvald's file icons** (GT46): the 16 v4 icons word for word, an arrow icon in the set's gray (shown to the user first), the tree's rows, the tabs, the Ctrl+P list; Storvald's time to first paint measured before and after | <span style='color:lightgreen'>DONE</span> 2026-12-17: the 16 icons word for word, checked against the page; `arrow-closed.svg` and `arrow-open.svg` built before the user saw them (AS-R12); Storvald's start to its home page (`scripts/start-times.ps1`, 3 rounds of 11 starts, medians before → after): first paint, the CPU frame, 40, 40, 40 → 40, 39, 38 ms; on screen 43 → 42 to 43 ms; first GPU frame 416 to 418 → 410 to 412 ms; the home page shows no file icon |
| AS5 | **Storvald imports live**: the preview of a page that uses an SVG, and an `.svg` opened from a project | <span style='color:lightgreen'>DONE</span> 2026-12-17: a preview imports with the project's `assets.toml`; a refused SVG shows as the preview's problem with its `file:line` and its card; an opened `.svg` is drawn 256 px on its long side, its import settings beside it |
| AS6 | **Import settings**: `assets.toml` at the root and in any folder, the order a setting is decided in, `why` with `file:line`, error and warning codes, Storvald's import panel | <span style='color:lightgreen'>DONE</span> 2026-12-17: only a crate's `assets/` with an `assets.toml` at its top is an asset folder (no file: no folder, as before); tables `[[rule]] files = "…"` and `[file."…"]`; codes A0101 to A0106; `cargo turbodot assets why <file>`; the panel is a table beside an opened picture, each line a link to its `assets.toml` |
| AS7 | **Typed Rust names** for a program's assets | <span style='color:lightgreen'>DONE</span> 2026-12-17: `ui::assets::<folder>::<NAME>`: an `ImageKey` for a picture, `&[u8]` for a sound; two files with one name: A0106 |
| AS8 | **Load groups**: packs, the index read at a start, the limit on GPU uploads a frame | <span style='color:lightgreen'>DONE</span> 2026-12-17: the build's `PICTURE_LOADS` and `ui::load_groups::<NAME>`; `host.assets.load_group`, `unload_group`, `group_progress`, `Page::group_loaded`; frames upload a group's pictures within the 4 ms they give late pictures, one at least; the pack is the program's file, its index the build's tables (pack files of their own: AS12); `load` is not used for sounds (AS12) |
| AS9 | **Blur and drop shadow** in the outline format, applied when pixels are made | <span style='color:red'>TODO</span> (soon, small) |
| AS10 | **Pictures ready to load**: raw or GPU formats (BC7 on a PC, ASTC or ETC2 on a phone) instead of PNG decoding; pictures packed into atlas pages at the build, for sprites | <span style='color:red'>TODO</span> |
| AS11 | A fast pass for large art (shown first without its filter, or at a low resolution); GPU vectors for huge scenes that zoom each frame (`lyon`, `vello_hybrid`); sound import; text in an SVG | <span style='color:orange'>LATER</span> |
| AS12 | Pack files of their own, one per load group (a download in parts, art changed without a new program); `load` for sounds | <span style='color:orange'>LATER</span> (2026-12-17: `load` is now `loading` and `load_group`, AS-R13) |
| AS13 | After the user's look: `assets.toml` documented whole (`docs/assets.md`), its recipes in `docs/COOKBOOK.md`, Storvald's import table over each asset | <span style='color:lightgreen'>DONE</span> 2026-12-17: `docs/assets.md`, every example held by the docs test; four recipes (an SVG, a Rust name, a file's settings, a loading page), their Rust cut from the tour's new `forest` module and its `assets/`; Storvald's table, Setting, Value, Source, a source a path from the project's folder with its line, over the picture or a sound's note, just under the file's tab (CHANGED 2026-12-17 to TOML lines with what each does, AS-R14); `cargo turbodot assets why` names each `assets.toml` from the folder it runs in; a load group loads again after a renderer is made new (`PictureLoader::forget_requests`) |

The first build is AS1 to AS5: Storvald's icons end to end, with its time
to first paint measured. AS6 to AS8 come next, then AS9 and AS10.

## Decided while building, for the user's review (2026-12-17)

The user's go, 2026-12-17: "I'll be out for a bit, build all up to as8".
Claude decided these while the user was away; each waits for the user's
look.

- <span style='color:deepskyblue'>DECIDED</span> · **AS-R1: `assets/` is
  an asset folder only with an `assets.toml` at its top.** Without the
  file nothing changes: only the pictures a page names go into the
  program. Why: FanRust's `assets/` holds art it no longer shows, and
  every file of an asset folder goes into the program.
- <span style='color:deepskyblue'>DECIDED</span> · **AS-R2: `load =
  "start"` means "in the first frame that shows it, at the latest"**,
  not "decoded when the program starts". Why: decoding every picture at
  the start would make the first paint wait for pictures no page shows
  yet.
  - CHANGED 2026-12-17 (the user: "loading = \"eager\""): the setting is
    `loading = "eager" | "lazy"`, gogo's own words for an Image's
    `loading=`, same meanings (AS-R13).
- <span style='color:deepskyblue'>DECIDED</span> · **AS-R3: one pack,
  the program's file.** Pictures stay inside the program, as before; the
  system reads a picture's bytes when it is decoded, so a start reads
  none it does not show. Pack files of their own are AS12.
- <span style='color:deepskyblue'>DECIDED</span> · **AS-R4: a picture of
  a group no page asked for loads late**, as `loading=lazy`, with a line
  in the log, instead of an empty box or a held frame. An unloaded
  group's pictures leave the GPU once no live page shows them.
  - CHANGED 2026-12-17 (the user picked the separate setting, Claude's
    pick, which said so): such a picture loads as its own `loading`
    says, in the frame or late, still with the line in the log. A group
    no longer makes a picture late on its own.
- <span style='color:deepskyblue'>DECIDED</span> · **AS-R5: `load =
  "lazy"` and gogo's `loading=lazy` add up**: either makes a picture
  load late.
  - 2026-12-17: now `loading = "lazy"` in `assets.toml` (AS-R13).
- <span style='color:deepskyblue'>DECIDED</span> · **AS-R6: the page
  that asks hears `Page::group_loaded`**, at the start of the frame
  after the last upload, also when the group was loaded already. The
  program's state asks too (`AppHost::assets`) and hears nothing: it
  reads `group_progress`.
- <span style='color:deepskyblue'>DECIDED</span> · **AS-R7: more SVG
  refused** than the agreed filters and text: masks, patterns, blend
  modes, and a clip made of shapes that overlap (A0005 to A0008). Each
  says to keep the SVG as a picture (`svg = "picture"`).
- <span style='color:deepskyblue'>DECIDED</span> · **AS-R8: an SVG kept
  as a picture is still one outline file**, holding pixels at each of
  `picture_scales` (`Command::Pixels`): one road to draw a picture, the
  nearest size stretched.
- <span style='color:deepskyblue'>DECIDED</span> · **AS-R9: the zoom
  rule.** A picture drawn last frame only at other sizes is moving: it
  is stretched from the nearest size made, and one more frame makes its
  own size.
- <span style='color:deepskyblue'>DECIDED</span> · **AS-R10: Storvald
  draws an opened `.svg` 256 px on its long side**, with its import
  settings beside it as a table whose lines link to their `assets.toml`.
- <span style='color:deepskyblue'>DECIDED</span> · **AS-R11: asset error
  codes start with `A`**: A0001 to A0009 for SVGs, A0101 to A0106 for
  settings and names, in `docs/asset-errors.md`.
- <span style='color:deepskyblue'>DECIDED</span> · **AS-R12: the arrow
  icon**, drawn in the set's gray (`#8E98A8`, 1.5 wide, round ends):
  `arrow-closed.svg` points right, `arrow-open.svg` down. AS4 said to
  show it to the user first; it was built, and is shown in the summary.
  - APPROVED 2026-12-17 (the user: "GT46 - looks good").
- <span style='color:deepskyblue'>DECIDED</span> · **AS-R13: `loading`
  and `load_group` in place of `load`** (the user, 2026-12-17, asked
  "load = \"when_frame_needs_it\" instead of \"start\"? also is there ergo
  issue between the special group names and user-defined load group
  names?"; picked `loading = "eager"`, and wrote "load_group = \"forest\"?
  thoughts?"). `load = "forest"` shared one value between two words and
  every group's name: a typo (`"lasy"`) made a group, `start` and `lazy`
  could name no group, and a word added later would break a group of
  that name. `loading = "eager" | "lazy"` takes an Image's own words;
  `load_group = "forest"` is the code's word (`LoadGroup`,
  `load_groups::FOREST`, `host.assets.load_group`), where a bare `group`
  would clash with the atlas groups of AS10. `load_group = ""` puts a
  file in no group.
- <span style='color:deepskyblue'>DECIDED</span> · **AS-R14: the import
  table sits over the asset, just under its tab** (the user: "for each
  imported asset e.g. svg, have a small section on top, just under the
  asset with its import settings and souce (/x/y/z/assets.toml) as a
  table setting | value | source"). Read as: at the pane's top, under the
  file's tab; a picture shrunk to the pane can't have a box tight under
  it in gogo (a cap on a Column's stacking axis is G1002). Each kind
  shows only the settings that apply to it (`picture_scales` only for an
  SVG kept as a picture); a sound says no setting is used for it yet.
  For the user's look.
  - CHANGED 2026-12-17 (the user: "for the import settings table, let's
    change it to be text instead e.g. svg = "outlines" // <explanation
    what it does>. source: Turbodot default"; picked "Lines, `#`,
    links"): a line for each setting, `` `loading = "eager"` # ready in
    the first frame that shows it, never late. Source:
    /assets/assets.toml:5 ``, the source a link to its file. `#`, not
    `//`: `assets.toml` is TOML, so a copied line works pasted into one;
    no load group shows as `load_group = ""`, as `assets.toml` writes
    it. Found while writing the words (Claude): an SVG drawn as outlines
    never goes through the picture loader (the text engine draws it in
    the frame that shows it), so `loading` and `load_group` change
    nothing for it; it now shows `svg` alone, its line saying so, and
    `docs/assets.md` says so too.

# TurboDot asset error codes

Every error and warning TurboDot's import gives, by code: the import turns
a program's asset files (an SVG today) into what the program carries, at
the build and in Storvald's previews. The same list lives in code as
`turbodot::import::CODES`; a test keeps this file and that list matched,
so a code you see on screen is always findable here.

How to read an entry: the first line says what the message means, the
rest says how to fix it. Each message names the file and its line:
`assets/icons/save.svg:12: error A0002: …`.

Codes are grouped in bands: A00xx what an SVG holds, A01xx the import
settings (`assets.toml`).

## A0001 — a file the import can't read as an SVG

The file is not UTF-8 text, is not well-formed XML, or is XML that is not
an SVG the import can read (a size of zero, an element nested past the
limit). The message gives the reader's own words and the line it stopped
at. Open the file in a browser or an editor: one that can't show it
either has a damaged file; save it again from the program that made it.

## A0002 — an SVG filter, which the import does not draw yet

An element has a `filter` (`filter="url(#shadow)"`, or `filter:` in its
`style`): a blur, a drop shadow, or any other effect of `<filter>`.
TurboDot draws an SVG as outlines, and outlines have no filters yet; a
blur and a drop shadow are coming. Until then, either:

- remove the filter in your editor (Figma: the effect; Inkscape: Filters >
  Remove Filters), or
- keep the SVG as a picture: `svg = "picture"` for it in `assets.toml`
  draws it into pixels at the build, filter and all, at the sizes you
  list.

## A0003 — text in an SVG

The SVG has a `<text>` element. Text in an SVG is drawn with a font the
SVG names and the program would have to carry, and is laid out by rules
of its own, so the import refuses it. Turn the text into outlines in your
editor: in Inkscape, Path > Object to Path; in Figma, select the text and
Flatten (Ctrl+E); in Illustrator, Type > Create Outlines. The words then
draw exactly as you designed them, with no font.

## A0004 — a picture inside an SVG

The SVG holds an `<image>` (a PNG or a JPEG inside it, or a link to one)
or a `<foreignObject>`. Show the picture with an `Image` of its own,
beside or over the SVG's `Image`:

```gogo
View page {
    Layers badge width=64, height=64 {
        Image photo source="res://assets/face.png", width=fill, height=fill
        Image frame source="res://assets/frame.svg", width=fill, height=fill
    }
}
```

## A0005 — a mask in an SVG

An element has a `mask`. A mask shows a shape through the brightness or
the alpha of another drawing, which outlines do not hold. A mask that only
cuts a shape out is a clip: use a `clipPath` instead. For any other mask,
keep the SVG as a picture (`svg = "picture"` in `assets.toml`).

## A0006 — a pattern in an SVG

A shape is filled or stroked with a `<pattern>`: a small drawing repeated
like tiles. Outlines hold solid colors and gradients. Keep the SVG as a
picture (`svg = "picture"` in `assets.toml`), or draw the tiles as shapes.

## A0007 — a blend mode in an SVG

An element has a `mix-blend-mode` other than `normal` (`multiply`,
`screen`, …). Outlines draw every shape over the ones before it, as
`normal` does. Keep the SVG as a picture (`svg = "picture"` in
`assets.toml`), or flatten the blend in your editor.

## A0008 — a clip shape made of shapes that overlap

A `clipPath` holds two or more shapes that overlap, shapes with different
`clip-rule`s, or a shape that is clipped itself. Outlines hold one clip
shape for each group, made of the `clipPath`'s shapes put together, and
shapes that overlap can't be put together without changing what shows.
In your editor, join the clip's shapes into one path (Inkscape: Path >
Union; Figma: Union selection), and save again.

## A0009 — an SVG read by a program built without the import

A page shown while the program runs (a preview of a page the program was
not built with) names an SVG, and the program was built without
TurboDot's `import` feature, which turns an SVG into outlines. Add the
feature to the program's TurboDot line:

```toml
turbodot = { version = "0.7.0", features = ["import"] }
```

A program you ship does not need it: its build imports its pages' SVGs.

## A0010 — a PNG or JPEG file with no picture in it

The file is empty, was cut short, or is another kind of file with the ending
`.png`, `.jpg` or `.jpeg`. Save it again from the program that made it, or
name it after what it is.

## A0011 — a word of an SVG's own animation element the import does not read

The SVG moves with `<animate>`, `<animateTransform>`, `<animateMotion>` or
`<set>`, and the message names what the import does not read on one. What
it reads:

- `dur` as a time (`2s`, `500ms`, `1.5`, `01:30`), `repeatCount` as a
  number or `indefinite`, `repeatDur`, and `fill="freeze"`.
- `begin` and `end`: a time, or another animation's start or end
  (`a.end+1s`, `a.begin`, `a.repeat(2)`), or a list of them. Animations
  that start each other in a ring (`begin="0s; c.end"`) run again each
  time round.
- `begin` on an event (`click`, `mouseover+0.5s`, `indefinite`), when
  every animation of the file waits for that one event: the event is
  the start of the picture's clock, and the page plays the picture
  (`on:activate=play(…)` on a Button).
- `values`, or `from` and `to`, or `to` alone. `keyTimes`. `calcMode`:
  `linear`, `discrete`, and `spline` with `keySplines`.
- `<animateTransform>`: `type` `translate`, `scale`, `rotate` (about a
  point too: `"90 16 16"`), `skewX` and `skewY`, and `additive="sum"`.
- `<animateMotion>`: `path`, an `<mpath>`, or points in `values`, `from`
  and `to`. `rotate`: `auto`, `auto-reverse` or degrees. `calcMode`:
  `paced` and `linear`, with `keyPoints` and `keyTimes`.
- `href`, which names the element that moves by its id.

```svg
<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" width="24" height="24">
  <path d="M12 3a9 9 0 0 1 9 9" fill="none" stroke="currentColor" stroke-width="2">
    <animateTransform attributeName="transform" type="rotate"
                      from="0 12 12" to="360 12 12" dur="1s" repeatCount="indefinite"/>
  </path>
</svg>
```

Not read: a file where some animations wait for an event and others
start by themselves, or that waits for two events; an `end` on an
event; `by` and `accumulate="sum"`. An `additive="sum"` next to another
animation of the same element's transform: put one of the two on a
`<g>` around the element.

## A0012 — a value of an SVG's CSS animation the import does not read

The message names the value. What the import reads:

- `animation` and its longhands: a name, times in `s` or `ms`, a count or
  `infinite`, `normal`, `reverse`, `alternate`, `alternate-reverse`,
  `none`, `forwards`, `backwards`, `both`, and the curves `linear`,
  `ease`, `ease-in`, `ease-out`, `ease-in-out`, `cubic-bezier(…)`,
  `steps(…)`, `step-start`, `step-end`. Not `paused`.
- `transform`: `translate`, `translateX`, `translateY`, `scale`, `scaleX`,
  `scaleY`, `rotate`, `skewX`, `skewY`, `matrix`, with lengths in `px` or
  no unit and angles in `deg`, `rad`, `grad` or `turn`.
- `transform-origin`: lengths, percentages and `left`, `center`, `right`,
  `top`, `bottom`. `transform-box`: `view-box` or `fill-box`.
- `opacity`, `fill-opacity`, `stroke-opacity`: a number or a percentage.
- `stroke-dashoffset`: a number, with `px` or no unit.
- `fill`, `stroke`, `color`: a color written as `#hex`, `rgb(…)`,
  `hsl(…)` or a name, `none` or `transparent`, and `currentColor`,
  which is the `Image`'s `color=`. Not a gradient, in the keyframes or
  on the element itself. Not a color that a gradient's stop takes.
- A shape's own numbers, on the shape itself: `d` (as `path("…")`, each
  shape made of the same commands in the same order), `cx`, `cy`, `r`,
  `rx`, `ry`, `x`, `y`, `width`, `height`, `x1`, `y1`, `x2`, `y2`,
  `points`, and of its line `stroke-width` and `stroke-dasharray`
  (a list of numbers, not `none`).
- A rule's selector, when the rule holds an `animation`: a tag, `.class`,
  `#id`, and those inside each other (`g .dot`, `g > path`). Not
  `:hover`, not `[attribute]`.

## A0013 — an animation that changes a property the import does not move

The import moves an element's `transform`, `opacity` and
`stroke-dashoffset`, and changes its `fill`, `stroke`, `color`,
`fill-opacity`, `stroke-opacity` and a shape's own numbers (`d`, `r`,
`width`, `stroke-width` and the like). The `@keyframes` or the animation
element the message names changes another property, such as `filter` or
`visibility`. Remove that property from the animation, or show the
motion with those it reads.

## A0014 — an animation that names keyframes the SVG does not have

`animation: spin 1s` with no `@keyframes spin` in the SVG's `<style>`.
Usually a typo in one of the two names, or keyframes left in a CSS file
of the web page the SVG came from: an SVG file carries its own.

## A0015 — an animation on an element that is not drawn where it is written

The import moves an element that is drawn in its place in the file. It
refuses an `animation`:

- on the `<svg>` itself: put what moves in a `<g>` and animate that;
- inside `<defs>`, `<clipPath>`, `<mask>`, `<pattern>`, `<marker>` or
  `<symbol>`: animate the element that uses it.

## A0016 — more parts, tracks or keys than a picture may have

A picture holds at most 1024 elements that move, 4096 animations on
them, 4096 keyframes in one animation, and 32 functions in one
`transform`. The message says which count is over. A file past these
is most often an export of every frame as its own element: export the
motion as keyframes instead.

## A0101 — an `assets.toml` that is not TOML

The file can't be read as TOML: a quote not closed, a table named twice,
a value with no key. The message gives the reader's words and the line.
An `assets.toml` holds settings (`loading = "lazy"`), `[[rule]]` tables
and `[file."name"]` tables, as in this one:

```toml
loading = "lazy"

[[rule]]
files = "levels/forest/**"
load_group = "forest"

[file."hero.svg"]
svg = "picture"
```

Every setting, and where each is written: [assets.md](assets.md).

## A0102 — a name in `assets.toml` that is no setting

A key is not one of the settings: `svg`, `picture_scales`, `loading` and
`load_group` (and `files` in a `[[rule]]`). Usually a typo (`laoding`);
the message names the key and lists the settings. A name the import does not know would do
nothing, so it is refused instead.

## A0103 — a setting's value it does not take

- `svg` is `"outlines"` (drawn at the size shown, the default) or
  `"picture"` (pixels drawn at the build, for an SVG with a filter).
- `picture_scales` is a list of numbers above 0 and up to 16: the sizes
  an SVG kept as a picture is drawn at, times its own (`[1, 2]`, the
  default).
- `loading` is `"eager"` (decoded in the first frame that shows it, the
  default) or `"lazy"` (on a thread from its first show: it shows a frame
  or more later), the words of an Image's `loading=`.
- `load_group` is a group's name in lowercase letters, digits and `_`, a
  letter first (`"forest"`): the file loads with the group when a page
  asks for it. `""` puts it in no group. The build names each group in
  Rust in capitals, so two names that differ by case alone are one.

## A0104 — a `[[rule]]` or a `[file."…"]` written wrong

A rule needs `files = "…"`, a pattern of the files it is for, from the
folder of its `assets.toml`: `*` is any part of a name (`icons/*.svg`),
`**` any folders (`levels/**`). A `[file."hero.svg"]` names one file of
the folder of its `assets.toml`, and holds settings. The message says
which part is missing or is not a pattern.

## A0105 — a rule or a file's entry that matches no file

A warning: a `[[rule]]`'s `files` pattern, or a `[file."…"]` entry,
matches no picture or sound of its folder. A file was renamed or moved,
or the pattern is mistyped (`icon/*.svg` for `icons/`). The settings it
holds apply to nothing.

## A0106 — two files of `assets/` with one Rust name

Each picture and sound of `assets/` has a Rust name: its folders, then
its name without its ending, in capitals, each run of other characters
one `_` (`assets::icons::FOLDER_OPEN` for `icons/folder-open.svg`). Two
files of one folder came out with one name: `save.png` and `save.svg`,
or `save-as.png` and `save_as.png`. Rename one of them.

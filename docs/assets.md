# Assets: the pictures, SVGs and sounds a TurboDot program carries

An **asset** is a file a program shows or plays: a picture (`.png`,
`.jpg`, `.jpeg`, `.svg`) or a sound (`.mp3`, `.ogg`, `.wav`, `.flac`).
This page is about the folder they live in, `assets/`, and the file
that says how each one is brought into the program, `assets.toml`.

- [A program's asset folder](#a-programs-asset-folder)
- [Every asset has a Rust name](#every-asset-has-a-rust-name)
- [The settings](#the-settings)
- [Where a setting is written](#where-a-setting-is-written)
- [Which setting wins](#which-setting-wins)
- [SVGs are drawn as outlines](#svgs-are-drawn-as-outlines)
- [Load groups load a level's art together](#load-groups-load-a-levels-art-together)
- [Errors and warnings](#errors-and-warnings)

## A program's asset folder

Say your game shows a coin. A page names it,
`Image coin source="res://assets/coin.png"`, and the build puts the file
into the program. Now your Rust code wants the same coin for a row of a
list. It writes the path as text, `"res://assets/coin.png"`. Someone
renames the file to `gold.png`: every page that names it stops the
build, but the text in your code still compiles, and the row shows an
empty place.

An `assets.toml` at the top of the crate's `assets/` folder fixes this.
It makes `assets/` the program's **asset folder**:

- every picture and sound in it goes into the program, named by a page
  or not;
- each one gets a Rust name, checked when the program is built;
- the file holds settings for how each one is imported.

```text
my_game/
    Cargo.toml
    build.rs
    assets/
        assets.toml                 makes `assets/` the asset folder
        coin.png                    ui::assets::COIN
        icons/star.svg              ui::assets::icons::STAR
        levels/forest/tree.png      ui::assets::levels::forest::TREE
        music/Main Theme.mp3        ui::assets::music::MAIN_THEME
```

An empty `assets.toml` is enough. The build script's `turbodot` line
needs the cargo feature `import`, which reads the folder and its SVGs:

```toml
[build-dependencies]
turbodot = { version = "0.7", default-features = false, features = ["import"] }
```

Without an `assets.toml`, `assets/` is a folder like any other: only the
files a page names go into the program, and none gets a Rust name. A
folder that holds a file named `.ignore` is left out, with everything in
it: art that isn't ready to ship.

## Every asset has a Rust name

The build writes a module for each folder and a constant for each file,
inside the module your build script's pages are in (`ui` below):

- a folder's module is its name in lowercase (`levels::forest`);
- a file's constant is its name without its ending, in capitals
  (`TREE`);
- each run of characters that are not letters or digits becomes one
  `_`: `Main Theme.mp3` is `MAIN_THEME`;
- a name that starts with a digit gets a `_` first (`2d.png` is `_2D`),
  and a word Rust keeps for itself an `r#` (a folder named `type` is
  `r#type`).

A picture's constant is its `ImageKey`, what an Image's `source` takes.
A sound's is its bytes, a `&'static [u8]`. The tour's forest page shows
the star its code names:

```rust
fn loaded(&mut self, host: &mut Host<AppState>) {
    host.ui.runtime.set_prop(ui::forest_page::NAMES.badge, prop::SOURCE, ui::assets::icons::STAR);
}
```

Rename `star.svg`, and this line stops the build. Two files of one
folder whose names differ by their ending alone (`save.png` and
`save.svg`) would have one name: that is error A0106.

## The settings

| Setting | For | Values | Default |
|---|---|---|---|
| `svg` | SVGs | `"outlines"` or `"picture"` | `"outlines"` |
| `picture_scales` | SVGs kept as pictures | a list of numbers above 0, up to 16 | `[1, 2]` |
| `loading` | pictures, not SVGs drawn as outlines | `"eager"` or `"lazy"` | `"eager"` |
| `load_group` | pictures, not SVGs drawn as outlines | a group's name, or `""` | in no group |

- **`svg`** says how an SVG is carried. `"outlines"`: as its shapes,
  drawn at the size a page shows it, sharp at any size (see [SVGs are
  drawn as outlines](#svgs-are-drawn-as-outlines)). `"picture"`: as
  pixels the build draws with `resvg`, for an SVG with what outlines
  don't draw yet, such as a blur.
- **`picture_scales`** says which sizes `svg = "picture"` draws, times
  the SVG's own size. `[1, 2]` draws a 24 by 24 icon at 24 and at 48
  pixels; a page shows the nearest, stretched to its box.
- **`loading`** says when a page that shows a picture gets its pixels,
  with the words an Image's `loading=` uses. `"eager"`: decoded in the
  first frame that shows it, so it is never late. `"lazy"`: decoded on a
  thread from that frame on, so a page full of pictures holds no frame,
  and each one shows a frame or more late. Either an Image line's
  `loading=lazy` or the file's `loading = "lazy"` makes it lazy.
- **`load_group`** puts the picture in a **load group**: pictures a page
  loads ahead together and frees together, like a game's level (see
  [Load groups](#load-groups-load-a-levels-art-together)). A name is
  lowercase letters, digits and `_`, a letter first. `""` puts the
  picture in no group, for one file in a folder whose group is set
  higher up.

A sound uses no setting yet: the program plays it from its own file,
read a piece at a time.

## Where a setting is written

An `assets.toml` can sit at the top of `assets/` and in any folder
inside it. Each one writes settings in three places:

```toml
# At the top: every file of this folder and the folders in it.
loading = "lazy"

# A rule: the files its pattern matches, from this folder.
[[rule]]
files = "icons/*.svg"
loading = "eager"

# One file's own entry, by its path from this folder.
[file."icons/sky.svg"]
svg = "picture"
picture_scales = [1, 2, 3]
```

A rule's `files` is a pattern: `*` is any part of one name (`*.png`,
`icons/*.svg`), `**` any number of folders (`levels/**`), `?` one
character, `{a,b}` either word. A folder of its own can hold its own
`assets.toml` instead of a long pattern at the top:

```toml
# assets/levels/forest/assets.toml
load_group = "forest"

[file."sky.png"]
loading = "lazy"
```

## Which setting wins

Each setting of a file is decided on its own, by the first of these
that writes it:

1. the file's own `[file."…"]` entry;
2. the last `[[rule]]` that matches it, in the nearest `assets.toml`;
3. the settings at the top of that `assets.toml`;
4. the same, in the `assets.toml` of each folder up to `assets/`;
5. TurboDot's default.

So a folder can change one setting and keep its parent's others. With
the two files above, `levels/forest/sky.png` is `loading = "lazy"` from
its own entry, and in the group `forest` from its folder's top line.

Settings written far from a file act at a distance, so each one can be
traced to its line. `cargo turbodot assets why` prints a file's
settings, each with the `file:line` it came from:

```text
$ cargo turbodot assets why assets/levels/forest/sky.png
svg = "outlines"    (TurboDot's default)
picture_scales = [1, 2]    (TurboDot's default)
loading = "lazy"    (assets/levels/forest/assets.toml:5)
load_group = "forest"    (assets/levels/forest/assets.toml:2)
```

Storvald shows the same above a picture or a sound you open from a
project, a line for each setting that applies, with what it does and
its source, a link to its file. Each line is TOML, so you can copy it
into an `assets.toml` and change it there:

```text
loading = "lazy" # decoded on a thread, so it shows a frame or more late. Source: /assets/levels/forest/assets.toml:5
```

An SVG drawn as outlines shows no `loading` or `load_group`: no picture
loader decodes it, the text engine draws it in the frame that shows it.

## SVGs are drawn as outlines

With `svg = "outlines"`, the build reads the SVG (with `usvg`) into
outlines: its shapes, each with its fill, in gogo's own small format.
The program carries no SVG reader. When a page shows the picture,
TurboDot draws its pixels at that exact size (with `vello_cpu`), into
the texture that holds letters, so a hundred icons cost about what a
hundred letters do. The first frame, which the CPU draws before the GPU
is ready, shows the same pixels.

```gogo
Image star source="res://assets/icons/star.svg", width=48, height=48
```

Outlines hold shapes and strokes (a stroke becomes a filled shape),
solid colors, linear and radial gradients, see-through groups, and clip
shapes. An SVG's own size, what `size=hug` and `aspect=natural` read, is
its `width` and `height`, or its `viewBox` when it has none.

The build refuses what outlines don't draw, with a code that names the
element and its line: a filter (A0002), text (A0003), a picture inside
(A0004), a mask (A0005), a pattern (A0006), a blend mode (A0007), and a
clip made of shapes that overlap (A0008). Each one says what to do:
flatten it in your editor, or keep the SVG as a picture with
`svg = "picture"`.

## An SVG that moves

An SVG with CSS animation keeps its motion through the import. A page
plays it with one word:

```gogo
View page {
    Image spark 48x48, source="res://assets/spark.svg", color=#D97757, is_playing=true
}
```

To play it once or from code, name the Image in an anim:
`anim think for=spark`.

What the import reads:

- `@keyframes` in the SVG's `<style>` that change `transform`,
  `opacity` and `stroke-dashoffset` (a line that draws itself, with
  `pathLength` too), and `animation` (or its longhands) on an element,
  in its `style` or in a rule for a tag, `.class` or `#id`.
- `@keyframes` that change `fill`, `stroke`, `color`, `fill-opacity`
  and `stroke-opacity`. Two colors mix in Oklab, as every color of gogo
  does: halfway from red to blue is not a browser's purple. An element
  in `currentColor` goes from the `Image`'s `color=` to a written color
  and back.
- `@keyframes` that change a shape's own numbers: `d` (two shapes made
  of the same commands), `r`, `cx`, `cy`, `rx`, `ry`, `x`, `y`,
  `width`, `height`, and of its line `stroke-width` and
  `stroke-dasharray`.
- Each animation's length, delay (below zero too), count or `infinite`,
  direction, fill mode, and curve: `linear`, the `ease` family,
  `cubic-bezier(…)`, `steps(…)`.
- SVG's own animation elements: `<animateTransform>`, `<animate>` and
  `<set>` for `opacity`, `stroke-dashoffset`, the colors, their
  opacities and a shape's numbers, and `<animateMotion>` along a path,
  with `rotate="auto"`. They may start each other (`begin="a.end"`),
  also in a ring that runs again and again.
- Animations that all wait for one event (`begin="click"`): the page
  starts such a picture, with `on:activate=play(…)` on a Button.
- `transform-origin`, and `transform-box: fill-box`.
- `vector-effect="non-scaling-stroke"` on a line in an element that
  moves: the line is as wide however the element grows.
- `currentColor`: the Image's `color=`.
- `aria-label` on the `<svg>`: what a screen reader says for an Image
  that shows the file and has no `accessibility_name=` of its own. An
  SVG kept as a picture keeps it too.

What it refuses, each with a code, the file and the line: a word of
SVG's own animation elements it does not read, such as `by`, or a file
where one animation waits for a click and another starts by itself
(A0011), a CSS value it does not read (A0012), an animation that changes
another property, such as `filter` (A0013), a name with no
`@keyframes` (A0014), and an animation on the `<svg>` itself or inside
`<defs>` (A0015).

Each element that moves becomes a part of the picture, and the program
draws the whole picture again each frame it plays, at the size shown.
Small pictures are cheap. Nothing is drawn while the Image is hidden or
the anim is not playing.

The build warns of an Image that shows such an SVG and that no anim
plays (G4006): it would show the picture still.

### A page places the parts of an SVG

Each element with an `id` is a part of the picture, whether the file
moves it or not: a `<g>`, a `<path>`, a `<circle>`, an `<ellipse>`, a
`<rect>`, a `<line>`, a `<polyline>`, a `<polygon>` or a `<use>`. A
page fades, turns, sizes and moves a part by its `id`:

```gogo
anim wave {
    spark.part.rays.rotate from=0, to=90, duration=0.6
}
View page {
    Button turn on:activate=play(wave) {
        Image spark 48x48, source="res://assets/spark.svg", part.core.opacity=0.5
    }
}
```

- The words: `opacity`, `rotate` in degrees, `scale`, `scale.x`,
  `scale.y`, and `translate.x` and `translate.y` in the SVG's own
  units.
- A part turns and grows about the middle of its own box, or about the
  point its `transform-origin` writes.
- Where the file's own animation moves the part, the page's `rotate`,
  `scale` and `translate` take the place of that move, and the page's
  `opacity` of that fade.
- An `id` that is no plain word of gogo goes in quotes, as the SVG
  writes it: `part."left-eye".opacity=0.5`, `part."Vector 1".rotate`.
- The build warns of an `id` the file does not have (G4008).
- An Image takes 64 such words at most, and parts sit up to 16 inside
  each other. Elements inside `<defs>`, a clip or a mask are no parts.

`cargo turbodot assets motion` prints what the import read of a file's
animation:

```text
$ cargo turbodot assets motion assets/icons/spinner.svg
24 x 24: plays without end, the same again each 0.9 s from 0 s on
line 1:
  transform: 0.9 s a run, without end, 2 keys
```

**Asking a chat or a tool for such an SVG?** Give it these lines:

```text
One SVG file, no script, no <text>, no filter, no mask, no <image>.
width, height and viewBox on the <svg>.
Lines and shapes in currentColor.
Motion as CSS in a <style>: @keyframes that change transform, opacity and
stroke-dashoffset only, and animation on the element that moves. No <animate> elements.
transform-origin in px on each element that turns or grows.
```

## Load groups load a level's art together

A forest level has 80 pictures. The first frame that shows the forest
decodes all of them, and the game freezes for a moment as the level
opens. Marking them `loading = "lazy"` fixes the freeze, but then the
trees pop in one by one.

A load group loads them ahead, behind a loading page, and frees them
when the level ends. Put the pictures in a group:

```toml
# assets/levels/forest/assets.toml
load_group = "forest"
```

The build names the group in Rust, in capitals: `ui::load_groups::FOREST`.
A page asks for it, shows how far it is, and opens the level once it is
loaded:

```rust
fn loaded(&mut self, host: &mut Host<AppState>) {
    host.assets.load_group(FOREST);
}

fn frame(&mut self, host: &mut Host<AppState>, _dt_sec: f32) {
    let progress: GroupProgress = host.assets.group_progress(FOREST);
    if self.shown != Some(progress) {
        self.shown = Some(progress);
        host.ui.set_text(ui::forest_loading_page::NAMES.progress, &format!("{} of {} pictures", progress.loaded, progress.total));
    }
}

fn group_loaded(&mut self, host: &mut Host<AppState>, _group: LoadGroup) {
    host.nav.go(ForestPage);
}
```

- **`host.assets.load_group(group)`** decodes the group's pictures on a
  thread. Each frame then puts them on the GPU for a few milliseconds,
  one at least, so pictures that land never hold a frame. Frames keep
  coming while a group loads.
- **`Page::group_loaded`** is heard by the page that asked, at the start
  of the frame after the last picture is on the GPU. A page that asks
  for a group already loaded hears it too.
- **`host.assets.group_progress(group)`** says how many of the group's
  pictures are ready, of how many (`loaded`, `total`, `fraction()`),
  for a loading bar.
- **`host.assets.unload_group(group)`** frees each of the group's
  pictures that no page shows, at the next frame. The others go with
  the last page that shows them.
- A page that shows a picture of a group nobody asked for still gets it,
  as its `loading` says, and the log names the group, so a missing
  `load_group` call is easy to find.
- An SVG drawn as outlines is ready at once: its pixels are made at the
  size a page shows it.

Every picture stays inside the program's file. The system reads a
picture's bytes when it is decoded, so a start reads only what its
first frame shows.

## Errors and warnings

The asset codes start with `A`. Each one has an entry in
[asset-errors.md](asset-errors.md) that says what it means and what to do:
A0001 to A0009 for SVGs, A0101 to A0106 for `assets.toml` and Rust
names. A rule, or a file's entry, that matches no file is a warning
(A0105): a file was renamed and its setting stayed behind.

## What you can do now

- Put an `assets.toml` at the top of `assets/`, and every file in it has
  a Rust name the build checks.
- Show an SVG with an Image, sharp at any size.
- Change how one file, a folder or a pattern of files is imported, and
  see where each setting came from with `cargo turbodot assets why`.
- Load a level's art behind a loading page with a load group, and free
  it when the level ends.

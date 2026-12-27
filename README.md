# Storvald

**AI-first creative environment.**

![Storvald, the AI-first IDE and agent environment, stands on TurboDot, the app and game engine, and Gogo, the declarative UI](docs/img/storvald_overview.svg)

| Part | What it is | 
|---|---|
| **Storvald** | Capable AI-first creative environment for unslop games and apps | 
| **TurboDot** | App and game engine where AI can prove that its changes work. Headless, deterministic, high-performance, powered by 80s simplicity. Built for agents. |
| **[Gogo UI](#gogo)** | Declarative UI with immediate-mode performance. Ready on crates.io: `gogo-ui`, `gogo-text` and `gogo-wgpu`, and shipping in production apps.|

Gogo UI is published and in production use. TurboDot and Storvald are in development: TurboDot is on
crates.io, and its API changes between versions.

## Getting Started

Build Storvald from code, on Windows, Linux or macOS:

```text
git clone https://github.com/nokola/storvald
cd storvald
cargo run --release -p storvald
```

### Run the examples

In the same folder:

```text
cargo run --example tour
```

| Example | Shows |
|---|---|
| `tour` | TurboDot's recipes, a page each, opened from a list |
| `notes` | Small notes app, for a PC and for Android |
| `widgets` | Widgets with code of their own |
| `world` | 3D cube under a page's buttons |
| `backdrop` | One board drawn behind several pages |
| `ads` | Ad banner in a page |
| `inside` | Other programs running inside one window |
| `window` | Gogo page in a window, with no TurboDot |

Each is a folder in [examples/](examples).

Storvald aims to be a capable AI-first creative environment for unslop games and apps.

Unlike previous-era editors optimized for 90% human involvement, Storvald embraces **AI-first with strong checks**, **quality assurances**, and workflows to create **higher quality, less slop output** with **efficient token use**.

Traditional game engines assume a person working in a visual editor. They present multiple ways of achieving the same result, and while easy to understand for humans, can lead to AI confusion and AI slop.

Because of these choices, Storvald does not try to be another IDE. You can read and edit every text file in it, with the keys you know from VS Code, and see a `.gogo` page change as you type. For git diff, debugging or refactoring, use any tool of your preference. Storvald focuses on UIs and workflow for improving outcomes when using AI.

To build Storvald from its sources and work on it, with Claude inside it, see [CONTRIBUTING.md](CONTRIBUTING.md).


# TurboDot

TurboDot is the underlying app/game engine. Its goal is to make it easy for AI to "take the right route" and reduce duplication (less tokens), while building on high-performance Rust libraries for fast execution.

TurboDot is being built so that an agent works with the engine directly and creates quality code:

- **Project as data.** Agent reads and changes typed entities,
  resources and properties. 
- **Deterministic runs.** Game state can be replayed. Bugs are easier to reproduce and deterministic.
- **Tests with no window.** Simulation frames run with no
  editor open.
- **Answers to "why".** Why a collision happened, which system used the
  frame time, why an entity changed state.
- **Performance budgets.** Slowdowns caught early before it shows in play.


---

# gogo

A declarative UI language for apps and games, written for people and for AI
assistants. `.gogo` files describe a view: its controls, how they are laid
out, how they look in each theme, and how they move.

```gogo
View hello {
    Column menu halign=center, valign=center, spacing=12 {
        Label title text="Hello from gogo", font_size=24
        Button startButton text="Start", min_width=160, min_height=44
    }
}
```

The language crate, `gogo-ui`, does the middle of a UI. It compiles a page
(at build time, into static data), lays it out for a screen size, takes
touches and keys, and answers with a list of draw commands. 

It owns no window and no GPU. It depends on two crates by default: `gogo-edit`, ours, the text a person types in, and `pulldown-cmark`, which reads Markdown (the `markdown` feature, on by default). The program that hosts it
measures text and paints the commands. Two more crates here do those two ends for a host that wants them:
`gogo-text` measures and shapes text, and `gogo-wgpu` paints the commands
with wgpu. Neither owns a window either, so the three fit inside an app, a
game engine or headless test.

## Design goals

Every decision about the language is measured against these:

- **Easy to understand, easy to write, easy to find.** A `.gogo` file read
  six months later still makes sense. Both for AI and humans.
- **Rust-inspired.** Every construct is announced by a keyword, one keyword
  per concept, hidden semantics made visible, shorthand allowed only as
  defined sugar.
- **Reliable for AI.** Every mistake is a numbered diagnostic with a
  teaching entry, and every example in the docs is compiled by the tests.

### Performance
Performance is achieved by combining an "immediate-like" retained UI - every .gogo file is compiled to high-performance rust code during build. This means startup does not pay any cost for parsing, validation, or allocation since controls live in arena-like memory.

- **Fast rendering**: ~1000 FPS for medium-size UIs on a 2014 phone (OnePlus One)
- **Fast startup**: UIs are precompiled into an array/arena - reducing startup costs to milliseconds even for heavy UIs with lots of nested controls
- **Low allocation** and **instant UI switches** on hot paths

### Compatibility
- **Cross-platform**: Shipped in production apps for Android and Windows. Not yet on iOS, but likely supports it.
- Wgpu: OpenGL ES 3, Vulkan, Metal, DirectX, or any other renderer that can run typical UIs. 
- Optimized for low-end and high end devices, through dedicated shaders.


### Developer (and AI) Ergonomics
- **Hot reload** gogo files in dev builds using `hot-reload` cargo feature.
- **Instructive errors** inspired from Rust error messages point not only where, but often how to fix an issue.
- **Extensive how-to and guides** in `docs/COOKBOOK.md` and sample .gogo code for every feature in `docs/cards/`
- Easy animations, portrait/landscape, screen sizes, and common situations solved.
- Used in shipped production apps.

## Units

Lengths in gogo are human-centered: a page is laid out in a unit sized for
the eye, and a drag is measured in a unit sized for the hand. In Rust each
unit is a type of its own (`Epx(12.0)`), so a length handed where another
unit is asked does not build.

| Unit | What one is | Where it is used |
|---|---|---|
| `Epx` | An effective pixel, sized for the eye: it looks about the same size on every screen. | Layout: every length in a `.gogo` file (`width=120`) and in a page's code. |
| `Mpx` | The motor unit, sized for the hand. A finger is the coarser pointer: TurboDot counts its travel 5.1 times a mouse's. | How fast a pointer moves: a stroke's speed. |
| `Px` | A device pixel: one dot of the screen. | Textures, the renderer, the text engine. |
| `Dp` | The OS's density unit: Android's dp, a desktop's logical pixel. | What the OS reports: a notch's height, an ad's size. |

The sums, the scales between units and the shapes (`RectEpx`, `PointPx`)
are in `docs/REFERENCE.md`, "Units in code".

## Try it

```text
cargo run -p gogo-ui --example first_page
```

This compiles the page above, lays it out for a 360 x 640 screen, and prints
where each control landed and the three draw commands that paint it. The
source is [crates/gogo-ui/examples/first_page.rs](crates/gogo-ui/examples/first_page.rs).

To see a page on screen:

```text
cargo run --example window
```

This opens a window with a title, a counter and a button; a click on the
button counts. 

While the example above runs, open
[examples/window/ui/hello.gogo](examples/window/ui/hello.gogo), change a
color or a text and save: the window follows within a quarter of a second,
and a mistake prints its diagnostics and keeps the last good page. 

Source, [examples/window/src/lib.rs](examples/window/src/lib.rs), contains the whole host: a window, a GPU device, frame loop, and tap handling.


## What is here

| Path | What |
|---|---|
| `crates/gogo-ui` | the language: lexer, parser, compiler, layout, input, draw list, hot reload, Markdown. Pure Rust; depends on `gogo-edit` and, for Markdown, on `pulldown-cmark`, which can be turned off. |
| `crates/gogo-edit` | the text a person edits, with no window: carets, undo, the commands of a code editor, the colors of 24 languages. Measured by VS Code's own test cases. |
| `crates/gogo-text` | text for a gogo UI: measures and shapes it and rasterizes glyphs into two atlases, each big glyph by itself (parley + swash). No GPU, no window. |
| `crates/gogo-wgpu` | draws a gogo draw list with wgpu, into a render pass the host began. No window. |
| `examples/window` | a page in a window, reloaded when its file is saved: the three crates together |
| `assets/Fonts` | Roboto, for the tests and the example. gogo itself ships no font. |
| `docs/gogo-spec.md` | grammar and design rules |
| `docs/REFERENCE.md` | everything, organized for lookup |
| `docs/COOKBOOK.md` | recipes: "How do I ...?" |
| `docs/cards/` | one short card per control, and for most keywords and properties |
| `docs/gogo-errors.md` | one teaching entry per diagnostic code, with a checked wrong-and-fixed example for the common ones |
| `docs/gogo-design.md` | how the crate works inside |
| `docs/examples/` | the sample project the docs speak about: a shared theme, a guided tour in one file, and `host_tour.rs`, the host program the docs' Rust examples of gogo are cut from |
| `examples/tour` | the TurboDot program the docs' Rust examples of TurboDot are cut from, with a test for each recipe. `cargo run --example tour` opens its pages in a window |
| `docs/design/` | notes from when the language was designed; history, not reference |
| `vscode/` | the VS Code extension: syntax colors, comment toggling, brackets |
| `scripts/test-packages.sh` | packs each crate the way crates.io gets it and runs its tests from the package |
| `scripts/name-test-failures.sh` | reads a `cargo test` output and writes each failing test as an error note on the GitHub run, which anyone can read (the run's log only the repository's admins can) |

## The examples in the docs are compiled

`cargo test` runs every gogo example in this README, the spec, the
reference, the cookbook, the cards and the error entries through the
compiler (`crates/gogo-ui/tests/docs_examples.rs`). A snippet that is not a
whole page is put inside a `View` first. A word after the code fence's
language marks an example that is held to a different account:

- `partial`: the example leans on something outside itself, such as a node
  from an earlier snippet. Only its grammar is checked.
- `error=G1234`: the example shows a mistake on purpose, and the compiler
  must refuse it with that code.
- `warning=G1234`: the example compiles, and the compiler must give that
  warning.

The Rust examples are checked too. A block tagged `rust` is cut, line for
line, from one of two programs the tests compile and run:
`docs/examples/host_tour.rs`, a small host program, for gogo with a host
of your own, and `examples/tour`, for a TurboDot program and for calls
that use the names a build writes. `rust partial` marks the few that
nothing checks; each says so beside it.

## Status

gogo was taken out of the FanRust application, where it draws every page of
a shipping Android app. It began as an addon for the Godot engine, and the
docs were first written for that one. They describe the Rust crate now;
where the addon behaved differently in a way worth knowing, the text says
so.

`gogo-text` and `gogo-wgpu` came out of the same app in November 2026.
The comments of `crates/gogo-ui` still name that app's notes in places.

## License

Licensed under either of

- Apache License, Version 2.0 ([LICENSE-APACHE](LICENSE-APACHE))
- MIT license ([LICENSE-MIT](LICENSE-MIT))

at your option.

Unless you explicitly state otherwise, any contribution intentionally
submitted for inclusion in this work by you, as defined in the Apache-2.0
license, shall be dual licensed as above, without any additional terms or
conditions.

The fonts under `assets/Fonts` are Google's Roboto, under the Apache
License 2.0.

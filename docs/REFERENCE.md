# Gogo Language Reference

Lookup reference for the Gogo UI language (v1).
Docs map: **[examples/tutorial.gogo](examples/tutorial.gogo)** — the language
in one commented file · **[COOKBOOK.md](COOKBOOK.md)** —
task-oriented recipes · **REFERENCE.md** (this file) — everything, organized
for lookup · **[gogo-spec.md](gogo-spec.md)** — formal grammar and design
rules.

Main goals (every language decision is measured against these): **easy to
understand, easy to write, easy to find — ergonomic, readable 6 months
later**; **Rust-inspired**: every construct keyword-announced, one keyword
per concept, hidden semantics made visible, shorthand legal only as defined
sugar.

## Vocabulary

The whole surface, one name per concept (D83 — framework-neutral; an old
WPF spelling is an unknown type: G7011, with the nearest gogo names):

| gogo | Use for |
|------|---------|
| `View` | the file's root: the screen. Defaults: no background + fill both axes (file props win) |
| `Row` / `Column` | stacking on x / y |
| `Grid` | shared tracks and spans across rows (see Grid) |
| `Tiles` | unit-lattice mosaic — cells flow and wrap (see Tiles) |
| `Flow` | wrap-to-next-line (+`orientation=`); hugging, it is as wide as its widest wrapped row |
| `Layers` | z-stack; max-child minimum; input-transparent |
| `Panel` | styled box + padding (blank canvas until told) |
| `Scroll` | touch-pannable scrolling (see Scroll) |
| `gap` | space in a stack: `gap 8`, `gap fill` — structure word, never named |
| `Label` | display text; with `text=rich"…"`, a sentence whose words take formats (see Rich text in a `.gogo` file) |
| `Run` | inside a Label: the format a sentence's `[words](name)` take — takes no room, draws nothing of its own; with `on:activate=` or `url=` a press on the words presses it |
| `Input` | single-line text entry |
| `Image` | bitmaps; Uniform fit, centered box (see Image) |
| `Rectangle` | one cheap solid fill — guaranteed |
| `Circle` | discs and rings; radius self-derives from the box |
| `Arc` | ring segments: `thickness=` strokes, `from=`/`sweep=` degrees |
| `Gradient` | generated gradient fills (see Gradient) |
| `Surface` | a box the program's code draws: a picture it hands over, draw commands it writes, or GPU draw calls of its own (see Surface) |
| `Button` | press / toggle |
| `Radio` | one-of-N inside `choice { }`; a body makes it TEMPLATED (see choice) |
| `DropDown` | a `choice` in the room of one: shows the row picked, opens the list of all of them (see DropDown) |
| `Check` | independent on/off; a body makes it TEMPLATED (see choice) |
| `Slider` | value drag |
| `Splitter` | the bar between two panes of a `Row` or a `Column`, dragged to give one more room (Properties § Splitter) |
| `Divider` | a thin line between the boxes of a `Row`, a `Column` or a `Toolbar`: down in a Row, across in a Column (Properties § Divider) |
| `Dock` | a page's panes, which a person arranges: bars between them, tabs where panes share a place (see Dock) |
| `Pane` | one pane of a `Dock`, in its `layout` block; holds what the pane shows |
| `Toolbar` | a row of tools: laid out as a `Row`, each tool in its middle; one stop of Tab, the arrows go from tool to tool; `overflow=more` or `wrap` says where the tools that do not fit go (see Toolbar) |
| `TitleBar` | the row of a page that is its window's title bar: laid out as a `Row`; its free room moves the window (see TitleBar and WindowButton) |
| `WindowButton` | a button of a `TitleBar` that minimizes, maximizes or closes the window: `action=` says which, with no code (see TitleBar and WindowButton) |
| `Toggle` | the on/off switch; its knob glides to the other end in 0.12 s, or by the bare `transition` line in its block (`duration=0` jumps) |
| `List` | selection over a `repeat`'s items — self-scrolling (see List) |
| `ListItem` | a List row's root — the selectable/focusable/tappable unit (only there, G9013) |
| `choice` | the one-of-N scope around Radios — structure word, erased at build |
| `repeat` | N children from data, reconciled by key (see Repeat) — structure word; its rows lay out as children of the repeat's parent |
| `empty` | a repeat's zero-items content, first in its body |

Structure words (`row`, `skip`, `gap`, `choice`, `repeat`, `empty`, `slot`,
`seat`) are lowercase — **capitalized = an addressable node (nameable,
stylable, animatable); lowercase = structure**. Structure is never named,
with four deliberate exceptions that need an address: `choice` (its name
is the handler its `Change` event names), `repeat` (the `set_items`
target), `slot` (the region a fill block names) and `seat` (where a `when`
moves a node). A type word that is none of these, nor a `widget` the
file declares, is a build error (G7011). A box the
program's code draws is a `Surface`.
Deliberately NOT types: Divider (`Rectangle` is honest), Switch/Card/Chip
(**types name mechanisms, styles name looks, widgets name composites**),
dialogs (patterns).

## Animating (start here)

Gogo animates in two ways, and picking is one question — **does it stay?**

- A property change that **holds** (a new width, color, pose — it should
  survive rotation and hot reload) is standing truth: put the values in a
  `when` response (under an `arrangement` for screen poses) and time the
  change with a `transition`. Any property — the motion words included:
  `when held scale=0.95` is a standing squish that lasts as long as the press.
- A **flourish** (entrance, attention pulse, ambient loop — it ends where it
  began) is an `anim` on the motion channel: `translate.x` / `translate.y` /
  `scale` / `rotate` / `opacity`.
- A property your **code keeps moving** (a bar that follows a selection, an
  underline under the picked tab) slides with a property transition:
  `transition commandBar.{margin_left, margin_top, opacity} duration=0.4` —
  every write then slides there; `set_prop_instant` lands one at once.

See [States](#states) and [Animations](#animations).

## Syntax basics

One line shape covers the whole language:

```text
WidgetType name .StyleName property=value, property=value { children }
```

- `//` comments to end of line. Indentation is never significant; braces are.
- Commas are **required** between properties. A **trailing comma continues the
  line**. A line that holds only the type and the name also continues: the
  next line may open with a size or a `key=value`.
- `;` separates multiple nodes on one line. `{` must be on the node's line,
  with no comma before it.
- Duplicate property on one node = error. Duplicate node name per view = error.
- Property keys are snake_case (`min_height`, `font_size`, `tap_pulse`). `-`
  is not an identifier character.

## Values

| Kind   | Syntax | Notes |
|--------|--------|-------|
| string | `"Paint"`, `"new stroke"/newStroke`, `"""Say "hi" now"""` | Opened with one quote, or with three or more, and ended at as many: fewer quotes in a row inside are text. `""` is the empty string. A string of three or more quotes may go over several lines (below). Escapes: `\"` `\\` `\n` `\t`, and `\{` `\}` `\*` `\[` `\]`, each its own letter. `/key` marks a translation term: the literal is the English source text, the key indexes the locale tables (see Translations). |
| number | `36`, `0.5`, `-4`, `36epx` | A number on a **length property is epx** (the suffix may be written). There is no device-pixel unit: `36px` is build error G0038, and so is `%` on a property. The compiler does not check where `epx` is written: on a number that is not a length (`opacity=0.5epx`) it reads as the bare number. |
| bool   | `true`, `false` | |
| color  | `#RRGGBB`, `#RRGGBBAA`, `red`, `alpha(black, 0.5)`, `white@0.24` | Alpha **last** (as in CSS). Porting WPF `#AARRGGBB`: move the alpha pair to the end. Bare palette names are legal in any color position, and every color spelling takes `/opacity` — the final alpha as a 0..1 number (see Named colors). Inside a Gradient's `stops=` an entry may also carry `@position` (0..1, after any `/opacity`) — see Gradient. |
| ref    | `$name` | Widget parameter (innermost scope) or theme value. |
| ident  | `space_only` | Enum member / handler / easing / anim name. Enum words ignore letter case (`halign=Center`). |
| size   | `220x110`, `220x`, `x110` | Exact-size shorthand (components epx): `220x110` is `width=220, height=110`. An omitted component leaves that axis alone (the "at least" spelling is `min_size=WxH`). Valid bare (`Button b 44x36`) or as `size=`. `size=` also takes one sizing word for both sides: `size=hug` (an Image at its picture's size), `size=fill`, `size=48`. |
| call   | `play(appear)`, `go(expanded)`, `toggle(expanded)`, `emit(saved)`, `fill(2)` | Callees on `on:` keys: `play` = anim trigger, `go` = arrangement flip, `toggle` = flip between the pose and base, `emit` = raise a signal of the widget the node is in. On `width`/`height` and grid tracks: `fill(n)` weighted sizing (n may be fractional). |
| list   | `[80, hug, fill(2)]` | Values in brackets; newlines free inside. Only Grid's `cols=`/`areas=`, Gradient's `stops=`, `border_dash=`, an Arc's `dash=` and an Image's `window=` take one (everything else is fenced, G0040). |
| path   | `listBrush.translate.x` | **Attached** dots fuse into one token: anim line targets and dotted `when` keys. A dot after whitespace is style application (`.ToolButton`). |

A string of three or more quotes over several lines reads as one text,
its indent no part of it:

```gogo
Label terms wrap=true, text="""
    By continuing you accept
    the terms of use.

    Your pictures stay on this phone.
"""/acceptTerms
```

- A line end, with the next line's indent, is one space: "By continuing
  you accept the terms of use."
- An empty line is a line break (`\n`): the second sentence starts a new
  line.
- The line end right after the opening quotes is dropped, and so is the
  last one, with its indent, before the closing quotes. Spaces at the end
  of a line are dropped.
- A string of one quote ends on its line (`G0003`). More quotes in a row
  than opened a string is `G0089`: open and close it with one more.
- A rich string (`rich"""…"""`) keeps its lines, the indent they share
  taken off, so it can hold Markdown's headings and lists: see Rich text
  in a `.gogo` file. One with no heading, list or empty line reads as
  above, each line end a space.

## Directives

### Themes

```gogo
$accent = #E51400            // top level: a default token
theme {                      // the DEFAULT theme block
    $chrome = #1F1F1F        //   $token entries — same as the top-level spelling
    font = "res://fonts/Roboto Regular.ttf"   // look defaults — see below
}
theme dark { $accent = #FF6B4A }   // variant overrides, active via Runtime::set_theme_variant
theme fancy { font = "res://fonts/Fancy.ttf" }
```

Tokens (`$name = value`) are referenced anywhere a value goes as `$accent`.
Widget parameters shadow theme values. Undefined/duplicate `$name` =
build error (G6001 / G6002). A number token in a size, margin or padding
(`height=$backBoxHeight`, `min_width=$rowFont`) follows the active
variant, as a color does: `theme dark { $backBoxHeight = 40 }` makes the
box 40 tall in `dark`. `spacing=$gap` does too.

**From code**: the build writes each page's tokens as `enum Theme`
(`$accent` → `Theme::Accent`), so code that paints with the file's colors
reads them by name: `rt.theme_color(&page, Theme::Accent)` gives the active
variant's color (else the default block's), `$refs` followed like the
file follows them; `None` when the value isn't a color. A renamed token
is then a compile error, not a stale copy of the hex in code. Numbers the
same way: `rt.theme_number(&page, Theme::BackBoxHeight)`.

**Color overrides** (`red = #E51400` entries, no `$`) remap the built-in
named colors — see Named colors below.

**Control defaults** (`prop = value` entries) apply to the whole page:
every node that shows text takes them unless it overrides them — the
analog of WPF's inherited `FontFamily`/`FontSize`.
An active variant's entries win over the default block's, and between two
blocks that set the same default the later one wins: the page's over an
included file's. Supported: `font`
(a font path), `font_size` (epx), `font_color` (the page's text color;
`color` here is refused, G3006) and
`disabled_opacity` (0–1, default 0.3: how far a `disabled`
node's subtree dims — spec "Default look", Disabled). Layout props like `width` can't go on a theme — that's what styles
are for.

**Type defaults** (`Slider .ThinSlider` entries) default every instance of
a CONTROL type. See "Theme type defaults" under Controls.

**Built-in default font_size = 15 epx** (D88). A document with no
`theme { font_size = ... }` behaves exactly as if it declared 15. Declare
the entry to override.

**Subtree override**: a blockless `theme` line inside any node's body themes
that node (and so its subtree); the nearest ancestor theme wins, and
node-local overrides like `font_size` beat any theme:

```gogo
Scroll gallery {
    theme font="res://fonts/Roboto Light.ttf"   // this subtree only
    ...
}
```

Declared themes use blocks; applied overrides are props on one line — braces
declare, lines apply.

### Named colors (built-in palette)

Color names are contextual **keywords**, legal in any color-typed position —
the way `fill`/`hug` are legal on `width=`. They are never global
identifiers: a node or anim named `red` stays fine.

```gogo
Rectangle stripe color=teal
Button del background=silver, font_color=text {
    when held background=danger
}
theme {
    accent = purple        // override — no $ prefix inside theme blocks
}
theme dark {
    surface = #141414      // beats the built-in dark value
}
```

Literal colors (identical in light and dark):

| name | hex | | name | hex |
|------|-----|-|------|-----|
| `black` | `#000000` exact, testing | | `purple` | `#9370DB` medium purple |
| `white` | `#FFFFFF` exact, testing | | `pink` | `#DB7093` pale violet red |
| `red` | `#FF6347` tomato | | `brown` | `#BC8F8F` rosy brown |
| `orange` | `#F4A460` sandy, warm | | `smoke` | `#F5F4F0` warm off-white |
| `yellow` | `#DAA520` goldenrod | | `silver` | `#DCDCDC` gainsboro |
| `green` | `#3CB371` medium sea green | | `gray` | `#708090` slate gray |
| `teal` | `#5F9EA0` cadet blue | | `charcoal` | `#2F4F4F` dark slate |
| `blue` | `#6495ED` cornflower | | `transparent` | `#00000000` fully clear |
| `indigo` | `#6A5ACD` slate blue | | | |

**Alpha** — every color spelling goes in `alpha(<color>, <0..1>)`, which
sets the **final alpha**: `alpha(black, 0.5)`, `alpha(danger, 0.2)`,
`alpha(#FF6347, 0.25)`, `alpha($accent, 0.3)`. The alpha is a written
number. It works in overrides too (`theme { danger = alpha(red, 0.5) }`).
It replaces the alpha of the value it is written on: `alpha(danger, 0.8)`
over that override draws 0.8, `alpha($flash, 0)` is `$flash` made
transparent, `alpha(#FFFFFF6B, 0)` fades a pasted color — the alpha at
the slot is the alpha the slot gets. `alpha(…)` of a value that is no
color is a build error (G0039). `black/0.5`, the spelling until `/` came
to divide, is one too (G0007).

Semantic tokens — **aliases resolved at theme time**: `accent` = `blue`,
`on_accent` = `white`, `danger` = `red`, `warning` = `yellow`,
`success` = `green`, `info` = `teal`, `text_muted` = `gray`. Remap the
literal (`theme { red = #E51400 }`) and every alias follows; or remap the
token itself (`theme { accent = purple }`).

**`accent` can change while the app runs**: `rt.set_accent(&mut page, color)`
shows the page in it, and in TurboDot `host.nav.set_accent(color)` every page,
alive and opened later. All that says `accent` follows, `$brand = accent`
and `alpha(accent, 0.3)` too, and so do gogo's own controls and marks. It is
over what the file says, under each theme variant; `None` goes back to the
file's. Two uses keep the file's color: a gradient's stop with a place
(`accent@0.5`), and another color name made of a faded accent
(`theme { danger = alpha(accent, 0.5) }`).

Mode tokens flip under the **well-known variant name `dark`**
(`Runtime::set_theme_variant`); literal colors never flip:

| token | light | dark |
|-------|-------|------|
| `surface` | `#FBFAF7` | `#1E1F22` |
| `panel` | `#FFFFFF` | `#27282C` |
| `border` | `#E4E2DC` | `#3A3B40` |
| `text` | `#2E3338` | `#E8E6E1` |
| `text_muted` | `#708090` (= `gray`) | `#9AA3AD` |

Any other variant name reads the light column. Overriding `surface` in the
default `theme { }` replaces the built-in pair for **all** modes — add your
own `theme dark { surface = ... }` if you theme both.

Overrides live **only in theme blocks** and take a hex color or another
color name (a `$ref` there is build error G6004). The name set is closed — new
names belong to `$tokens`. Rules of thumb: text on colored swatches — white
on red/green/blue/indigo/purple/teal, charcoal on
yellow/orange/pink/brown/smoke/silver. `black`/`white` ship exact
`#000`/`#FFF` and never mode-flip; tests rely on the defaults — leave them
unoverridden by convention.

### Styles

```gogo
style ToolButton min_height=36, tap_pulse=true {
    when held background=#FFFFFF22      // states: see States section
}
Button undoButton .ToolButton text="Undo"
```

A named property bag applied with `.Name`; local properties override. Style
children may only be `when` responses and `transition` rules. `style=X` as a
property is a build error (G2001: `style=` is not a property).

**A style starts from others** the way a box takes them, with their names
after its own: `style Warn .ToolButton, background=#AA0000 { ... }`. Their
props and when/transition blocks apply first, and the style's own override
them per key. `style Warn .ToolButton .Loud` starts from two, and the later
one counts more: it looks as a box that says `.ToolButton .Loud` does. Those
may start from others themselves, and lie in a file this one `uses`; a name is
looked for in the current scope (widget-local shadows document-level). An
unknown name (G5002) and a style that starts from itself (G3006) are build
errors.

#### Checked styles: `for=`

`for=<Kind>` (first property, always) points a style at one kind — a
built-in kind, or a widget that takes input or declares `$value` — and
its CONTRACT, its slots and states, and turns on write-time checking
(customization spec §2, D109):

```gogo partial
style ThinFader for=Fader, slot.track.height=4, slot.thumb.size=8 {
    when held    slot.thumb.scale=1.2       // contract state — checked as you type
    when focused slot.track.background=accent
}
Fader vol .ThinFader value=50
```

- **`slot.<name>.<prop>`** restyles the widget's slot regions — placement,
  the box family, `size=` (a bare number is a square). Everything is
  verified at the declaration: unknown slots list the real ones, driven
  properties are the driver's (`slot.thumb.halign` → G3002 "moves by itself"),
  content props route to filling. Slot paths are also legal directly on
  the **line that places** such a widget (`Fader f slot.track.height=2`) —
  a one-off tweak needs no named style.
- **`when` states are checked at write time** against the target: a
  built-in kind takes the universal states (`held`, `hovered`, `focused`,
  `focus_within`, `selected`, `disabled`); a widget takes only the
  states its `state_builtin` and `state` lines declare.
  Arrangement names and `screen.*` words pass on both. Any other state
  is an error (G0036) that lists the states the target has.
- **When-responses on slots** take the motion vocabulary (`scale`,
  `translate.x/.y`, `rotate`, `opacity`) and two colors, `background` and
  `border_color`. Any other box word in a `when` is an error (G3002: it
  goes on the style line); static motion stays an error (base looks
  declare no transform).
- The target must be reachable **where the style is written** (`uses` the
  declaring file); a widget that takes no input and declares no `$value`
  is not a target (style its nodes by name).
- **What a `for=` style starts from**: a style with the same `for=`, or a
  plain one. A plain style can't start from a `for=` style (it would take slot
  paths it can't check), nor one from a style for another kind (G3006).
- **Application gate**: wearing a `for=Fader` style on anything but a Fader
  is an error. A built-in kind takes a `for=` style with no ceremony:
  `for=Button` checks the states the style names (a Button has no slots, so
  a slot path in one is an error), and `for=Slider` may also restyle the
  three slot words the built-in Slider takes (see "Restyling the built-in
  Slider" below).
- **Plain styles** may still name any state — contract states are checked
  where the style is *applied* (G0036: "'busy' isn't available on `Button`
  — …"). A plain style whose custom state lands cleanly on exactly one
  widget draws the D2 advisory to add `for=`; landing on two distinct
  types reads as deliberately generic and the advisory stands down.

### Text themes

A rich text has **parts**: its headings, its code, its links, its
quotes, its pictures, and on a Document its blocks of code, its quotes'
bars, its rules and its lists. Without a text theme each part takes gogo's look,
made from the text's own size and color: a heading 1 twice the text's
size and bold, a link underlined.

An app with forty help texts wants every `h2` 22 epx in its accent
color. A **text theme** writes those looks once, at the top of a file,
and the page picks it once:

```gogo
$accent = #2060FF

text_theme Reader spacing=12 {
    h1 font_size=28
    h2 font_size=22, font_color=$accent
    link font_color=$accent, underline=false
    quote italic=true
    code_block background=#F2F2F2, corner_radius=6, padding=10
    quote_bar color=$accent, width=4
    rule color=#CCCCCC, height=2
    list indent=28, bullet="–"
    picture max_width=480, corner_radius=6, halign=center
    table border_color=#CCCCCC, header_background=#F2F2F2, padding=6
    task size=14
}

theme {
    text_theme = Reader
}

View notesPage {
    Label notes wrap=true, width=fill
}
```

Every Label and Document of the page now shows Markdown (`set_markdown`)
and a file's `rich"…"` text in Reader's looks.

- **The nearest pick wins.** `theme { text_theme = Reader }` picks one
  for the page. A box's `theme text_theme=Plain` line picks one for
  everything under it. A Label's or a Document's own `text_theme=Plain`
  picks one for itself.
- **A theme variant picks its own**: `theme dark { text_theme = Night }`.
  Turned dark (`rt.set_theme_variant(&page, "dark")`; in TurboDot,
  `host.nav.set_theme_variant("dark")` for every page, alive and opened
  later, or `host.ui.set_theme_variant("dark")` for one page that
  differs), every text is built again in Night's looks. A `$token` in
  a word (`font_color=$accent`) follows the variant too.
- **Each word replaces gogo's look for its part**; a word not written
  keeps gogo's (`MarkdownFormats`, under Markdown).
- **A text theme starts from others** as a style does:
  `text_theme Night .Reader { h2 font_color=#80B0FF }` has Reader's words,
  and its own win. Reader may be written below, or in a file the page
  `uses`.
- **A bullet is a mark**, as gogo's own `•` is: shown as written in every
  language, with no translation key (`bullet="o"/ring` does not build).
- **A Label shows its text whole**, as one rich text: its headings, code,
  links and quotes take the text theme's words, its lists the `bullet=`,
  and its pictures their size and corners. A table shows a line a row,
  "  |  " between its cells. The blocks' own looks (`code_block`,
  `quote_bar`, `rule`, `table`, `indent=`, `spacing=`, a picture's
  `halign=`) are a Document's, which draws each block apart.

| line | gives a look to | its words |
|---|---|---|
| `h1` to `h6` | headings | `font`, `font_size`, `font_color`, `background`, `bold`, `italic`, `underline` |
| `code` | code, in a line and in a block | the same |
| `link` | a link's words | the same |
| `quote` | a quote's words | the same |
| `code_block` | a block of code (a Document's): its plate, and how large its letters are | `background`, `corner_radius`, `padding`, `font_size` |
| `quote_bar` | a quote's bar (a Document's) | `color`, `width` |
| `rule` | a rule (a Document's) | `color`, `height` |
| `list` | an item of a list | `indent` (a Document's), `bullet` |
| `picture` | a picture (`![words](address)`) | `max_width`, `max_height`, `corner_radius`, `halign` (a Document's: where a picture alone in its paragraph sits) |
| `table` | a table (a Document's) | `border_color` (its lines), `header_background` (behind its head row), `padding` (around a cell's words) |
| `task` | a task's `Check` (`- [ ]`, `- [x]`) | a style for `Check` (`task .TaskCheck`: the tasks' Checks wear it over the page's `theme { Check … }`), `size` (its side; gogo's: 0.8 of the text's size) |
| the `text_theme` line | the room between blocks (a Document's) | `spacing` |

**A text theme is never named like a theme variant.** `theme dark {
text_theme = … }` picks a text theme for the dark variant; a text theme
called `dark` would make the line read either way:

```gogo error=G6007
text_theme dark {
    h1 font_color=#E0E0E0
}

View page {
    Label notes
}
```

```text
page.gogo:1: error G6007: text theme `dark` takes the name of a theme variant — `theme dark { text_theme = … }` picks a text theme for the variant, and a text theme called `dark` would read as the variant there; name it for its look (`text_theme Reader`) and pick it in the variant: `theme dark { text_theme = Reader }`
```

- Errors: `G6007` (named like a theme variant), `G6008` (a
  `text_theme=` that names no text theme, is no name, or sits in a
  `when`: a state does not build a text again), `G6009` (a part that
  does not exist, a word its part does not read, a part or a word twice,
  a value its part cannot read), `G6010` (one that starts from a
  name that is no text theme, or from itself), `G6011` (no name, or a name
  declared twice).

You can now restyle every heading, link and code block of an app from
one block, and give the dark theme its own.

### Widgets

```gogo partial
widget LabeledSlider $label="", $min=0, $max=100 {
    signal changed(f64)
    anim nudge { handle.translate.x from=-2, to=0, duration=0.2 }  // widget-scoped
    style Row min_height=24                                        // widget-scoped
    Column spacing=4 {
        Label text=$label
        Slider min=$min, max=$max, on:change=emit(changed)
        slot
    }
}
LabeledSlider sizeSlider label="Size", min=1, max=300, min_width=240,
    on:changed=SizeChanged
```

- `$param=default` on the declaration line declares a parameter (defaults
  required); instance overrides use the bare key (`label="Size"`).
- Exactly **one root node** in the body; scoped `anim`/`style` directives may
  sit alongside it. They see the widget's internal names; `self` in a scoped
  style's anim targets the styled node.
- **Body-node names are per-instance**: visible to the widget's own
  anims/styles/whens. In the file, the instance name means the root. Code
  reaches the body through the instance: a build generates one
  `<Widget>Names` struct per widget (`NAMES.size_slider.root`, and a field
  per named body node).
- `signal` — what the widget tells the page that places it (next
  section).
- Lines beside the root say what else the widget does: `behavior`,
  `state_builtin`, `state` and `keys` (it takes input, "Widgets that take
  input" below), `code` (a Rust struct of its own, "Widgets with code").
- Non-parameter instance properties pass through to the root. Widget cycles
  are build errors (G5003).
- One widget can repeat on one line and only tap on the next: its root
  Button says `on:autorepeat=emit(repeated)` and writes no pace, and the
  line that wants the repeat writes the pace, which passes to the root
  (`IconButton undo autorepeat_after_sec=0.5, autorepeat_per_sec=10,
  on:repeated=Undo`). A line with no pace never repeats; a pace with no
  `on:repeated=` is refused there (G2024).
- A widget inside a widget may hand a param on under the SAME name
  (`NameChip chip text=$text` in a widget that has its own `$text`): the
  instance line is read in the enclosing widget's scope, so the inner
  `$text` is the outer value (D112 — before, the build overflowed its stack
  with no message).

#### gogo's own widgets

`ProgressBar`, `OnOffSwitch` and `FindBar` are written in gogo and are words
of the language: a page writes one with no `uses`.

```gogo
Row spacing=12 {
    OnOffSwitch music value=1, on:changed=MusicChanged
    ProgressBar download value=57, width=200
}
```

- Their colors are the palette's words: `accent`, `on_accent`, `surface`,
  `panel`, `border`, `text`, `text_muted`. `theme { accent = #00CC44 }`
  changes them, and a theme entry (`theme { ProgressBar .ThinBar }`) the look
  of every one that declares `$value`.
- A widget of the same name in your own files is used in its place. When only
  some pages read that file, the build says so.
- Their `<Widget>Names` are gogo's types (`gogo_ui::own_widgets`), so code of
  a crate can take one from any program: TurboDot's `FindBar` does.

#### Signals: what a widget tells the page

A widget tells the page that places it what the user did through its
**signals**. The `signal` line names them, a node inside raises one with
`emit`, and the line that places the widget wires each one to a handler
of the page:

```gogo
widget EditBar {
    signal saved, undone
    Row spacing=8 {
        Button save text="Save", on:activate=emit(saved)
        Button undo text="Undo", on:activate=emit(undone)
    }
}
View page {
    EditBar tools on:saved=Save, on:undone=Undo
}
```

- **Every link is written.** The page hears `Save` because its line says
  `on:saved=Save`, and the EditBar raises `saved` because its Button says
  `on:activate=emit(saved)`. A signal no placement wires goes nowhere. A
  Button, Check, Toggle, Slider or Input inside a widget with no `on:`
  line sends nothing, and the build warns (G5009): the page knows the
  widget's signals, not the nodes inside it.
- **A placement wires signals only** (G5005). `EditBar tools
  on:activate=Save` is refused: the tap is an event of a node inside,
  which the widget's own file turns into a signal. `on:show` and
  `on:hide` on a placement are the instance root's hooks.
- **A signal may run an action instead of a handler**: `EditBar tools
  on:saved=play(flash)`, or `go(wide)`, `toggle(wide)`, with no page code.
  The same words work whether the widget has code or not.
- **A signal may carry one value**, its type in parentheses:
  `signal value_changed(f64)`. The page's handler carries it too:
  `on:value_changed=VolumeChanged` gives `Handler::VolumeChanged(f64)`.
  In a widget with no code, the value comes from the event that raises
  the signal: a Slider's `change` and `edit` (and those of a `behavior`
  root) carry a number (`f64` or `f32`), a Check's or a Toggle's `change`
  on or off (`bool`); a Button's tap carries nothing (G5007). A value of
  another type comes from a widget's code, its type by its full path
  when it is not Rust's own:
  `signal size_changed(crate::size_picker::Size)` (G5012).
- **A widget inside a widget passes a signal on** with `emit`:
  `CustomStepperWithInt32 stepper on:changed=emit(stepped)` raises the
  outer widget's `stepped`, and the value keeps its type. A widget with no
  code costs nothing while the page runs: the build follows every link,
  and the Button carries the page's handler itself.
- **In a widget's file, a handler name needs code** (G5008):
  `on:activate=Save` in a widget with no `code` line is refused, since
  the same widget placed on two pages would call a handler only one page
  has. In a widget with code, it names a handler of that code
  ("Widgets with code" below).
- A signal's name says what happened, in the widget's words
  (`value_changed`, `undo_pressed`); an event word (`signal change`) is
  refused (G0077).

#### Host widgets (`for=`, D276)

A widget that IS a stateful control's look declares its host, and may then
answer the HOST's states at widget scope:

```gogo
widget RadioLook for=Radio, $label="" {
    Row width=fill {
        Circle dot 10x10, color=accent, opacity=0
        Label text=$label
    }
    when selected dot.opacity=1     // the HOSTING Radio's selected
}
choice save {
    Radio a { RadioLook label="Default album" }
    Radio b { RadioLook label="Custom location" }
}
```

- `for=` names the host type and comes FIRST on the declaration line (the
  style `for=` rule). Hosts: `Button`, `Radio`, `Check` — the button family.
- Widget-scope `when`/`transition` lines (siblings of the body root) answer
  the hosting control's states; their `name.prop=` targets resolve in the
  widget body's own names. Bare props (`when held background=...`) land on
  the widget's body root, not on the host.
- A `for=` widget instantiates only as the DIRECT body of its host type;
  anywhere else the build fails naming the contract.
- The host's own `when` for the same state, inline or from a style, shows
  together with the widget's. Where both write one property, the host's
  stands (nearer scope wins).
- Widget-scope `when` on a state without `for=` is a build error (G5001) —
  no host, no state. One `when` is legal there: `when screen.<class>`,
  which poses the widget's own body
  (`when screen.landscapeSmall { card.width = 420 }`). A seat it moves a
  node into is the widget's own too (`item.seat = sideSeat`): a seat of
  the page is not in reach.
- Inside a widget body, `when selected` on a plain node (not a toggle
  surface, not a ListItem) compiles, but nothing in the file raises it
  there — only code can (`Runtime::set_state`). To answer the HOST's
  `selected`, write the `when` at widget scope, as above (D276).

#### Slots

`slot` is where a widget takes content — **one noun, two verbs** (declare in
the body, fill at the instance):

```gogo
widget Card {
    Panel corner_radius=6, padding=12 {
        Column spacing=8 {
            slot header height=24, width=fill { Label text="Untitled" }  // named region + default content
            slot                                                         // the default slot
        }
    }
}
Card stats {
    slot header { Label text="Run stats", font_size=14 }  // named fill
    Label text="I fill the default slot"                  // bare children -> default slot
}
```

- **Bare `slot`** (unnamed, no props) is the default slot — the shipped
  inline marker: content joins the slot's parent directly. It may now carry
  default content in braces (`slot { <default> }`), replaced entirely when
  the instance brings bare children. At most one default slot: a second
  one is a build error (G5004).
- **A fill is checked where it is written** (G5004). `slot <name> { … }`
  at an instance names a slot the widget has, its line takes the name
  and nothing else, and a slot is filled once. Bare children need the
  widget's default slot: on a widget without one they are a build
  error.
- **`slot <name> ...`** (or any slot with props) declares a named **region**:
  a real node the declaration line places and paints. Its line takes the
  placement vocabulary (`width`/`height`/`min_*`/`halign`/`valign`/margins,
  `WxH`) and the **box family** (`background`/`corner_radius`/`border_*`/
  `padding`) — `slot track width=fill, height=4, background=$surface2` needs
  no content at all. Content props (`font_size`, `text`, …) belong to
  content: **restyling content IS filling** — bring the node
  (`slot label { Label font_size=12 }`); the error routes there.
- A region clips its content where it reaches past the region's edge: a
  box laid out past it (at any depth), a box moved, scaled, turned or
  swung, text (its letters may hang out of their box), a text box (its
  selection handles hang below it), a `Surface`.
  Content that stays inside draws with no clip (a clip is a draw call
  more); `clip_contents=true` asks for one anyway. Bare content **fills**
  the region (D71);
  `padding` insets every child's frame (centered children shift with
  asymmetric padding, like a padded box's true center). A region reports its
  content's minimum plus padding, so it never collapses in a Column/Panel.
- **Filling replaces the slot's default content entirely** — and only the
  content: `slot` declarations nested inside it are contract structure and
  always survive, drawing **above** the fill (tick marks go under the thumb).
- A second default slot errors at the declaration (G5004); two slots with
  one name error where the widget is used (G0044, below). A fill for a
  slot the widget does not have names the nearest slot, or lists the
  widget's slots when none is near; bare children on a widget with no
  default slot error listing the named fills. Fill blocks take **no**
  props (the declaration places the region; a fill is content).
- A named region is a node of the widget body, named like any other: a
  body node with the same name is a build error where the widget is used
  (G0044, the name is used twice).

#### Widgets with code

A widget can have a Rust struct of its own, which the `code` line names
by its full path. Here is a whole number with a minus and a plus button:

```gogo
widget CustomStepperWithInt32 {
    code crate::custom_stepper_with_int32::CustomStepperWithInt32
    signal changed(i32)
    Row spacing=8 {
        Button minus text="-", width=40, height=40, on:activate=StepDown
        Label value text="", width=60
        Button plus text="+", width=40, height=40, on:activate=StepUp
    }
}
View counterRoot {
    CustomStepperWithInt32 count on:changed=CountChanged
}
```

- **In a widget with code, a handler name is the code's**:
  `on:activate=StepUp` reaches the struct as
  `CustomStepperWithInt32Handler::StepUp`. An `emit(<signal>)` on a node
  goes straight out to the placement, past the code.
- **The code raises the widget's signals**:
  `cx.emit(CustomStepperWithInt32Signal::Changed(3))`. A signal of a
  widget with code may carry any type: Rust's own bare (`i32`), another by
  its full path (`crate::size_picker::Size`, G5012).
- **The `code` line names the struct by its full path**
  (`crate::custom_stepper_with_int32::CustomStepperWithInt32`, G5011): the
  build writes the routing in its own file, where the code's `use` lines
  do not reach. The build script needs nothing more:
  `turbodot::build::pages("ui")` (with gogo alone,
  `gogo_ui::build_pages`).
- The build writes, per widget with code, what the struct uses:
  `CustomStepperWithInt32Signal` (a variant per signal, with its value),
  `CustomStepperWithInt32Handler` (a variant per handler name in its file)
  and `CustomStepperWithInt32Names` (the instance's named nodes). The
  struct implements `gogo_ui::Widget`: `new` over the instance's names,
  `handle` for a handler of its file, and, when it needs them, `loaded`,
  `frame`, `needs_frames` (true keeps frames coming with nobody
  touching the screen) and `after_layout`.

```rust
use crate::ui::{
    CustomStepperWithInt32Handler, CustomStepperWithInt32Names,
    CustomStepperWithInt32Signal,
};

impl Widget for CustomStepperWithInt32 {
    fn new(names: &CustomStepperWithInt32Names) -> CustomStepperWithInt32 {
        CustomStepperWithInt32 { names: *names, value: 0, text: String::with_capacity(12) }
    }

    fn loaded(&mut self, page: &mut Page, rt: &mut Runtime) {
        self.show(page, rt);
    }

    fn handle(&mut self, cx: &mut WidgetCx<'_, CustomStepperWithInt32Signal>, event: WidgetEvent<CustomStepperWithInt32Handler>) {
        let step: i32 = match event.handler {
            CustomStepperWithInt32Handler::StepDown => -1,
            CustomStepperWithInt32Handler::StepUp => 1,
        };
        self.value += step;
        self.show(cx.page, cx.rt);
        cx.emit(CustomStepperWithInt32Signal::Changed(self.value));
    }
}
```

- `handle` gets the handler with the event's kind and node
  (`event.kind`, `event.node`): an `edit` or a `change` carries its value
  there.
- Each page gets a `Widgets` struct with one field per instance with code
  (`widgets.count`), which the page keeps and calls directly
  (`self.widgets.count.set_value(...)`). A TurboDot page hands it over in
  `Page::widgets`; the engine then gives each event on an instance to its
  struct first, and each signal it raises to the page's `handle`, in the
  same call, as the handler its placement names:
  `Handler::CountChanged(3)`. A page that forgets to hand it over stops
  when it is made.
- A widget's signal means the user did something: the page's own call into
  a widget's struct raises none.
- A placement may wire a signal to `go`, `toggle` or `play` instead of a
  handler (`CustomStepperWithInt32 blink on:changed=play(flash)`): the page's
  `Handler` gets nothing from it, and the routing carries the action out
  on the instance once its code returns, before the page's handlers
  (`Runtime::carry_out_signal_action`).
- A widget with code needs no `signal` line: its struct may only keep what
  the widget shows (a help line the page writes). Its signal enum then
  has no variants, and the page's `Handler` gets nothing from it.
- A page busy over several frames (a save being drawn) says so in
  `Page::takes_input` (false while busy): no event then reaches its
  widgets' structs or its `handle`. A widget's struct hears an event
  before `handle` does, so an early return in `handle` would still let
  the widget act, a "cancel" hide its prompt.
- A widget with code inside another widget with code belongs to that
  one: its placement names a handler of the outer code
  (`CustomStepperWithInt32 width on:changed=WidthChanged` in a SizePicker gives
  `SizePickerHandler::WidthChanged(i32)`), and the outer struct keeps its
  inner widgets in a field named `widgets` (`<Widget>Widgets`, made by
  the build). Inside a widget with no code it belongs to the page, under
  the path of its names (`zoom_stepper`), and its signal passes out as
  the outer widget's (`on:changed=emit(stepped)`).
- In a `repeat`'s rows, each row the repeat makes gets a struct, made and
  loaded with the row; a signal names the row by its place among the rows
  made: `Handler::AmountChanged(2, 19)`, as every handler written in a row
  does (Repeat, "Inside the body").
- Routing an event and its signal allocates nothing.
- A widget with code may hold a `repeat` of its own: a handler written in
  its rows reaches the code with the row first
  (`PickerHandler::OptionPicked(2)`), and the widget's names carry the
  repeat with its row (`self.names.options.at(root)`, Repeat).
- A widget with code may hold a `Tabs` or a `Dock`: a handler of a tab
  reaches the code with the tab first
  (`WorkbenchHandler::PaneClosed(WorkbenchPane)`; Dock, "In a widget").
- Refused at build: an instance with code that has no name, a row that is
  itself a widget with code (put it inside a node of the row), and a
  widget with code in a row of a `repeat` that sits inside another widget
  with code.
- A hot reload refuses a `code` line that is new, gone or names another
  struct (G5011), a handler name the build does not have, and a signal
  wired another way than the build's: the routing is written when the
  program is built.

### Widgets that take input

A widget takes input by its own lines: a `behavior` line names the
behavior that turns the finger and keys into `$value`, `state_builtin`
and `state` lines declare its states, a `keys` line claims key groups,
and slots whose geometry the value drives show the value
(control-customization spec §5, D108):

```gogo
widget Fader $value=0, $min=0, $max=100, $step=0 {
    behavior slider by $value in $min..$max, step=$step   // the behavior
    // `held` IS the drag state (D181) — the runtime's gesture tracking
    // maintains it; a behavior never writes a state
    state_builtin hovered, focused, disabled, held
    signal value_changed(f64), drag_started, drag_ended
    transition duration=0.12, easing=cubic_out  // default FEEL (flips + fraction glide)

    // The behavior's events are the root's; they raise the signals.
    Layers on:change=emit(value_changed), on:press=emit(drag_started),
        on:release=emit(drag_ended) {
        slot track width=fill, height=24 {
            slot progress automatic=length by $value in $min..$max { Rectangle color=accent }
        }
        slot label { Label text=$value }  // follows the widget's value
        slot thumb automatic=position by $value in $min..$max { Circle width=20, height=fill, color=white }
    }
}

Fader gain value=25, on:value_changed=GainChanged
```

A behavior's events are the body root's: `press` as a drag begins,
`edit` for each changed value, `change` once on the release when the
value differs, and `release` after it, once per press, a cancelled drag
included. `on:press=`, `on:edit=`, `on:change=`, `on:release=` and
`on:key=` on the root raise the widget's signals (`emit`), or, in a
widget with code, name its handlers.

A widget that declares `$value` holds a live value even with no
`behavior` line: the widget's code or the page's code moves it
(`Runtime::set_value`), and its automatic slots and every property that
reads it follow. A progress bar is one.

`behavior <name> by $value in $min..$max[, step=$step][, key_unit=5%]`
names the INPUT BEHAVIOR that answers every instance of the widget. The
line is optional: a widget without one takes its input in code (a `code`
line, `on:pointer=<Handler>` on a node in its body, and `keys`), or
takes none. The behaviors gogo ships:

| behavior | what a finger does | keys / wheel | reads |
|---|---|---|---|
| `slider` | a press anywhere on the instance jumps the value to the finger (bare x over the `track` slot's width — no thumb compensation), drags follow it, the release commits | arrows step by `step=` (or `key_unit=` on a continuous slider — `5%` of the range, or a value amount; else 1), Home/End pin the ends, a wheel tick steps | `slot track` |
| `toggle` | a tap glides the value to the other end; a drag past 6 epx puts the thumb under the finger (thumb-width compensated over the track) and settles to the nearer end on release | Enter/Space flip, Right/Up/End = on, Left/Down/Home = off, wheel likewise | `slot track`, `slot thumb` |

A host adds its own behaviors in Rust — see "Your own behavior" below.
An unknown name refuses at build listing every behavior the build knows;
a slot the behavior reads that the body lacks refuses too.

`keys <groups>`: the key groups a focused instance takes — `arrows`,
`home_end`, `enter`, `space` (semantic words, never raw key names, so a
future remap layer leaves claims standing). A claimed key arrives as a
`key` event on the widget's root (`on:key=` there raises a signal, or
names a handler of the widget's code) and never moves focus; an
unclaimed key traverses as always; Tab is never claimable — the way off
a widget; a disabled instance claims nothing. One owner per group: a
behavior OWNS the groups its spec lists (`slider`: arrows, home_end;
`toggle`: all four), and a `keys` claim on one of them refuses at build
(G0082) — never a silent precedence. This is the built-ins' own law (a
Slider claims its arrows unconditionally) extended to widgets.

- **`$value` follows the widget's value**: a property in the body
  that reads it (`Label text=$value`, `Rectangle opacity=$value`) starts
  at the widget's value and is written again on every write of it — a
  drag, a key step, or code. `Runtime::set_value(&mut page, root, 50.0)`
  writes those properties at once; after any other write of the value
  they follow at the next `tick`. The same holds when the value is
  passed along: `Readout r n=$value` to a widget whose label says
  `text=$n`, or `value=$value` on a widget placed in the body. Every
  other `$param` is fixed when the page is built. Theme refs (`$accent`)
  stay static and legal.
  The widget's value is the WRITER of a property that reads it — a `when`
  on the same node holding the same property is a two-writers error
  (G4003), and a `when` response cannot read `$value` at all (G0083: a
  response is one fixed value).
  A shown number rounds to 0.1 by default; `round($value, 1)` picks the
  step, on a `text=` and on a number property alike. (`live($value)`,
  the wrapper the Godot addon needed, is gone: G0081.)
- **The behavior's law** — what the runtime does around ANY behavior, so a
  behavior is only pointer math: a press anywhere on the instance is the
  behavior's (`held` on the root, focus parked there, a second finger
  swallowed); the root's `press` comes before the press's first write
  and its `release` after the release's commit AND on a cancelled or
  reclaimed gesture (a page arming UI on the start always hears the end);
  every changed write mid-gesture streams `edit`, the
  release commits `change` when the value differs from the one the finger
  found (a number for `slider`, `true`/`false` at the midpoint for
  `toggle`), and a cancel restores that value; `selected` derives from the
  value live when the widget declares it (`state_builtin selected`);
  a property that reads `$value` follows every write. Keys reach the behavior only
  through focus (declare `state_builtin focused`); the wheel reaches the
  instance under the pointer with no focus and parks focus there. A
  disabled instance answers nothing; disabling mid-drag cancels the
  gesture. The FEEL: a write while the finger holds the widget lands
  direct (the thumb stays under the finger); a tap's settle, a key step
  and a code write glide by the widget's `transition` rule.
- **Your own behavior** (Rust): implement `gogo_ui::Behavior` — `began(cx, x,
  y) -> Claim` (`Take` the gesture or `Pass` the press on), `moved`,
  `ended`, `canceled`, `key(cx, action) -> bool` (`Increment`,
  `Decrement`, `ToMin`, `ToMax`, `Activate`) — reading the value triad and
  the slots as widget-local rects from `Cx` (`cx.value()`,
  `cx.fraction()`, `cx.slot(0)`, `cx.key_step()`) and writing ONLY through
  `cx.set_value(v)` / `cx.set_fraction(f)` / `cx.set_place(p)`, from the
  left end to the right one (snapped to `step=`, clamped).
  It never sees nodes — that is what keeps every checked style safe under
  every behavior. Its `BehaviorSpec` (the name, the slots it reads in
  `cx.slot(i)` order, the key groups it owns, the `change` payload) goes
  to the compiler in `CompileOptions::behaviors`, and the behavior itself
  onto the page's `Input` with `input.register(Box::new(MyMachine))`;
  the `.gogo` file then says `behavior mymachine by $value in $min..$max`.
  Gesture scratch (a press x, a wobble flag) lives in the behavior — one
  gesture is live at a time.
- **Automatic geometry** — the coupling is fully spelled (D134): the kind
  (config in its parens for the radial kinds), the driver after `by`, the
  range after `in`. Nothing defaults invisibly:

  ```gogo
  slot fill  automatic=length by $value in $min..$max
  slot thumb automatic=position by $value in $min..$max
  slot mark  automatic=presence by selected
  slot wedge automatic=arc(from=-135, sweep=270) by $value in $min..$max
  slot dot   automatic=angle(from=-135, sweep=270) by $value in $min..$max
  ```

  `length` = main-axis extent follows the fraction
  `(value-min)/(max-min)`, `position` = main-axis seat (`in $max..$min`
  runs from the right to the left: a switch with "On" at the left),
  `presence` =
  content exists iff the named state holds (a bool — no `in` range). v1
  drives from exactly `$value in $min..$max`; other params/ranges arrive
  with their first consumer (range slider). The boundary: geometry that
  displays DATA is `automatic=`; presentational motion is an `anim`
  (`repeat=forever`) — there is no clock driver, and a timer is code
  writing a `$param`. The runtime driver is the ONE writer of driven
  geometry: mid-drag writes land
  directly, discrete changes (code, key steps) glide through the one bare
  `transition` rule the instance has: the declaration's default feel, or,
  when the declaration has none, a bare rule in the instance's block or in
  an applied style. A second bare rule on one instance is build error
  G0034. At rest the driver disarms and the written layout HOLDS.
  A `length` or `position` slot must sit in a free host (a slot region or
  a `Layers`) — under a measuring container (Column, Row, Flow, Grid,
  Tiles, Scroll) it is build error G5105, given at the slot's line once
  the widget is used. A `position`
  slot's width comes from its content: `width=fill` content is a build
  error unless the slot line sizes itself (`slot thumb width=20`).
- **Radial kinds** (spec §4.6): `arc` clips the slot region to
  the angular WEDGE `[from, from + fraction × sweep]` — content-independent
  (fill the slot with anything, the wedge still reveals it by value), and
  hits agree with the pixels. `angle` SEATS the region on the
  circle centered in its host at `from + fraction × sweep` (angular
  position, never rotation). Both REQUIRE their aperture as kind config
  (`automatic=arc(from=-135, sweep=270) by $value in $min..$max`;
  degrees on the compass, as an `Arc`'s — 0° points up, positive turns
  clockwise) — declared once.
  The typical arc content is a bare full `Arc` ring — the wedge does the
  revealing. The `automatic` card builds a knob this way.
- **States**: customs (`state <names>`) sit between `held` and `disabled`
  in priority; between two customs a `when` on the instance beats one a
  style or the widget's own body carries, and of two written in the same
  place the later line wins; `disabled` beats everything. Instance
  and style whens respond to declared states like any built-in
  (`Fader f { when held opacity=0.85 }`); undeclared contract states
  error listing what's available.
- **Scoped anims** may target `slot.<name>.<motion word>`
  (`slot.thumb.translate.y from=-3, to=0`) — the ONLY place anims address
  slots, and only on the motion channel (driven layout keeps its one
  writer, G0063).

### Restyling the built-in Slider

The built-in `Slider` draws its own parts — a `track`, the `fill` that
grows with the value, a `thumb` — and takes three slot words, from a
`for=Slider` style or on the instance line:

```gogo
style ThinSlider for=Slider, slot.track.corner_radius=0
Slider volume .ThinSlider value=50, min=0, max=100, step=5,
    slot.track.background=#333333, slot.fill.background=#E51400
```

| slot word | what it sets |
|---|---|
| `slot.track.background` | the track's color |
| `slot.track.corner_radius` | the track's corners |
| `slot.fill.background` | the color of the part that grows with the value |

Any other slot word on a built-in Slider is build error G3002, which lists
these three. The built-in `Toggle` takes none (G3002 says so) and a Button
has no slots. The two colors answer to states in styles (`when held`, `when
selected`, `when focused`, `when disabled`); `slot.track.corner_radius` in
a `when` is G3002 (it goes on the style line).

A node written between a built-in Slider's braces replaces none of its
parts, whether it sits in a `slot thumb { }` or `slot label { }` block or
bare. It is laid out over the Slider's whole box and drawn on top of the
track, the fill and the thumb, and it does not move with the value.

A slider or switch that needs more than this is a widget built with
the machinery above (`behavior slider` / `behavior toggle`): its slots
are declared in the file, so every one of them is restylable and
fillable.

### Theme type defaults (`theme { Slider ... }`)

Per-instance styles are right for one-offs and wrong as app policy. A
**type-keyed theme entry** defaults every instance of a kind
(spec §5.8):

```gogo
style ThinSlider for=Slider, slot.track.corner_radius=0
style ThinSliderDark for=Slider, slot.track.background=#333333
style AppButton min_height=36
theme {
    Slider .ThinSlider     // every Slider: the ThinSlider look
    Button .AppButton      // every Button: this style
}
theme dark {
    Slider .ThinSliderDark // a variant overrides the look
}
Column {
    Slider volume value=30
    Button ok text="OK"
}
```

- **Shape: an instance-line prototype** — type, styles, props; no name, no
  children, no `on:` wiring (G3006: "a theme entry has no name"), no
  placement (size/margins belong where the instance sits). Types are the
  built-in kinds and your widgets that take input or declare `$value`.
- **Nearest scope wins**: an instance line beats the entry — two tiers, no
  third. The entry's style merges base-most (theme style → applied styles →
  node props → when overrides); entry props are a defaults tier instance
  props override individually (`theme { Slider step=25 }`).
- **A variant entry** holds what can switch with the variant today: base
  look props. Its `when` responses and restyles of your own widgets do
  not switch with the variant yet.

### Animations

See the Animations section. `anim name { ... }` at top level or inside a
widget body.

### Includes

```gogo
uses "styles/theme.gogo"     // relative to the current file
```

Brings theme values, theme blocks (default and variant), styles, widgets and
anims. A later `style` or `widget` of the same name replaces the earlier
one; a `$token` or an `anim` defined a second time is a build error (G6002,
G0030). A file is brought in once, so a cycle of `uses` lines is no error. A
`theme { font = ... }` in a shared include therefore sets the default font of
**every view that uses it** — the usual place for an app-wide typeface. A
page whose theme names none shows its text in the font that most pages'
themes have, of a family its regular file.

### Atlases — one picture, cut into slices

An **atlas** is one picture file holding many small pictures: a sheet of
stickers, a strip of toolbar icons, a packer's export. An `atlas` line
names the picture once and says how to cut it; every piece is a
**slice**, and an Image shows one with `source=`. The picture decodes
once and every slice shares it (built 2026-09-27).

Four forms, one keyword:

```gogo partial
// A grid: every square the same size, numbered from 0 left to right,
// then top to bottom. The counts come from the picture: a 480x720
// picture in 80x80 squares is 6 by 9 = cells 0 to 53.
atlas animals source="res://assets/stickers/animals.jpg", cell=80x80

// Named slices: any rectangle, in picture pixels.
atlas toolbar source="res://assets/icons/toolbar.png" {
    slice play  x=0,  y=0,  size=48x48
    slice pause x=48, y=0,  size=48x48
    slice wide  x=0,  y=48, size=96x32
}

// A packer's export (TexturePacker "JSON (Hash)" or "JSON (Array)",
// also Free Texture Packer, ShoeBox, Aseprite). The JSON names its
// own picture; its frames become named slices.
atlas ui from="res://assets/ui/ui.json"

// The whole picture as one slice — here a 9-slice (see `edge=`).
atlas bubble source="res://assets/ui/bubble.png", edge=20

View v {
    Image a 40x40, source=animals[12]      // cell 12: row 2, first column
    Image b 24x24, source=toolbar.play
    Image c 32x32, source=ui.buttons_play  // from "buttons/play.png"
    Image d 200x80, source=bubble
}
```

| Form | Line | `source=` spelling | Rust code |
|------|------|--------------------|-----------|
| grid | `cell=WxH` | `animals[12]` | `atlas::ANIMALS[12]` |
| named slices | a `{ slice … }` block | `toolbar.play` | `atlas::toolbar::PLAY` |
| import | `from="….json"` | `ui.buttons_play` | `atlas::ui::BUTTONS_PLAY` |
| whole picture | neither | `bubble` | `atlas::BUBBLE` |

- **`slice <name> x=, y=, size=WxH`**: a rectangle in picture pixels,
  inside the picture, each name once per atlas.
- **`edge=`** makes a **9-slice**: the outer band (in picture pixels)
  keeps its size while the rest stretches — corners fixed, edges
  stretch one way, the middle both. `edge=12` sets all four sides;
  `edge_left` / `edge_top` / `edge_right` / `edge_bottom` set one; the
  later word on the line wins (the `padding` rule). It goes on a grid
  line (every cell), a `slice` line, a whole-picture line, or — for an
  import — a `slice <name> edge=…` line in the atlas's block (the
  position still comes from the JSON). A corner draws at one epx per
  picture pixel; when the Image is smaller than two corners, every band
  shrinks together. A slice without `edge=` stretches whole, by `fit=`.
- **Import names**: the packer's file name with the extension dropped,
  lowercased, every character other than a letter, digit or `_` turned
  into `_`, and `_` in front of a leading digit — `buttons/Play-Hover.png`
  → `buttons_play_hover`, `01.png` → `_01`. Two files becoming one name
  is a build error naming both.
- **Trimmed imports**: a packer that trimmed empty borders off a sprite
  records its original box; the slice lays out and fits as that box
  (`aspect=natural` included) and draws only its pixels inside it, so
  turning trimming on or off never moves anything. Rotated frames are
  refused — turn rotation off in the packer.
- **Names are one namespace for the whole build** (code reaches them as
  `atlas::…`). Put shared atlases in a `uses` file: the same file under
  two pages is fine; two different `atlas icons` lines are an error.
  An atlas line sits at the top level of a file; its slices can be named
  anywhere below, and in a theme value (`$icon = toolbar.play`) or a
  widget param (`Tile icon=toolbar.play`).
- **Code sets slices like pictures**: `rt.set_prop(img, prop::SOURCE,
  atlas::ANIMALS[3])` — on a repeat's slots too (a
  repeat item carries no picture; the page's code writes each slot's
  Image).
- **Checked at build time**: the picture is read (its header only) to
  count grid cells and bound every slice, and `from=` reads the JSON; a
  folder behind an `.ignore` marker is refused like any asset.
- **`release=unused`** lets the app free the picture while no page names
  it, and decode it again when a page does — for big pictures a page
  shows now and then (a sticker sheet). Without it a picture stays
  decoded for the whole session once shown, which is right for anything
  shown often (the effects list, icons). It goes on the line that
  declares the picture: an `atlas` line, or an Image naming a file
  (`Image hero source="res://big.jpg", release=unused`). The picture is
  freed only when EVERY line declaring it says so — one line without it
  keeps it, the way one eager line makes a picture eager everywhere. An
  Image showing a slice declares nothing (put the word on the atlas
  line). Hiding or scrolling never frees a picture: the app frees only
  after a page closes, or after a page's code writes another picture
  over one it wrote (a category switch), with no ask from the code; a
  hidden or parked page still names its pictures.
- **Leave space between slices** (packers call it padding or extrude): a
  scaled, smoothed slice samples one pixel past its edge. A grid whose
  squares carry their own margin (a contact sheet) needs nothing.

Errors G2011–G2020 (docs/gogo-errors.md): the line's shape, a file that
cannot be read, `cell=` not dividing the picture, a slice outside it,
bands with no middle, `source=` naming no such atlas/cell/slice, a JSON
gogo cannot use, `window=`/`fit=` on a slice, one name declared twice,
`release=` it cannot use.
For example:

```text
ui/stickers.gogo:3: error G2013: `res://assets/stickers/animals.jpg` is 480x720 — that does not divide into 80x70 squares
```

## Properties

Every property is a gogo word, snake_case, checked against the node's
kind: a word no kind takes is build error G2001, a word that belongs to
another kind G2002. The words:

| Key | Meaning |
|-----|---------|
| `halign` / `valign` | WHERE the control sits in the available space: `halign=left/center/right`, `valign=top/center/bottom`, and in a Row or a Toolbar `valign=baseline`. One vocabulary under every parent. Position only; sizing is `width`/`height`. See Placement below. |
| `width` / `height` | HOW BIG: a number = that exact size (epx, and don't stretch); `hug` = natural content size; `fill` = take the leftover space; `fill(2)` = a double-weighted share of it; `hug(2)` = a weighted slot around a natural-size control. See Placement below. |
| `size=WxH` / bare `WxH` | Exact-size shorthand for both axes (`50x90`); omit a component to leave that axis alone (`x72`). |
| `min_width` `min_height` `min_size` | Minimum only — the control still stretches with its container. The "at least N, stretchy" spelling. Next to an exact `width=`/`height=` for the same side on one line it is a build error (G1019: an exact size is its own floor and ceiling) — except where a `when` block poses that side's size: there the floor bounds the posed values (D249), in every parent — and on a pane beside a `Splitter`, where the two limits say how far the bar goes. A floor that a style or a control's template carries stands beside a size written on the line that uses it, and wins. `min_size=44` is both sides; `min_size=x36` leaves the width's floor alone. With a hug cap it forms the min/max band — see Placement. |
| `margin=N` / `margin_left/top/right/bottom` | Margins CARVE the box the other keys produce on a free (`Layers`) child — SIGNED distances from the parent's matching edges: positive sits inside, **negative hangs past the edge**. On a filled/default axis they are insets (the unnamed edge stays flush); on an aligned axis they offset the near edge; on a centered axis the box is centered in the room they leave, so one margin shifts it by half; on an unaligned `hug`/exact axis they pin. `margin=N` alone is breathing room all around. A box that places its children itself (Column, Row, Choice, Flow, Grid, Tiles, a List's rows) refuses margins on them (G1014) — space them with `spacing`/`padding`/`gap`; the one body of a `Scroll` takes them. See Placement below. |
| `spacing=N` | Container separation (epx). Default 0 — children touch; no gap exists unless the file writes one (D244). |
| `outline_color` `outline_thickness` | A line just inside a box's edge, drawn over what is in the box, with the box's corners. It takes no room: where a border moves the content in by its thickness, an outline moves nothing, so `when hovered outline_color=accent` beside a plain `outline_thickness=3` is a ring under the mouse. One of the two alone draws nothing. Any box with a plate takes them; a shape (`Rectangle`, `Circle`) holds nothing and has its border. |
| `background` `corner_radius` `padding` `border_color` `border_thickness` | The box family, each key changing exactly its one thing. Any box takes them — a Label, an Image, a stack, a `Layers` — and the plate draws behind the content, covering the padding. Panels (`Panel`, and `View` roots) start as a **blank canvas** (WPF Border semantics — nothing drawn until a key says so); a Button starts with its default plate (spec "Default look") and `background=` recolors it; an Input starts with its dark plate and takes the same words, `border_dash=` and the four corner radii included. A bare Button shows no pressed look of its own: press feedback is yours to author with `when held background=`. `padding` also comes per side (`padding_left`, `padding_top`, `padding_right`, `padding_bottom`, mirroring `margin_*`) for WPF's per-side Padding thickness — asymmetric content air that still counts into a button's derived minimum. **Text leaves pad too**: `padding` is air between a node's box and its CONTENT — children or text — so `Label` and `Input` inset their own text (WPF's TextBlock/TextBox Padding ports verbatim). Drawing leaves (`Rectangle`/`Circle`/`Arc`/`Gradient`/`Image`) have nothing inside — outer air is `margin`. **`padding` is air INSIDE the border**: on a bordered node the content sits `border_thickness + padding` from the edge (WPF/CSS stacking — XAML Padding ports verbatim; a border alone insets content by its thickness), so a border can never paint over content and retuning one knob never re-derives the other. Fractional borders keep their declared thickness in the layout math and in the painted stroke (`border_thickness=1.5` paints 1.5 epx wide, antialiased). On a `Circle`, `border_color`/`border_thickness` stroke the ring instead (see Circle). On `Layers`, the `View` root and stacks, `padding` insets every child's placement and adds onto the box's minimum. **Corners also come per corner** (D135): `corner_radius_top_left`, `corner_radius_top_right`, `corner_radius_bottom_right`, `corner_radius_bottom_left` — named keys, so there is no corner order to memorize; the uniform writes all four, a per-corner key writes one, and later on the line wins (the `padding`/`padding_left` layering law). |
| `opacity=0..1` | The whole node's alpha, children included. |
| `brightness=0..1` | How light the node is drawn, children included: 0 black, 1 as written. A `Surface` and the shapes of an SVG that do not take the Image's `color=` keep their colors. |
| `pivot=0x0` | The 0..1 box point `scale` and `rotate` transform about; unset = the center (the old behavior verbatim). `0x0` holds the top-left still while a scale grows right and down; `1x1` swings a rotation on the bottom-right hinge. Same spelling as a Gradient's `from=`/`to=` box points; anything but a full 0..1 pair refuses at build. A look word (`when` responses restyle it), not itself animatable. Hits follow every motion channel — translate/scale/pivot through the moved rects, rotation by un-rotating the finger — so look and touch always agree. |
| `visibility=visible/space_only/gone` | The three-state triad (D133; the bool `visible=` is retired). `gone` hides and releases the space; `space_only` hides but keeps holding its layout slot — toggling it never moves a sibling (WPF Hidden). Hidden is hidden either way: hit-inert and unfocusable; `on:show`/`on:hide` track the pixels. `space_only` holds its slot under any parent. Code flips visible/gone with `Runtime::set_visible`. |
| `reveal_y=0..1` / `reveal_x=0..1` | The node's LAYOUT SPACE as a fraction — the smooth-slide primitive. `0` conceals (the node earns no room on that axis and its own box shrinks toward the edge it is aligned to: the left or top edge with no alignment, the right with `halign=right`, the middle with `halign=center`. What is INSIDE the box is cut at the part that shows: its text and children draw there only and take no touch outside it. The content keeps its size and travels with the box — it is laid out from the corner where the shown part starts, so a sheet with `valign=bottom` slides out through the bottom), `1` grants it all. The factor applies to the extent the node would otherwise have — natural size when hugged, the **stretched extent when filled** (a `width=fill` label in a 100-wide column at `reveal_x=0.5` gets a 50-wide box; a label with no width word gets half of its own text's width). It's a float, so poses flip it, `transition` rules tween it, anims drive it — and the whole document reflows smoothly. A concealed node is still **alive** (anims run, conditions poll) — `visibility=gone` stays the instant switch and zeroes the space. Any parent: in a container the siblings close up as the box shrinks; under `Layers` the box shows its fraction from the edge its alignment names. The channel exists only where DECLARED: a `when`/anim driving `x.reveal_y` without `reveal_y=` on `x`'s line is a build error. See the COOKBOOK smooth-slide recipe. |
| `font_size=N` | Font size (epx) of the node's own text and of the Labels inside it that write none of their own — see the font note below the table. |
| `letter_spacing=N` | On a Label: room added after each letter, in epx. Under zero the letters stand nearer. Capitals in a small size read better with some (`letter_spacing=1.8` at `font_size=13`), a large thin title with a little less (`letter_spacing=-2`). A Label of Markdown or with `Run`s keeps the font's own. |
| `font_color=#...` | Text color of the node's own text and of the Labels inside it that write none of their own — the text half of `background=` (what WPF calls `Foreground` and CSS calls `color`). Pairs with `font_size`. |
| `font_weight=bold` / `italic=true` | The node's own text in a weight (`thin`, `extra_light`, `light`, `regular`, `medium`, `semibold`, `bold`, `extra_bold`, `black`, or a whole number from 1 to 1000) or in italic: a Label's, a Button's, an Input's, a Check's, a Radio's, a Toggle's. **A family** (`$body = font_family { light = "res://fonts/Light.ttf" … }`, rows named by weight, by `<weight>_italic` or `italic`; `font=$body`) gives the file for the weight and the slant, the nearest it has; what it has not is drawn: thicker from 600 up, leaned for italic. A bold or italic word inside a text is in the family's file for it too, whoever writes the text: the file (`**big**`), Markdown, or code (`set_rich`). Not handed down: a Label inside a bold Button writes its own. A `Run` takes the two words for its words in a sentence (see Rich text). **Where the bold comes from with one file**, from 600 up: a variable font file whose weight axis reaches bold has a bold of its own, and the text is laid out in those letters, which are wider. Any other font file is drawn bold: its regular letters, thicker, in the room the regular text takes. Italic is the same: the file's own from a slant or an italic axis, else the upright letters skewed. **A box a `when` turns bold keeps its room**: with `when selected font_weight=bold` on a box or in its style, the box is as wide and as tall as its text in bold, picked or not, so picking a tab moves no tab. So it is in a family, where the bold is another file, and so are the next two. **Its words stay on their lines**: a wrapped text (`wrap=true`) of such a box ends each line where its bold text ends it, bold or not, so no word goes to the next line when the box turns bold; the regular lines end a little before the box's edge. **A `Run` keeps its words' room too**: with `when hovered font_weight=bold` on a `Run`, each word of the link is followed by the room its bold letters would fill, so the words after the link stay where they are when it turns bold (a comma or a full stop against the link moves with it). With an italic `when` the room kept is the upright text's. A bold code writes (`rt.set_prop(node, prop::FONT_WEIGHT, gogo_ui::FontWeight::BOLD)`) keeps no room: the box grows, as it does when its text changes. |
| `clip_text=end` / `clip_text=path` | A Label's text too long for its box is cut instead of running past it. `end` cuts it at the box's edge, or where its `padding_right=` starts. `path` keeps a file path's name and drops folders from its middle (`FanRust/…/ui/effect_select.gogo`); a file name too long on its own is cut at the edge, as `end` cuts. `none`, the default, is written only to turn a cut off in a `when`. **A cut Label asks for no width** (a caption in a tile is cut to the tile), **except in a `Row`**: there a cut Label with no width word (or `width=hug`) is as wide as its words while the Row has room, and the first to give way when the Row runs short, so a "Copy" button after a file's path stays in view (COOKBOOK, a file's path with a button). A Row that hugs in a Row gives way as far as its cut Labels can. A Button, a Check, a Radio and a Toggle take no `clip_text=` (G2002): give them a Label. |
| `min` `max` | A Slider's lower and upper bound. |
| `toggle` | `toggle=true` makes a Button latch: it holds `selected` while on. |
| `autorepeat_after_sec=0.5` | A Button that repeats while held: seconds from the finger's landing to the first `autorepeat` event. Written with `autorepeat_per_sec=` and heard by `on:autorepeat=` (G2024). |
| `autorepeat_per_sec=10` / `=[5, 30]` | `autorepeat` events a second after the first: one number keeps the pace even; `[from, to]` speeds it up, each wait shorter than the one before by the same step, from `from` a second to `to` (the higher). |
| `autorepeat_speed_up_sec=0.9` | With `autorepeat_per_sec=[from, to]`, and only then: seconds the pace takes to go from `from` to `to`. The waits while speeding up are a whole number, so the speed-up ends within one wait of the written time. |
| `touch_target=off` | Marks a deliberately small interactive control. Accepted and read by nothing yet: the Rust crate has no touch-target lint. |
| `touch_margin=7` / `touch_margin_left/top/right/bottom` | On a box that takes input: how far past its rectangle the box still takes the mouse and a finger (a hover, a press, a press's lift). What it draws, its size and its place in the layout do not change: two Buttons 14 apart with `touch_margin=7` leave no place between them that is neither's. A side's own word wins over `touch_margin=`. Where two margins hold one place the box whose rectangle is nearer takes it (as near as each other: the one drawn later). A margin never takes a place a control beside it draws on, and a control drawn over it takes what it draws on; it does take its place from what its box sits on (the List a row is in, a surface a Button floats over). A clipping parent cuts it where it cuts the picture. A `when` can write it (`when hovered touch_margin=20`), and code can (`prop::TOUCH_MARGIN`). 0 or more, and on a box that takes input alone (G0090). |
| `mouse_buttons=any` | On a box with `on:pointer=` or `on:pointer_multi=`: a press of any mouse button reaches its code, and the sample's `buttons` says which are down (a painting that pans with the middle button). Unwritten, or `primary`: the primary button alone, as a control takes it; a press of another button lands nowhere, its moves and its lift included. Beside such a wire alone (G0088). A Surface that has the mouse (`capture_mouse=`) hears every button whatever this word says. |
| `keyboard_target=off` | Takes a control out of keyboard focus (the WP app-bar pattern): Tab and the arrows skip it and it never shows a focus indicator. Code may write it (`set_prop_raw` with the word `off`) to take a control out of the Tab order without disabling it; `clear_prop` gives the file's word back. A control switched off while it has the focus keeps its place — Tab goes on from it — and answers no key. |
| `press_tilt=true` | A box that takes a press leans away under the finger while it is held, about its middle, as a tile of Windows Phone does: pressed at its right edge, that edge goes back. It lies back flat in 0.18 s when the finger lifts. It plays by itself, moves nothing else, and stands still when anims are off. `tap_pulse=true` is the swing after a tap; a box may say both. |
| `interactive=true/false` | THE input switch: `true` claims input for this control, `false` makes it hit-invisible (unlike `disabled`, no restyle). Per control — never the subtree. Interactive controls answer input by default, everything else is transparent; see Input. |
| `overlay=true` | THE layout-negotiation switch (D139), completing the node-role trio: `interactive=` is a control's relationship to input routing, `overlay=` to layout negotiation, `visibility=` to rendering presence. It cuts exactly one thing — the box's upward size contribution: no ancestor hug/minimum (and no scroll range) counts it. Everything else is untouched: placement (signed margins may hang it past the parent), draw order (declaration order, as always), clipping (a `Scroll` viewport still cuts it — a box that must beat a scroller is a popup, a different concept), hit-testing (hit order is draw order, last declared wins), focus, event routing. For boxes that sit on a parent without sizing it: touch-slop surfaces, finger pucks, drag markers, badges. Free parents only — permanent law, not a v1 gap: a flowed child holds a SEAT it can't refuse, and `Column { Layers { content ... overlay } }` already spells that case. The overlay's own inside still checks: its children validate against ITS box; a nested overlay is exempt only at its own parent boundary. Refused: with `visibility=space_only` (a seat-holder is not an overlay — a hidden overlay is `gone`), and `fill` on an axis the parent hugs with no non-overlay child (nothing determines the size). |
| `color` | The fill of nodes that OWN a plain color (`Rectangle`, `Circle`) — their fill *is* their color; it is also an `Arc`'s stroke and the filled part of a `Slider`'s track. On anything else it's an error that points to the right channel: text is `font_color=`, fill is `background=`, a `Gradient` paints its `stops=`, whole-control fade is `opacity=`. |
| `source` | An Image's picture file: `res://path` (an asset embedded at build time), or an atlas slice. A picture the program's code makes goes in a `Surface draw=picture`. See "Resource paths" below. |
| `on:<event>=...` | Wiring — see Events and triggers. |

Resource paths. Resource-typed properties take path strings that always
carry a scheme (`source="res://icons/undo.png"`; a bare `undo.png` is
refused, G0071 — a bare word could be a label or a path). `res://` is an
asset under the build's resource root, checked and embedded at build
time. An `Image`'s `source=` names such a file (or an atlas slice) and
nothing else: any other name — `preview://brush` — is a build error
(G2023) that names what to write, a `Surface draw=picture`, the box for
a picture the program's code makes. An **empty string means null** — no
load attempt (safe widget `$icon=""` defaults). A non-empty `res://`
path that fails to load is a build error.

Type names — one friendly name per concept: see the **Vocabulary** table at
the top. An unknown type word is a build error with a suggestion (G7011).
A property spelled in another dialect
is refused toward the gogo word (G2001, G0041): there is no alias table.

**`font_size` and `font_color` flow down to the text inside.**
`font_size`/`font_color` on a node style that node's own text and every
Label under it that writes none of its own (a `font_size` on a Button
with a body sizes the Labels in the body; a nearer one wins). Only the
kinds that show text take the words on their line (Label, Button, Check,
Toggle, Radio, Input); any other box sets them for what is under it with
a `theme` line in its body (`Panel { theme font_size=20 ... }`). The
page-wide default is a theme entry —
`theme { font_size = 20 }` in a shared include gives every Label in every
view that default, exactly like the font FAMILY (`theme { font = ... }`) — with
a nearer `font_size` still winning where set. Without one, the built-in
**15 epx default** applies (D88).

### Placement

Two questions, two props, one vocabulary everywhere: **where** (`halign` /
`valign` — position only) and **how big** (`width` / `height` — the sizing
triad). The same words mean the same thing under every parent, so a node
moved from a `Column` to a `Layers` keeps meaning what it says.

```gogo
Column spacing=8 {
    Label title text="settings", font_size=15
    gap 12                                              // one-off break (see gap)
    Button okButton halign=center, text="OK", min_width=120
}

Row spacing=8 {
    Label label text="Size", font_size=15, valign=center
    Slider sizeSlider width=fill, min=1, max=100        // takes the leftover
}

Layers screen {
    Rectangle scrim color=#000000B0, width=fill, height=fill
    Panel toast halign=center, valign=top, margin_top=20 { ... }
}
```

- **The default: a child takes the space its parent gives it.** An axis with
  NO placement key (no size, no alignment, no margin) takes the parent's
  extent: a `Column` gives a full-width slot (the cross axis fills), a
  `Layers` gives its whole rect (layers stack), a Button
  gives its content rect. Sizing, alignment and margins carve that down —
  per axis, so `width=fill` with nothing vertical fills both ways.
  One exception: content
  of the bare default `slot` (the inline marker — its children join the
  widget's own layout with explicit placement only, the shipped rule) keeps
  explicit placement only; content of a NAMED slot region fills the region
  like any free child. The document ROOT is no exception: it fills the
  rectangle the host lays it out in. A box that must keep its natural
  size opts out with `width=hug, height=hug`.
- **The triad**: `width=200` is exactly 200 epx (its content neither grows nor shrinks it);
  `width=hug` is natural content size; `width=fill` takes the leftover space.
  (`width=host` / `height=host`, the Godot version's word for an axis the
  host's code sizes, are gone — build error G0055; the host program sizes a
  page by the rectangle it lays it out in.) `min_width` is the "at least 200, still stretchy" spelling. Hug means
  natural size for wrap-text too (D254): a hugged wrapping `Label` measures
  at its UNWRAPPED single-line width, capped or not — wrapping happens only
  where a width binds it (`max_width=N/fill`, `fill`, a sized parent). A
  wrap that provably never binds is linted (G1004) instead of silently
  collapsing the box to a one-char-per-line sliver (the pre-D254 behavior).
  A `wrap=true, width=fill` Label INSIDE a hug parent has no frame to wrap
  at — the parent is asking the children how wide to be — and answers
  with its longest word only, so the box collapses to a one-word sliver;
  the compiler warns (G1004). Fill wraps where a real frame
  exists: a sized parent, a cap, or a seat's socket (D263).
  The own text of a Button, a Check, a Radio and a Toggle folds by the
  same rule with `wrap=true` (`Button b text="Save a copy", wrap=true,
  width=120`), and the control is as tall as its lines; beside a Check's,
  a Radio's or a Toggle's mark the text has the width the mark leaves.
- **Hug is LIVE** (D141): a content-sized box re-hugs whenever its content's
  size changes while the program runs — a child hidden or re-shown from
  code, text swapped, a picture landing. This covers every measured axis:
  explicit `hug` AND an aligned axis with no size key
  (`Panel valign=top { Column ... }` — the WPF StackPanel shape, which
  shrinks when rows hide).
- **The hug caps** (D132): `width=hug, max_width=336` (and the height twins)
  = natural size, at most the cap — wrap-text hugs its UNWRAPPED extent
  (every hug axis does, D254) and wraps only when the cap binds, which is
  how you spell a hugging label that folds on narrow screens
  (`max_width=fill` = wrap at the live frame). The box re-fits live when
  code-behind swaps its text. The cap holds for any box under any parent:
  a box never reports more than its cap, and content past the cap is CUT
  at the box, as at any written size (`width=200`) — the same as WPF,
  which clips when ink exceeds a `Max*` constraint (a third text line
  under `max_height` comes out sheared mid-glyph). Two children are let
  through: one that hangs out by a negative margin, and an
  `overlay=true` one. Two refusals remain (G1002): a cap that reads the
  parent's space on a stack's OWN stacking axis (`max_width=fill` in a
  `Row`, or any cap on a `fill` slot there) is circular — cap the stack
  itself; and `max_width=fill` / `max_height=fill` on a child of a `Flow`,
  which has no frame to read — cap at a number. Text that wraps is a
  `Label`'s, or the own text of a Button, a Check, a Radio or a Toggle
  with `wrap=true`.
- **The min/max band** (D135): `width=hug, min_width=100, max_width=300`
  clamps the natural size into the pair — below 100 the floor holds, above
  300 the cap binds (wrap-text wraps there). The floor beats the cap (WPF
  clamp order): a runtime `$param` floor that crosses above the cap wins.
  The contradictions are refused at build, for the width and for the
  height alike: a literal floor above a literal cap (G1013); a floor or
  a cap next to an exact size for the same side on one line (G1019: an
  exact size IS its own floor and ceiling — unless a `when` poses that
  size, which the floor and the cap then bound); and a floor on the side
  `aspect=` works out (G1017: the ratio sets that side). A floor under
  `fill` stays legal: "at least N, still stretchy".
- **`max_width=fill`** caps at what a `fill` axis would GET — parent frame
  minus region padding minus margins, live across resizes. Margins bind the
  measuring frame like they inset fill, whatever the alignment, and a
  centered box sits in the middle of the room they leave: `width=hug,
  max_width=fill, halign=center,
  margin_left=12, margin_right=12` is the toast shape — hug the text,
  center it, wrap at live width − 24.
- **The capped fill** (D245): `width=fill, max_width=380, halign=center`
  (and `max_height=` on `height=fill` the same way) = the available
  space, never more than the cap.
  Narrower screens fill edge to edge like plain `fill`; when the cap binds,
  the stated side places the box (`halign=left`, `right` or `center`), and
  with no side written the box is centered, as WPF's Stretch + `MaxWidth`
  does. The
  centered-column-with-a-maximum shape: the effects catalog is
  `width=fill, max_width=380, halign=center` where shipped wrote
  `VertWrapPanel MaxWidth="380"`. On a stack's own stacking axis it is
  refused (G1002: the slot is the frame there) — cap the stack. Margins inset the
  measuring space; the floor beats the cap (D135). A `Scroll` takes the
  cap like any box, and `max_width=fill` on a fill axis is accepted and
  changes nothing (with `halign=center` it is refused, G1011).
- **`aspect=`** (D133): the shape of the node's OWN rectangle (the space
  layout gives the node itself, not its parent) as a ratio — a number
  (width/height: `aspect=1` square, `aspect=1.78` 16:9) or `natural` (the
  shape of the picture an `Image` or a `Surface draw=picture` shows). The
  axis you spelled drives, the axis you didn't
  is derived; both `fill` + aspect = the largest ratio rectangle that fits
  the space the parent offers, centered (WPF Uniform). Both spelled is an
  error; `hug`/`max_*=` don't combine (v1). Numbers solve under free
  parents; `natural` follows the picture's own ratio everywhere (the
  bitmap-exact Tiles cells). Nothing spelled: a number fits like both
  `fill`; `natural` takes the width its parent offers and derives the height.
- **`fit=contain/cover/distort`** (D133, `Image` only): how the bitmap maps
  into the Image's own rectangle, orthogonal to how that rectangle is sized
  — `contain` letterboxes (default), `cover` fills and clips, `distort`
  stretches. Replaces the retired `stretch_mode=`/`expand_mode=` consts.
- **Weighted fills**: siblings with `width=fill(2)` and `width=fill` split
  the **leftover** space (what remains after fixed/hug siblings take their
  minimums) two-to-one — weights are ratios, not fractions of the parent.
  `hug(2)` is the rare "weighted slot around a natural-size control" combo.
- **Alignment is position only**: `halign=center, width=fill` is a build-time
  error (fill leaves nothing to position — use `hug`). In a `Row`/`Column` the
  cross axis is where alignment shows; on the main axis a child takes its
  own size unless it fills.
- **`valign=baseline`, in a Row or a Toolbar**: the letters of the boxes that say it
  stand on one line, whatever their font sizes
  (`Row { Label title font_size=20, valign=baseline; Label status
  font_size=12, valign=baseline }`). A Label, a Button, a Check, a Radio, a
  Toggle and an Input stand with their first line of letters, wherever it is
  in the box; a box with no text of its own (an Image, a Rectangle) stands
  with its bottom on the line, as a picture among words does. The one with
  the most over its baseline sits at the Row's top, and the Row is as tall
  as what is over the line and what is under it. In a Toolbar they are in
  the middle of its height together, as each other tool is by itself; one
  that wraps has a line of letters in each of its lines. On a screen the letters
  stand on one row of pixels at every scaling, which no margin gives: each
  text stands on a pixel of its own. Out of both, and on a box that
  holds boxes, it does not build (G1022); written there by code, it is
  `top`.
- **Margins carve — they never pick the sizing mode.** A margin places the
  node's edge at a signed distance from the parent's matching edge —
  positive inside, **negative past it** — and what it does follows from
  what the axis's box already is:
  - **default / `fill` axis** → an INSET of the filled box; the unnamed edge
    stays bound at inset 0 (the WPF Margin-under-Stretch reading — signed,
    so a node can exceed its parent). `Rectangle strip margin_bottom=-10`
    on a free child spans its parent and hangs 10 epx below it.
  - **aligned axis** → an offset of the near edge (`valign=bottom,
    margin_bottom=90` sits 90 above the bottom). A margin on the far edge
    of an aligned axis is accepted and does not move the box; it still
    counts into what a hugging parent holds and narrows a
    `max_width=fill` cap. On a centered axis the box is centered in the
    room the margins leave: one margin shifts it by half of itself, two
    by half their difference.
  - **`hug`/exact axis with no alignment** → a PIN: the pinned edge moves,
    the other follows at size distance (declared size, else the live
    minimum), and grow points away from the pin.
  The `margin=N` shorthand is breathing room: insets all around on
  default-filled axes, the touched edges under alignment (`halign=right,
  valign=bottom, margin=16` keeps meaning "a fab, 16 off the corner").
  **Two per-edge keys bind both edges** — the box spans them (a declared
  size there over-constrains and errors). A document ROOT follows the
  same rules against the rectangle the host gives it: a lone margin
  there insets the filled root, it does not pin it. Under a box that
  places its children itself (a Column, a Row, a `choice`, a Flow, a
  Grid, Tiles, a List) margins are a build error (G1014) — space those
  children with `spacing` / `gap`, or `padding` on the parent. The one
  body of a `Scroll` takes margins.
- **`anchors=` / `offset_*` were removed** — placement says it all now. The
  old escape hatches translate mechanically: overhang = a negative margin
  (plus an explicit size for an exact box); off-screen parking = a negative
  pin past the whole box (`valign=bottom, height=50, margin_bottom=-90`);
  "offsets an anim drives" = the motion channel (`translate`, below) or an
  `arrangement` when the pose stands.
- (`inset=N` and `size_flags_*` are gone — G2001 and G0041: a bare child
  already fills, and `margin=N` carves that box; a document root fills
  the same way, with nothing spelled.)
- An anim line may move a size, a margin or a padding (see Motion: the box
  is laid out again on every frame of the play); `halign`/`valign` are no
  anim targets. Arrangement `when`
  responses may overlay `margin_*`/`width`/`height`/`min_width`/
  `min_height` per node, and that pose holds for as long as the
  arrangement does.
- Don't confuse `halign` with `horizontal_alignment`: `halign` places the
  control; `horizontal_alignment`/`vertical_alignment` place *text* inside a
  Label's own box.

### Zoom — a box at another size

`zoom=1.25` on any box shows it and all in it a quarter larger, and lays
it out again: letters, icons, padding, gaps, row heights, corners. Lines
wrap anew and what is beside it makes room.

```gogo
View notesPage {
    Row width=fill, height=fill {
        List notes width=200, height=fill, row_height=28,
            on:zoom=NotesZoomed {
            repeat titles as $title by $title {
                ListItem width=fill {
                    Label text=$title, font_size=13
                }
            }
            empty { }
        }
        Column width=fill, height=fill, zoom=1.5, padding=8 {
            Label text="Half as large again, its padding of 8 too"
        }
    }
}
```

- 1 is the size as written, 0.1 the least, 10 the most. A zoomed box in a
  zoomed box multiplies: 2 in 1.5 shows at 3.
- **`on:zoom=<name>` lets the person zoom**: Ctrl and the wheel over the
  box, two fingers on a touchpad, Ctrl+0 for the size as written. The box
  hears the zoom to take, worked out: a notch is a tenth, 1 is hit on the
  way past it, 0.5 and 3 are the ends. The code writes it
  (`host.ui.runtime.set_prop(NAMES.notes, prop::ZOOM, to)`), on as many boxes as
  are to share it. With no such line under the mouse, Ctrl and the wheel
  scroll.
- **A step of your own**: the event says what the person did too (`by`), and
  `ZoomSteps { notch: 1.01, least: 0.25, most: 8.0 }.zoomed(from, by)` gives
  the zoom: here a notch is 1 %. Two fingers on a Mac's touchpad zoom as far
  as they move, whatever a notch is.
- A zoom written from code glides there in a tenth of a second, its
  letters sharp on the way. `set_prop_instant` is there at once. `when`
  lines do not take it (`scale=` is for a look that answers a press).
- What is under the mouse stays under the mouse in a box that scrolls.
- A size that code writes on a box inside (`set_prop(…, prop::WIDTH, …)`)
  is multiplied too, as if the file said it. A place that code reads
  (`layout.rect(…)`) is the one on screen: divide by
  `resolved().zoom_of(node)` before writing it back.
- A `Surface draw=commands` draws letters of a size of its own at that
  size times `out.zoom()`. A `ChildPage` shows its page at the zoom. The
  reach of a finger around a small button, and an `AdBanner`'s banner, stay
  as they are.
- A `Dock` makes its strips of tabs itself:
  `host.ui.set_dock_strips(NAMES.panes, prop::ZOOM, to)` zooms them all.
- `scale=` makes a picture of the box larger and moves nothing around it.

### View — the screen root

The root keyword set is **{`View`, `Panel`}**: a file announces itself as a
SCREEN or a COMPONENT in its first word (grammar, not convention). `View` is
the screen: the host program lays this node out in the rectangle it
passes, and its children place **freely**
(`halign`/`valign` + margins), so the natural first draft of a dialog
compiles with no wrapper:

```gogo
View settingsSheet {
    Panel card interactive=true, margin_left=40, margin_right=40,
            valign=center, background=#1F1F1FFF, padding=12 { ... }
    Button closeButton 44x44, halign=right, valign=top, margin_top=12 { ... }
}
```

- **Defaults**: transparent background + `width=fill, height=fill` — the
  incantation every view used to open with, baked in. Anything the file
  spells wins (an explicit `background=`, a `halign=`/`width=` on that axis,
  a bare size); the defaults only fill silence. The root is also
  input-transparent like every passive node (see Input) — `interactive=true`
  on the root declares a full-screen surface.
- **Free placement + content minimum**: root children take the Layers
  treatment (later = on top, margins pin), and the root reports its biggest
  child as its minimum — a hug-placed root (a corner chevron) sizes to its
  content, live. A root that fills the screen follows the same rule: a
  child wider than the screen makes the root wider than the screen, and
  every `width=fill` box in it too. Write `overlay=true` on that child,
  or put it in a `Scroll`, and the root stays as wide as the screen.
- **The root plate**: `View background=..., corner_radius=...,
  border_*=...` draws on the root itself, as on any box (a Column, a Row
  and a `Layers` take the same words). `padding` on the root
  insets every child's placement (D114) and counts into the derived
  minimum.
- **One position**: `View` inside the tree errors (inner free placement is
  `Layers`, a styled box is `Panel`); a root that is neither `View` nor
  `Panel` errors (G7003, naming both doors).
- **The `page` block**: `page { backdrop  View root { … } }` says what
  the page is made of, bottom first. `backdrop` (a keyword, alone on the
  block's first line) says the page is drawn on the host program's
  backdrop page; gogo notes it in `Page::has_backdrop` and draws nothing
  for it. It stays still while the root slides. A bare root means
  `page { root }`. Out of shape: G7021.
- **`backdrop in=<box>`**: the backdrop shows in that box of the page,
  not the whole window (`Page::backdrop_in`). The box is a named box the
  page's own file writes; a widget's part or a node of a `repeat`'s row
  is G7025. The host program lays its backdrop page out in the box's
  rectangle at rest, on whole device pixels, and draws none of it while
  the box is not drawn. A saved file that names another box needs a
  rebuild.
- **`backdrop page="<file>", on:<signal>=<Handler>`**: the page hears
  the backdrop page's signals (`backdrop page="board_page.gogo",
  on:marked=BoardMarked`). The program's code picks the backdrop page,
  so `page=` names its file (`Page::backdrop_page`); each `on:` word
  wires one of its signals to a handler of this page, as on a
  `ChildPage` line, and the signal comes on the page's root. The page
  on top gets the backdrop's signal. Close it, and the page under it
  gets the signal at once, even while the closed page is still sliding
  away. If the page on top doesn't wire the signal, nobody gets it. An
  `on:` word with no `page=`, a signal the file does not declare, or
  one wired to an action: G7024. `page=` with no `on:` word, or one
  that names no page: G7021. A saved file that names another page
  needs a rebuild.
- **A page's signals**: `signal` lines in the `page` block, above the
  root, say what the page tells the page that shows it
  (`page { signal start_pressed  View root { … } }`), in the words of a
  widget's `signal` line. The `ChildPage` line that names the file wires
  them (ChildPage, below); for the backdrop page, the `backdrop` line of
  the page on top of it.
- NOT hidden by default: `visibility=gone` is state the file declares, never
  an identity default.

### Panel — the component root

A file whose root is `Panel` is a COMPONENT: the root IS the styled box — a
toast banner, a progress track. No wrapper node, no extra nesting; the
file's children place freely inside it (`halign`/`valign` + margins), as
under a `View` root; `padding` and the border inset them the same way in
both:

```gogo
$tip_size = 20

Panel tipPanel background=#000000FF, padding=12, valign=top, width=fill,
        visibility=gone, margin_left=12, margin_right=12, margin_top=180 {
    Label tipText text="", font_size=$tip_size
}
```

The host program shows a component like any page: it lays it out in the
rectangle it chose for it — the whole window, or a box inside another
page. Pick by concept: *is this file a screen the app shows, or a box the
app embeds?* The first word answers it for every future reader. (Inside a
tree, `Panel` stays the ordinary styled box it always was — root position
is what makes it a component.)

Like every gogo Panel, the root starts on the blank slate: where the file
doesn't speak `background=` (node line or style), nothing is drawn.

**The root places itself in the rectangle the host gives it**: `width=fill`
/ `valign=top` / margins on the root are read against that rectangle,
exactly as a child's are read against its parent.

### gap — space in a stack

`gap` is the one-off break between stack children — a structure word
(lowercase, like `row` and `skip`: never named):

```gogo
Column spacing=8 {
    Label title text="Brushes"
    gap 12        // fixed: 12 epx along the stack's axis
    Row { ... }
}
Row {
    Label caption text="Size"
    gap fill      // elastic: pushes what follows to the far edge
    Button close text="X"
}
```

- `spacing=` is the uniform air between EVERY pair of children; `gap` is the
  one-off — a bigger break between groups, or the classic push-apart.
- Row/Column only. Elsewhere the error routes to the owner of spacing there:
  Flow and Grid → `spacing=` (a Grid's gutters; `row_height` sizes a
  row, it is not a gap), Layers → margins.
- One size word, nothing else — no name, no props, no children. Space you
  must ADDRESS (name, style, animate — e.g. a when-collapsed spacer) is a
  layout element: spell it as a real node.

### Layers

`Layers` is **free placement + z-stack**: `Column` stacks children on y,
`Row` on x, `Layers` on z. Children overlap in declaration order (later = on
top) and place themselves with the normal placement vocabulary — nothing
arranges them for you:

```gogo
Layers screen {
    Rectangle bg color=surface, width=fill, height=fill   // backdrop = a layer
    Image photo width=fill, height=fill
    Panel toast halign=center, valign=top, margin_top=20 { ... }
}
```

What it does:

- **It has a minimum size**: the element-wise max of its visible children's
  minimums, so a `Layers` inside a `Column`/`Row` takes its biggest child's
  space instead of collapsing to zero. `min_size=` on the Layers itself still
  combines via max; `fill` children typically contribute 0 — they adapt to
  the Layers, not the other way around.
- **It takes `padding_*`** (D114): the declared air folds into every child's
  placement — `Layers padding_left=10, padding_right=10 { ... }` insets its
  content with no `Panel` wrapper — and adds onto the derived minimum.
  Asymmetric padding shifts a centered child to the padded box's true
  center, and an axis with nothing declared starts AT the padding instead of
  parked at 0, exactly like a slot region (§3.4).

Like all passive structure it is input-transparent (see Input); a Layers
that IS the gesture surface — the whole-row drag idiom — declares
`interactive=true`.

A Layers takes the plate words like any box: `background=`, a border and
`corner_radius=` draw behind its children, with no `Panel` wrapper. The
backdrop can also be the first layer (tint or fade it like any other
node).

### Grid

Shared tracks across rows — the layout `Row`/`Column` can't say (label
columns that line up, spans, weighted splits). No coordinates: one Grid uses
exactly ONE of two placement forms, and errors route between them.
`spacing=` puts the same gutter between every pair of tracks AND every
pair of rows — the word Column/Row/Flow use (decided 2026-08-30); no
spacer tracks or `skip`s needed for air.

**Row form** — placement IS structure. `cols=` is the signature every row is
checked against; cells walk left to right:

```gogo
Grid cols=[hug, fill, 60] {                 // tracks: epx / hug / fill(n)
    row { Label lbl text="Size"; Slider s; Label val }
    row height=fill {
        Image preview col_span=3            // spans are plain cell props
    }
}
```

- Row heights come from their `row` block (`height=` in the same triad, default
  `hug`; `row_height=` on the Grid line sets a uniform default). There is no
  `rows=` list — nothing to desync when you reorder.
- `skip` spells every interior hole, one per empty track; trailing tracks
  may simply be omitted. A `row_span` OWNS the tracks it covers below — each
  covered track is written `skip` there (the error walks you through it).
- Spans past the last row/column are build errors (WPF silently clamps).
  Overlapping spans are unrepresentable: a whole-grid overlay (WPF's
  `RowSpan=99` scrim idiom) is a `Layers` sibling instead, and crossing
  guides decompose into one grid per axis.
- Cells place inside their cell with the normal vocabulary (halign/valign;
  the default fills the cell). Weights belong to TRACKS: `width=fill(2)` on
  a cell is an error routing to `cols=`.

**Areas form** — placement by NAME, for page shells (CSS grid-template-areas
with heights riding each row):

```gogo
Grid cols=[hug, fill],
     areas=["header header : 60",
            "nav    body   : fill",
            "footer footer : 40"] {
    Panel header { ... }                    // children bind by node name
    Column nav { ... }
    Rectangle footer color=charcoal
}
```

One quoted string per row (CSS's own spelling); every row ends with its
`: height` — REQUIRED (a missing one is a build error; `row_height=` belongs
to the row form; D89: a silent `hug` default made dead space under the grid
hard to diagnose); `.` marks an empty region; every area must be one
contiguous rectangle; an area with no child is only a warning. Heights are
literals here ($refs need the row form).

Track behavior: a hug track sizes to its single-span
cells' max minimum, spanned deficits spread into hug tracks; the grid's
minimum is the track sums (fill content included); fill tracks split the
leftover purely by weight — WPF star parity: squeezing a grid below its
minimum crushes fill content proportionally rather than lying about ratios.
An advisory lint (D89) flags a `height=fill` / `width=fill` grid none of
whose tracks is `fill`: the leftover space after the last row/column is
dead — give one track `fill`, or size the grid `hug`.
An invisible cell keeps its cell but stops contributing size (WPF
Collapsed). Uniform flowing mosaics (N thumbnails a row) are `Tiles`;
generated repetition (calendars, tables) waits for `repeat`.

### Tiles

The unit-lattice wrap panel (D94) — the phone-launcher mosaic. Where Grid
promises *placement is structure*, Tiles promises the opposite: cells flow in
declaration order over `cols=` equal-width units and placement EMERGES —
first-fit wrap, no backfill, so a span that can't fit heads the next row and
the vacated tail stays empty.

```gogo
Tiles gallery cols=2 {
    Label title text="top picks", full_row=true    // the whole row
    Panel a { Image source="res://a.jpg", aspect=natural }
    Panel b { Image source="res://b.jpg", aspect=natural }
    Panel wide span=2 { ... }                      // two units of width
}
```

- `cols=N` (required — the count every `span=` is checked against) splits the
  Tiles' width into N equal units; it is a LIVE property, so code can
  re-pack the mosaic (`rt.set_prop(tiles, prop::COLS, 3)`).
- `spacing=N` puts N between the columns and between the rows, as on a
  Column or a Grid; with none written the cells touch. A cell of two
  units covers the gutter between them.
- `cells=lattice` (the default) or `cells=natural` (D112): with `natural`
  every cell is as wide as its own content and the row wraps where the next
  one would not fit — a names-only catalog, a row of tags. `span=` says
  nothing then (there is no unit to count); `full_row=true` still takes the
  row and an exact width still packs at that width. A cell wider than the
  Tiles is capped at the Tiles' width — give a chip's label `wrap=true` and
  a long name folds inside that row instead of running off the edge. Live
  like `cols=`, and a pose may
  flip it (`when names { panel.cells = natural }`) — one list, two packings:

  ```gogo partial
  Tiles catalog cols=2, cells=lattice {
      Label title text="top effects", full_row=true
      Panel colorize { Image .PictureOnly source="colorize.jpg", aspect=natural; NameChip text="Colorize" }
      Panel darkDream { Image .PictureOnly source="dark.jpg", aspect=natural; NameChip text="Dark Dream" }
  }
  when names { catalog.cells = natural }   // chips pack at their own width
  ```
- Cell props: `span=K` takes K units (over `cols=` is a build error);
  `full_row=true` takes the whole row at any column count (exclusive with
  `span=` — a full row IS the whole span).
- Cell HEIGHT is the cell's own content, top-aligned in its row; the row is
  as tall as its tallest cell. There is no lattice quantum for heights: an
  `Image` with `aspect=natural` makes the bitmap's ratio
  size the tile (square bitmaps → square tiles) — WPF's measure-with-
  constraint answer without the constraint protocol.
- An invisible cell REFLOWS away entirely (wrap semantics — Grid keeps the
  cell, Tiles doesn't have one to keep).
- Width feedback: like a wrapping Label, the minimum HEIGHT depends on the
  granted width. The minimum WIDTH is the widest cell's
  OWN minimum — never zero, so a hugging parent still
  grants a real width instead of deadlocking the pack at 0, and never
  lattice-scaled: oversized content never widens the mosaic.
- Content too big for its cell is the content's to fix:
  `clip_text=end` on a Label (a
  clipping Label demands no width — how tile captions truncate), a
  `clip_contents=true` wrapper for anything else, or a wider cell (`span=`).

Use `Flow` when items should keep their natural sizes; `Grid` when rows and
columns are addressed structure; `Tiles` when equal columns rule and content
flows through them.

**How wide a Flow is.** `width=fill` (or no alignment): the Flow takes the
width it is given and every row starts at its left edge. A hugging Flow
(`halign=center`, no width) packs its rows into the width it is offered,
then is as wide as its widest wrapped row. So
`Flow halign=center` is a centred block of full rows, and a short last row
starts at the block's left:

```gogo
Column width=fill {                 // 350 wide
    Flow cells halign=center {
        Rectangle a 100x10
        Rectangle b 100x10
        Rectangle c 100x10
        Rectangle d 100x10
        Rectangle e 100x10
    }                               // rows of 3 and 2: the block is 300 wide at x=25
}
```

What a Flow asks its parent for (its minimum) stays the widest single
item: a Flow can always wrap down to one item per row.

### Safe-area insets — the `safe` value

`safe` is a length value for the padding/margin families: the screen's
safe-area inset for that edge — camera cutout, rounded corners, home bar —
written by the host program whenever it changes:

```rust
    // The screen's insets in epx: left, top, right, bottom.
    host.rt.safe = EdgesEpx::new(0.0, 24.0, 0.0, 0.0);
    host.rt.dirty = true; // a plain field: say that the page must lay out again
```

```gogo
Layers screen {
    Image photo width=fill, height=fill      // full-bleed — under the cutout
    Layers content margin=safe {             // carved clear of every inset
        Column links halign=left, valign=top, margin_left=30, margin_top=20 { ... }
        Button back halign=left, valign=bottom, text="back"
    }
}
```

- **Opt-in, per edge**: write only the edges the element actually REACHES —
  a left-docked sidebar says `padding_left=safe` and never names the right
  (an inset for an edge the element can't meet would only add dead space;
  user-caught, D73/D74). `padding=safe` / `margin=safe` are defined sugar
  for the four per-edge keys, each edge reading its OWN inset.
- **Both families, one value**: `padding_*=safe` counts into the hug and
  sits under the background/hit rect (bars, scroll content);
  `margin_*=safe` pins/carves a free child (a close button riding the top
  inset; a full-screen `margin=safe` layer is the classic safe frame).
  Any other key errors — `safe` is an edge inset, and only edge keys have
  an edge to read (`spacing=safe` routes there).
- Design offsets and insets compose STRUCTURALLY, same as ever — by
  nesting, never arithmetic: the outer element carries `safe`, the child
  its design value (`margin_top=20` inside a `margin=safe` layer reads
  "20 epx below whatever the cutout needs"). No code-behind re-deriving
  offsets on rotation.
- Content that must **scroll under** a cutout pads the scroll CONTENT:
  `Scroll { Panel padding_left=safe, padding_top=safe { ... } }` —
  at rest content starts clear of the cutout, scrolled content glides
  under it and clips at the physical screen edge (COOKBOOK "scroll under
  the notch"). Insets that frame the viewport instead would cut scrolled
  rows at the safe line in mid-air.
- Full-bleed content (backdrops, canvases, scrims) simply names no safe
  edges.
- Insets are epx, like every length: the OS reports device pixels, and the
  host divides by the display's scale before it writes them. Every `safe`
  padding and margin follows at the next frame (orientation flip, inset
  simulation).

### Scroll

`Scroll` owns touch panning itself (WPF-ScrollViewer style), so it works
with **no input tuning**:

- A drag starting on any child — including plain buttons — pans the list once
  it travels past the pan dead zone (16 dp under a finger, 4 under a
  mouse: "Dead zones" below), and the child's press is
  cancelled: `activate` only
  ever fires for genuine taps. **The direction the finger commits to
  decides who gets it** (decided 2026-08-30): once past the deadzone the
  drag's dominant direction is read once. A Slider keeps a sideways drag
  (its own axis) and a Toggle keeps a drag it already started; otherwise
  the innermost Scroll or List that scrolls THAT way and has somewhere to
  go takes the gesture and the child's press is cancelled (a Slider's
  value goes back to where the finger found it). If nothing around the
  child scrolls that way, the child keeps the finger for good — a
  sideways drag on a Button in a vertical list steals nothing.
- Releasing mid-pan glides with velocity (WP's flicks outrun the finger,
  then decay); touching a gliding list stops it without pressing what's
  under the finger (a glide slower than 60 epx a second stops and the
  press goes on to what is under the finger).
- Edges are springy (Windows-Phone feel): content pulls past its limit with
  a diminishing give and springs back on release; a glide that hits an edge
  is absorbed and settles back.
- The glide and spring numbers are fixed in the crate; a file cannot tune
  them (`fling_boost=`, `spring_stiffness=` and their kin are not gogo
  words). Gesture thresholds are epx (design units, D95), so one flick
  feels the same in a desktop window and on a 3-px/epx phone.
- The mouse wheel: gogo's own `Input::wheel` steps a Slider or Toggle
  under the pointer and pans nothing. A TurboDot program pans the
  nearest `Scroll`, `List`, `Tabs`, `Tree` or `Document` under the
  mouse along the way it pans: up and down, and sideways for a strip (a `List` or a
  `Tabs` laid as a row, a `Scroll allow=horizontal`). A box that pans
  both ways, and a `Document` whose lines do not fold, moves sideways with
  Shift held. Two fingers that go left or right on a touchpad move the nearest
  box that pans sideways. The wheel finds its box as a
  finger does, so a box that takes no input (an empty `Layers` over the
  page) does not stop it. A list that shows all it has leaves the turn to
  the one around it; one at its end keeps it. So does a page in a
  `ChildPage` with nothing to turn there: the page around it scrolls. From code:
  `host.ui.scroll_by_wheel(at, notches, mods)`, for a page that lies over
  another and takes its mouse.
- The mouse's middle button, in a TurboDot program, drags a
  `Scroll allow=both`, or a `Document` whose lines do not fold, that has more
  than it shows, as a hand moves a map. Not
  over a box with `mouse_buttons=any`, which hears that button, nor over a tab,
  which it closes.
- **Content takes the viewport** (D94): an unkeyed axis on the Scroll's child
  sizes to the viewport and scrolls past it when its minimum is larger — the
  WPF ScrollViewer reading, and the one CONTAINER case of the free-fill
  default. A declared
  `width=`/`halign=` keeps its meaning, per axis.
- **An axis that does not pan holds its content to the viewport** (D109):
  there the viewport counts like a width you wrote, so `fill` content stays
  on screen and wrap text wraps at the viewport. One line too long to wrap
  is cut at the edge on its own; it no longer widens every full-width row
  with it. The Scroll asks its parent for no more than it is offered on
  that axis, so one long line never grows the page past the window:

  ```gogo
  Scroll allow=vertical {
      Column width=fill {
          Label text="one line far wider than the phone"   // cut at the edge
          Label text="a paragraph", wrap=true, width=fill  // wraps on screen
      }
  }
  ```

  Heights are measured without a budget, so a sideways Scroll holds its
  content's height when its own height is a number or comes from one
  (`height=60`, `height=hug`, inside a box with a written height).
- **A Scroll pans down; `allow=` names any other way** (D138; FanRust
  D327): with no `allow=` a Scroll pans down only. Its content is as
  wide as the Scroll, so text with `wrap=true` wraps on screen, and a box
  too wide to wrap pokes past the edge on its own. Its width is a box's
  width like any other (`fill`, a number, `hug`, `width=hug,
  max_width=fill`). Down, the triad decides: a `hug` height is
  content-sized and has nothing to scroll; a number, `fill` or no height
  word scrolls. `allow=vertical|horizontal|both` names the pan axes
  outright and owns both axes when present — listed axes scroll, the
  rest are off: a strip that pans sideways is `allow=horizontal`.
  `Scroll height=100, width=hug` is a menu: as wide as its widest row,
  exactly 100 tall, panning down.
- **`bars=` says when the scrolling axes' bars show** (D138):
  `auto|never|always|reserve`. `auto`, also with no word: the bar lies
  over the content and takes no room. It fades in while the mouse is over
  the Scroll or the Scroll moves, rests half a second, and fades out;
  content that fits shows none. `never`: no bar, the axis still pans
  (the handheld look). `reserve`: as `auto`, beside the content instead of
  over it, with that room held at all times. `always`: that room held,
  and the bar there at all times, with nothing to scroll too. Inert on a
  non-scrolling axis. A `List`, a `Tree`, a `Tabs` and a `Document` read
  the word the same way.
- **`scrollbar_side=top|bottom|left|right` says where a bar lies**: `top`
  and `bottom` place the bar that goes sideways, `left` and `right` the one
  that goes down. With no word they are at the bottom and at the right. A
  `Tabs` has its bar at the top: the bottom is where a tab meets its page.
  Room that `bars=always` or `bars=reserve` holds is on the bar's side. A
  side the box never has a bar at is a build error (G1023).
- **The mouse drags a bar by its grabber.** A press beside the grabber
  scrolls one page towards the mouse, and page after page while it is held,
  until the grabber is there. Neither moves the keyboard cursor or picks a
  row. A bar is 10 epx thick. After a finger, and on a box less than 80 epx
  across the bar (a strip of tabs), it is 4; a finger drags the content,
  never the bar. On such a strip a press on the bar is for the tab under
  it, and a drag from the grabber moves the bar.
- **A capped hug axis scrolls PAST its cap** (D138 — the List D124
  doctrine on Scroll): `height=hug, max_height=300` follows the content up
  to 300 epx, then the axis scrolls. The contradictions are build errors
  (G1020): a hug axis capped with `max_*=fill` (it would grow with its
  content and never scroll — write `fill` for an axis that scrolls past
  its frame, or cap at a number); a bare hug axis that pans, listed in
  `allow=` or aligned with no size word (it would be 0 long: a panning
  axis asks its parent for no room); and a capped axis left out of
  `allow=` (cut at its cap with no way to scroll). A Scroll that pans no
  way — a hugging height and no `allow=` naming a side — warns (G1021):
  a strip that pans sideways says `allow=horizontal`.

### Input

One sentence covers the model: **interactive controls (`Button`, `Slider`,
`Input`, `Scroll`, …) answer input by default, everything else is
transparent, and `interactive=true/false` overrides that — per control, like
any property.**

```gogo
Panel card interactive=true, background=#1F1F1FFF { ... }  // a plate that blocks
Button demo text="OK", interactive=false                   // hit-invisible, undimmed
Rectangle shield interactive=true, color=#00000000         // the catcher idiom
```

- `interactive=true` claims input for THIS control (its rect becomes a hit
  target: a tap on it stops there and presses nothing behind or around
  it, not even a Button it sits in; a drag on it still pans the Scroll it
  sits in). `interactive=false`
  makes an interactive control hit-invisible — unlike `disabled`, it never
  restyles. Neither touches the subtree: children keep their own behavior.
- Passive means every display/layout built-in (`Panel`, `Rectangle`, `Image`,
  `Label`, `Layers`, `Row`/`Column`, `Grid`, `Tiles`, `Circle`, `Gradient`,
  the `View` root) — none of them ever claims a press. Button content can't
  steal the button's press *by construction* — WPF's null-background
  hit-invisibility, as the whole model rather than a special case.
- **Region silencing is a catcher**: input is per-control, so "block
  everything over there" is an invisible `interactive=true` plate drawn over
  the region (the `shield` above). `interactive=false` on a passive container
  is a no-op.
- Legal in `when` blocks like any bool (`when held shield.interactive=true`)
  — applies instantly, restores on release.
- **Finding a dead surface**: `gogo_ui::hit(&page, frame, at, false)`
  answers with the node a touch at that point lands on, or none (the
  cookbook: "How do I debug a tap that misses?").
- A box the host draws itself takes the raw touch with `on:pointer=<name>`
  — every sample of a press, with its place inside the box, its finger,
  its pressure and the buttons down — and needs `interactive=true` on
  the same node (G0073: the wire alone claims nothing). It hears the
  mouse's primary button alone, as a control does, unless the node says
  `mouse_buttons=any` (a painting that pans with the middle button).
  `on:pointer=`
  takes one finger at a time. A box whose code tells one finger from two
  (a pinch) writes `on:pointer_multi=<name>` in its place: every finger
  that touches the box arrives, each with a press of its own, and the
  sample's finger id says which. Once two fingers are down on that box or
  on nodes inside it, both are the box's: a Button or Slider inside it (a
  handle drawn on a photo) lets go of its finger, and the box gets a
  `Down` for that finger at the place it is now, with
  `started_on_descendant` true. A node written beside the box keeps its
  finger. A sample also says
  where the finger is in the window (`window`), for code
  that moves or turns its own box under the finger, and in the screen's
  own pixels (`window_px`, a `PointPx`), for code that works in pixels
  (a painting). `window_px` holds the numbers the platform gave when the
  host handed them on (`Program::pointer_px`), else `window`
  times the screen's scale. Its own type keeps it from being
  handed to a box, which takes epx. `on:hover=<name>`
  hears a mouse that moves over the box with no button down, and
  `on:wheel=<name>` its wheel; both need `interactive=true` too.

### The keys in an Input

| what | keys |
|---|---|
| a letter, a word, the text's ends | the arrows; with Ctrl; Home and End |
| the same, and select | with Shift |
| delete a letter, a word | Backspace, Delete; with Ctrl |
| undo, redo | Ctrl+Z; Ctrl+Y or Ctrl+Shift+Z |
| the whole text | Ctrl+A |

Undo takes back a word at a time, with the caret where it was, and each step
raises `edit`. An emoji of many parts is one letter, and so is a letter with
its accent. Each field has its own steps. A text that code writes
(`set_text`) starts new ones: there is nothing to undo in it. So does the text
a phone's keyboard sends. A page that has a key of its own for one of these is
asked first (TurboDot's `Page::shortcut`).

Letters that are being composed (Japanese, an accent typed before its letter)
show in the field at once, with a line under them, and the system's list of
choices shows beside them. They are letters of the text meanwhile, so each
raises `edit`.

### An Input of many lines

`multiline=true` makes an `Input` a box for many lines: a prompt, a note, a
description. Its text folds at its width.

```gogo
View page {
    Column {
        Input prompt multiline=true, max_height=200, commit_on_enter=true,
            placeholder_text="What shall we make?", on:change=sent
    }
}
```

- **How tall it is** is the box's own words. `height=hug`, the default,
  makes it as tall as its text: 36 with one line, as an `Input` without
  `multiline=`, and a line taller with each line. `max_height=` stops it
  there, and `height=fill` or a number gives it a height of its own.
- **Text taller than the field scrolls inside it**: after the caret, and
  under the mouse's wheel. A field that shows all its text leaves the
  wheel to the `Scroll` around it. Do not put it in a `Scroll` of its own.
- **Enter starts a line and Ctrl+Enter commits** (`change`). With
  `commit_on_enter=true` it is the other way: Enter commits and
  Shift+Enter starts a line, as in a chat. An `Input` of one line always
  commits on Enter, so the word without `multiline=true` does not build
  (G2040).
- **Up, Down, Home, End, Page Up and Page Down** move the caret from line
  to line, a folded line counting as one; Ctrl+Home and Ctrl+End go to the
  text's ends, and Shift selects. Up on the first line and Down on the
  last have no line to go to: with `on:key=` the field raises `key` for
  them (a prompt brings back what was sent before), without it the caret
  goes to the text's start or end. The keyboard never leaves for the next
  box but with Tab. `unused_keys_to=` has no key to send here (G2040).
- **A paste** keeps its lines and tabs, each line break one `\n`, which is
  what `change` and `edit` carry. `max_length=` counts a break as a letter.
- Code turns a field into one of many lines and back with
  `set_prop(node, prop::MULTILINE, true)`.

### Button content sizing

A Button sizes to its content, as a WPF Button does: a button with
children derives its minimum per axis as `max(declared min, content min)`,
where content is the Layers formula — the element-wise max of visible
children's combined minimums plus their margins (D242; a negative margin
takes off). It stays
live: a child's text, font or visibility change re-derives the button.

The rules, per axis:

- `min_width`/`min_height`/`min_size` merge with content via max (they stay
  minimums).
- An exact `width`/`height`/`WxH` **clamps** its axis — content never grows
  it, like WPF's explicit `Width` (a button exact on both axes skips the
  machinery entirely).
- Pin-placed buttons participate too: their content minimum is what the pin
  math sizes an un-declared axis with.
- Positive placement margins on the content count into it (D242, same rule
  as Layers): the empty space you declared is space the button reserves,
  so `margin_left=49` widens the minimum exactly like `padding_left=49`.
  Negative margins mean "stick out past the edge on purpose" (labels that
  overflow their slot) and come OFF the minimum (a 100-wide child with
  `margin_left=-30` asks for 70; never below zero). A margin on an edge
  the axis' alignment does not use (the right edge under `halign=left`)
  is accepted and counts the same way. `Panel
  padding=6 { Row {...} }` remains the WPF `Padding` analog.

What a Button holds is in its middle, along each axis, as its `text=` is:
a picture, a Label, a Row of both. At its edge instead:

- `halign=left`, `valign=top` … on the line of what it holds, as a menu's
  row does;
- a margin that names an edge (`margin_left=8` is 8 from the left);
- a box that takes the whole Button: `width=fill`, a Row or a Column with
  something in it that fills, a Panel or Layers with no size.

### Image

`Image` shows a picture, with WPF Image semantics baked in:

- Defaults to `fit=contain` (WPF `Stretch=Uniform`): the texture scales to
  fit the Image's OWN rectangle — the space layout gives the Image node
  itself, not the Panel/Column holding it — centered, and never dictates a
  minimum size, no boilerplate needed. Note: strict WPF draws the scaled
  bitmap top-LEFT within its rectangle; gogo centers it (the friendlier
  default). A non-square glyph that must not float in a slack rectangle:
  make the Image's rectangle the glyph's ratio instead — `width=16,
  aspect=natural`.
- `fit=` (D133) is the content-mapping knob — bitmap into the Image's own
  rectangle: `contain` letterboxes (the default), `cover` fills the
  rectangle and clips the overhang, `distort` stretches (named for what it
  does — the CSS/WPF word `fill` is gogo's sizing word). When the Image's
  rectangle and the bitmap share a shape, all three draw the same pixels.
  `aspect=natural` is the other direction: the RECTANGLE follows the
  bitmap's ratio from the driving axis (see the sizing triad).
- Sizing BOTH axes (`Image icon.png 16x16`, or `width=` + `height=`) makes it
  an exact box, like a XAML Image with `Width`/`Height` — containers
  won't stretch it. A Panel, a Grid cell, a Scroll or a Button centers that
  box, a Column, Row or Flow centers it across its line; under a `Layers`,
  the `View` root or a `Tiles` it sits at the top-left like any
  sized box (write `halign=center, valign=center` there). Without this, a
  width-stretched box silently scales the glyph up to fit.
- Sizing ONE axis (`min_height=32`) keeps normal container fill on the other.
- Sizing NOTHING (no size word, no `aspect=`): the Image fills the space
  its parent gives it, and the picture fits inside (`Button { Image
  photo.jpg }` — a big picture never grows the Button). In a Column the
  height is not given, so it comes from the picture: the Column's width,
  and the height the picture's shape makes at that width (`Column
  width=300 { Image photo.jpg }` with a 600x400 photo = 300x200; WPF
  Uniform in a vertical StackPanel). In a Row a bare Image
  is still 0 wide — write `height=` + `aspect=natural` there.
- The picture's own size: `size=hug` (= `width=hug, height=hug`; an Image's content is
  its picture; one picture pixel per layout unit, so on a phone that
  draws 3 screen pixels per unit it shows 3x enlarged — a crisp picture
  needs a bigger file). One side `hug` sizes that side only. Only the
  written word counts: an alignment alone does not read the picture.
- `loading=lazy` (default `eager`) is a word for the host program: gogo's
  own crates check that the file exists at build time and read nothing
  else from it. A host that honors it decodes the picture off the frame,
  starting the first frame that shows it, and the node draws empty until
  the pixels land. Made for image-heavy catalogs. For the layout not to
  move when the pixels arrive, the host answers the picture's size up
  front (`TextMeasure::image_size`; `gogo_ui::atlas::picture_size` reads
  it from a PNG or JPEG header). Code that must see settled pixels
  (screenshots, reveal gates) asks the host whether a decode is still out.
  TurboDot also takes it from an `assets.toml`: `loading = "lazy"` makes
  every line that names the file lazy, and a picture of a `load_group`
  loads ahead with its group ([assets.md](assets.md)).
- An `.svg` is drawn as outlines at the size the Image shows it, sharp at
  any size and on any screen: TurboDot's build imports it (cargo feature
  `import`). Its own size, for `size=hug` and `aspect=natural`, is its
  `width` and `height`, or its `viewBox` without them. An SVG with a
  filter, text or a picture inside is refused with an `A` code
  (`docs/asset-errors.md`); `svg = "picture"` in an `assets.toml` keeps
  it as pixels made at the build instead ([assets.md](assets.md)).
- `color=` is what the SVG's `currentColor` shapes show, so one icon
  file takes any color, a palette word included. Shapes with a color of
  their own keep it. With no `color=` they are black. On a picture of
  pixels (a PNG) `color=` multiplies every pixel. The color's alpha
  fades the whole picture, as `opacity=` does.
- An SVG that moves shows at rest until something plays it.
  `is_playing=true` plays it for as long as the Image shows, again and
  again; hidden it stands, and asks for no frame. The word is a value as
  any other: a `when`, a row's `$item.is_busy` and code
  (`prop::IS_PLAYING`) turn it on and off. Off, the picture is at rest.
- `anim think for=spark` plays the same motion once, from code, or at
  another speed (see Animations). An Image takes one of the two (G4005).
- A screen reader is told an Image by its `accessibility_name=`, and
  with none by the `aria-label` of its SVG's `<svg>`. An Image with
  neither is not said. `accessibility_name=""` keeps an Image unsaid
  whatever its file says, and a Label whose words are said beside it: the
  letter "S" in front of "Storvald".
- Each element of an SVG with an `id` is a **part**, which the page
  places: `part.<id>.<word>=` on the Image's line, with the words
  `opacity`, `rotate`, `scale`, `scale.x`, `scale.y`, `translate.x` and
  `translate.y` (G4007). An anim moves the same word after the Image's
  name (see Animations).
- `source=` also takes an **atlas slice** — `animals[12]`, `toolbar.play`,
  `bubble` (see Directives → Atlases). A slice lays out, fits and
  `loading=lazy`-decodes as its own picture would; the file behind it
  decodes once for every slice.
- `window=[left, top, width, height]` shows only that
  rectangle of the picture, in its pixels; the fit maps the rectangle,
  not the whole picture, and `aspect=natural` and `hug` take the
  rectangle's shape and size. For pieces the file names more than once,
  prefer an atlas — `window=` on an Image showing a slice is an error
  (G2018). `sampling=pixel` draws the picture unsmoothed (hard pixels
  when scaled up); the default is `smooth`.
- `release=unused`: the app may free this picture while no
  page names it and decode it again when one does; default: kept for the
  session. See Directives → Atlases for the rule (every declaring line
  must say it).

### Popup

What a control opens beside itself: a menu, a strip of choices, a hint.

```gogo
View page {
    Check more width=60, height=50 {
        Label text="More"
        Popup menu side=top, align=end, visibility=gone {
            Column background=#2C2F38, padding=6, spacing=4 {
                Button about text="About"
                Button help text="Help"
            }
        }
        when selected menu.visibility = visible
    }
}
```

- **Where it is written.** Inside the node it belongs to. That node is
  its parent in the file and the rectangle it opens against. It is no
  part of that node's look or size: a Check with only a Popup in it
  keeps its native mark.
- **`side=top|bottom|left|right`** — the side of the parent's rectangle
  it opens on. Required (G7020): there is no default.
- **`align=start|center|end`** — where it sits along that side. Along a
  top or bottom side `start` is the parent's left edge, along a left or
  right side its top edge. Unwritten: centered.
- **Its size** is that of what it holds. `width=`, `max_height=` and
  the other size words cap or fix it.
- **Inside the page.** A Popup that would reach past the page's safe
  area is moved back by the least that puts it inside. It is not
  flipped to the other side.
- **Above the page.** It is drawn after every other node of its page
  and asked first for a finger, also where it lies outside its parent.
  A finger beside it goes to the page as before, and the Popup stays
  open. No node between it and the root cuts it (`clip_contents=`, a
  Scroll), turns it or fades it. It moves and fades with its page, and
  follows its parent where layout or a Scroll moves it.
- **Showing.** `visibility=`, like any node: `visibility=gone` on its
  line, and a `when` or the code shows it. In a Check, `when selected
  menu.visibility = visible` opens it on a tap and closes it on the
  next, with no code. While it is gone it and what it holds cost
  nothing in layout. A box around it that is gone takes it along.
- **Back.** A back request hides the topmost Popup that shows, by
  ending what shows it: a Check whose `selected` shows it is unchecked
  and its `on:change=` raised; one that code showed is hidden as code
  would. One the file's own line shows, or a `when` of another state
  (`held`, a screen class), is not hidden. The topmost one is the last
  in the file. TurboDot does this in place of asking the page
  (`Page::back`), and tells the page that it did
  (`Page::back_closed_popup`); a host of its own calls
  `Input::hide_top_popup`.
- **What it reads from above.** Words a node takes from its parents (a
  font, a text color) come from the page's root, not from the node the
  Popup is written in.
- A Popup may be written inside a Popup's content, and inside a row of
  a `repeat`. Not as the file's root (G7019).
- What a right click opens, or a button that lists things to do, is a
  [Menu](#menu).
- Not built: a gap between it and its parent, a flip to the other side
  when there is no room, closing on a finger beside it.

### Menu

What a right click opens, at the mouse: the things to do with what was
clicked.

```gogo
View page {
    Tree files width=240, height=fill {
        Menu {
            MenuItem text="New file", on:activate=NewFile
        }
        template TreeItem for_type=file, $title="", $can_rename="visible" {
            Label text=$title, height=24
            Menu {
                MenuItem text="Rename", keys=F2, visibility=$can_rename, on:activate=RenameFile
                Divider
                MenuItem text="Delete", keys=Delete, on:activate=DeleteFile
            }
        }
        empty { Label text="No files" }
        repeat rows by $item.path {
            TreeItem type=$item.type, leaf=true, title=$item.title, can_rename=$item.can_rename
        }
    }
}
```

- **Where it is written.** Inside the node it belongs to, a row's
  `template` and a `repeat`'s own line included, so each kind of row has
  its own. It is no part of that node's look or size. One node has one
  Menu (G7031); one Menu in two templates is a `widget` whose body is
  the Menu. Its items raise signals (`on:activate=emit(rename)`), and
  each line that places the widget names a handler for every one of
  them (G7031).
- **In a tool that shows a file's widgets** a Menu stands open in its
  place, what it hides faded, and no signal has to be heard:
  `CompileOptions { shows_widgets: true, .. }`. Storvald's preview does
  it.
- **Which one opens.** The innermost: the node under the mouse is asked
  first, then each node it is written in. Here a right click on a row
  opens the file's Menu, beside the rows the Tree's. A node with no Menu
  around it opens none.
- **What opens it.** The mouse's right button, as it goes down; a finger
  held still for half a second, whose lift then taps nothing; the
  keyboard's menu key or Shift+F10, for the node that has the keyboard,
  under it and with the first item lit. A box with `mouse_buttons=any`
  (`on:pointer=`) keeps the right button for itself.
- **A button that opens one.** Write the Menu in the Button, and open it
  from the Button's own `on:activate=`: `host.ui.open_menu(NAMES.model)`
  (`Runtime::open_menu`). It opens under the button, or over it where the
  page ends, and a press on the button closes it. A right click opens it
  too. `on:open=` is raised by a right click alone: fill the items before
  the call.
- **In a text that is typed in** (a `Document` with `editable=true`) a
  right click puts the caret there first, and selected words under the
  mouse stay selected; the menu key opens the Menu under the caret. A
  finger held still selects a word, as in any text.
  `host.platform.clipboard(ClipboardAct::Cut)`, `Copy` or `Paste` does what
  the keys do, for an item of the same name.
- **Where it opens.** Its corner at the mouse; to the left of it or above
  it where the page ends before the menu does.
- **What closes it.** An item that is picked, a press beside it, Escape,
  Back, the menu key again, or `Runtime::close_menu` (TurboDot's
  `host.ui.close_menu()`); in a TurboDot program also another window that
  takes the keyboard. A press beside it does nothing else, so no button
  under it is pressed; one of the right button opens the Menu there.
- **In it.** Up, Down, Home, End and Tab go from item to item, Enter and
  Space pick, and the mouse lights the item under it. While it is open
  every key is the Menu's, nothing under it is lit, and the wheel turns
  nothing.
- **`MenuItem`** is one line: `text=`, and `on:activate=` for what it
  does, both required (G7031). It holds nothing. `disabled=true` shows
  it turned off; `visibility=gone` takes it away, and a Menu with no item
  left to show does not open. Its look is a Button's
  words (`background=`, `font_color=`, `padding=`), with `when focused`
  for the lit one: the accent color when not written.
- **`keys=`** are the keys that do the same with the Menu closed, shown
  at the right of the words as they are written: `keys=F2`,
  `keys=Delete`, `keys="Ctrl+Shift+N"`. They work on the node that has
  the keyboard, so on the picked row, and on each node around it: the
  innermost Menu that has them does it. Never while an `Input`, or a
  `Document` that can be changed, has the keyboard: Delete takes a
  letter there, and such a Menu shows its keys alone. `Ctrl+X`, `Ctrl+C`
  and `Ctrl+V` are for the Menu of a text. The words a key can have are in
  G7032's message.
- **`selected=`** on an item puts a check mark before its words while it
  is on. The items that say it, on or off, have their words in one line
  down the menu. Code turns it: a pick changes nothing by itself.
- **`Divider`** between two items is a line, a **`Label`** a heading.
- **Items made from data** are a `repeat` of `MenuItem`s in the Menu,
  filled from code; with `by`, their handlers get their own key
  (`Handler::SortPicked(ItemKey)`).
- **The row's item.** In a `repeat`'s row an item reads the row's fields
  as the rest of the row does (`text=$title`, `visibility=$can_rename`),
  and its handler gets the row's key: `RenameFile` above is
  `Handler::RenameFile(ItemKey)`. It is the key of the row the Menu was
  opened on, also when the rows changed while it was open.
- **`on:open=`** on the Menu is raised as it opens, with the row's key:
  for code that fills a `repeat` in it. The page then shows it filled in
  the same frame.
- **The node it was opened on** is in the state `menu_opened`: gogo draws
  a line in the accent color around it, or leaves the look to the file
  where it has a `when menu_opened`. A `Document` has no line: its caret
  or its selected words show the place. The selected row stays selected, and
  the keyboard stays where it is.
- **Its look**: a dark plate with a line around it. `background=`,
  `border_color=`, `corner_radius=`, `padding=`, `spacing=` (between the
  items) and the fonts change it. For every Menu at once, write it in the
  theme: `theme { Menu corner_radius=6  MenuItem font_size=13 }`, each on
  a line of its own. A Menu that is a widget's body takes its look from its
  own line, as the body of any widget does.
- **One Menu for all rows.** gogo builds it once, not once per row, so a
  Tree of thousands of files costs nothing for it. The names in it are
  the page's, not the row's: from code, `NAMES.<name>`.
- Not built: an icon in an item, a Menu in a Menu. A list to pick one of,
  whose closed box says which, is a [DropDown](#dropdown).

### Toolbar

A row of tools, as over a text editor or a painting: buttons, a switch,
a few `Radio`s in a `choice`, a `DropDown`, a line between groups.

```gogo
View page {
    Toolbar tools width=fill, spacing=4, padding=4, background=#2C2F38, overflow=more {
        template More text="…", padding=4
        Button cut text="Cut"
        Button copy text="Copy"
        Divider line height=20, color=#5A5F6B
        Button bold text="Bold", toggle=true
    }
}
```

- **Every Toolbar says where the tools that do not fit its width go**,
  on its own line (G7029 without it):
  - `overflow=more`: they leave the row from its end, and a "…" button
    at the end opens a list of them under the Toolbar. In the list they
    are the same tools: a toggle is still on, a `choice` still holds its
    pick, and their events are theirs. The list closes after a tool in it
    is used, at a press beside it, at back, and with its button. While
    every tool fits there is no button. Such a Toolbar takes the width it
    is given: write `width=fill` or a number (`width=hug` is G7029).
    The list lies on the Toolbar's own plate: its `background=`, border,
    corners, paddings and `spacing=`, from its line, a style, a `when`
    or code. A Toolbar with no `background=` has a list with none, and
    the page shows between the list's tools.
    Its body says how the "…" button looks, in one line `template More`
    (G7029 without it): a Button's words, a style, its `when` lines, and
    what it shows if not "…" (`template More .Tool, text="More" { when
    hovered background=#3A3F4B }`). With no words it is gogo's plain
    Button. It turns on while its list shows, so it takes no `toggle=`.
  - `overflow=wrap`: they go on to a new line under the first, each in
    the middle of its line, and the Toolbar grows to hold the lines.

  A line between tools (a `Divider`, a `Rectangle`, a `gap`) is never the last thing
  before the "…" button, nor a row of the list. The word is not taken
  from a style or a `when`: it says which boxes the build makes.
- **A tool takes a press up and down the whole Toolbar**, its padding
  in: a press just over a short tool is the tool's. In a Toolbar that
  wraps, up and down its line.

- **It lays its tools out as a `Row` does**, and takes a Row's words
  (`spacing`, `padding`, `background`, the corners, the border). Each
  tool sits in the middle of the toolbar's height unless its line says
  `valign=`. A title beside smaller buttons: `valign=baseline` on each puts
  their letters on one line.
- **The keyboard takes it as one stop.** Tab goes into it at the tool
  used last there, the first before any, and the next Tab leaves it.
  Left and Right go from tool to tool and round from the last to the
  first; Home and End go to the first and the last. A tool that is off
  (`disabled=true`) is passed. Up and Down, and the keys a text field or
  a Slider takes, stay with the tool.
- **Its looks are its words**: it draws nothing of its own.
- Not built: one tool over another (a toolbar down a side), a look of
  your own for the "…" button (it is a gogo Button with no style), and
  the arrows going into the list.

### Splitter

The bar between two panes of a Row or a Column. The person drags it to
give one pane more room and the other less.

```gogo
View page {
    Row width=fill, height=fill {
        Panel files width=260, min_width=160, max_width=480 { Label one text="Files" }
        Splitter
        Panel preview width=fill, min_width=200 { Label two text="Preview" }
    }
}
```

- **What it moves.** The pane whose size is a number: `files` here, at
  either side of the bar. Between two `fill` panes it trades their
  shares. No other box of the stack moves. A stack with three panes has
  two Splitters.
- **What does not build** (G7026): two panes with a number (one must be
  `fill`), a pane with no size word, a Splitter with no pane on one side
  or outside a Row and a Column.
- **How far it goes.** To `min_width=` and `max_width=` of both panes
  (`min_height=`, `max_height=` in a Column). Beside a Splitter they may
  stand next to an exact size, where any other box refuses them (G1019).
  With no least size written a pane stops at 40, or at its own size if
  the file makes it smaller. `max_width=` goes with a number, not with
  `fill` (G1002).
- **What a pane holds does not stop the bar.** The pane gets smaller than
  its content and cuts it.
- **A window too narrow for both** takes room from the pane with the
  number, down to its least size. The size is back with the room.
- **Its looks.** A line 1 thick as long as the stack is across:
  `thickness=` and `color=` say otherwise, and a `style … for=Splitter`.
  It takes the page's `accent` `when hovered`, `when held` and `when
  focused`; write one of the three to change it. `hovered` is true after
  the mouse was on it for 0.3 s, so a mouse that crosses it does not
  light it.
- **Where it is taken.** 4 epx to each side of the line with the mouse,
  12 with a finger, over the edges of its panes. The mouse shows the
  system's resize cursor there.
- **Keys.** Tab goes to it; the two arrows along the stack move it by 10,
  Home and End to its ends. The arrows do not go to it from another
  control, and a press on it leaves the keyboard where it is.
- **Events.** `on:edit=` at each step and `on:change=` when it is let go,
  with the pane's new size (`Splitter on:change=FilesSized` gives
  `Handler::FilesSized(f32)`): the pane with the number, or the first of
  two `fill` panes. A cancelled drag puts the size back and raises no
  `change`.
- **A pane that is `gone`** takes its Splitter with it.
- **The size is the pane's own property**: code reads it with
  `look.get(page, pane, prop::WIDTH)` and writes it with `set_prop`. As
  any write it wins over a `when`.

### Divider

A thin line between the boxes of a Row, a Column or a Toolbar: a
separator between groups of tools, a rule between sections.

```gogo
View page {
    Column width=fill, spacing=8 {
        Label title text="Brushes"
        Divider
        Toolbar tools width=fill, height=32, spacing=4, overflow=more {
            template More text="…"
            Button pen text="Pen"
            Button pencil text="Pencil"
            Divider height=16
            Button eraser text="Eraser"
        }
    }
}
```

- **Its stack says which way it runs**: down in a Row or a Toolbar,
  across in a Column. It is as long as the stack is across, or as its
  `height=` (in a Row) or its `width=` (in a Column) says; `halign=` and
  `valign=` place a shorter one, and a Toolbar puts it in its middle as
  it does each tool.
- **Its looks**: 1 thick unless `thickness=` says, a see-through gray
  unless `color=` says (`Divider thickness=2, color=$rule`), and a
  `style … for=Divider`.
- **One thickness in pixels wherever it sits.** Its thickness is
  rounded once to whole pixels, a pixel at least: every Divider of a
  page has the same weight, at 125 % as at 150 %. A `Rectangle` 1 wide
  is a box: its two edges each snap to their nearest pixel, so at 150 %
  it is 1 pixel or 2 by where it sits.
- **In a Toolbar it is a line between tools**: never the last thing
  before the "…" button, nor a row of its list.
- **What does not build** (G7030): a Divider out of a Row, a Column or a
  Toolbar, where it has no way to run (a line placed by its margins in a
  `Layers` is a `Rectangle`), and a size across it (`width=` in a Row,
  `height=` in a Column: its thickness is `thickness=`). It holds nothing
  (G7014) and takes no padding (G2002).
- **Kept between runs**: `host.ui.save_layout()` gives every size the
  person dragged on the page, by the panes' names, and
  `host.ui.restore_layout(&saved)` puts them back; `host.ui.reset_layout()`
  goes back to the file's. A pane with no name cannot be saved, and the
  build warns of it (G7027).
- Not built: a pane that folds away when it is dragged small, and a
  double click that puts the file's size back.

### TitleBar and WindowButton

The row of a page that is its window's title bar: a title, tabs or tools,
and the window's buttons, in one row at the window's top. The system's own
title bar would take a second row over them.

```gogo
View page {
    Column width=fill, height=fill {
        TitleBar bar width=fill, height=36, background=#20232B, show_under_system_title_bar_macos_linux=true {
            Label title text="Notes", width=fill, padding_left=12, valign=center
            WindowButton minimize action=minimize, text="–", width=46
            WindowButton maximize action=maximize, width=46 {
                Label sign text="□", halign=center, valign=center
                when maximized sign.text="❐"
            }
            WindowButton close action=close, text="×", width=46
        }
        Label body text="The page."
    }
}
```

- **A TitleBar lays out as a `Row`** and takes a Row's words. A page has
  one at most, and none in a `repeat` (G7034).
- **Its free room moves the window**: a press where nothing in the bar
  takes one. A double click there makes the window as large as its
  screen, as on a system's own title bar. A `Label` and an `Image` take no
  press, so a title moves the window too. Leave some room free, also when
  tabs fill the bar (`gap 48`).
- **A WindowButton does its `action=` with no code** (G7034 without the
  word): `minimize`, `maximize`, which gives a window that is as large as
  its screen its size back, or `close`. `close` asks first, as the
  system's own close button does: a page can say no (unsaved work). In
  all else it is a `Button`: its words, its styles, its `when hovered`.
  It is no switch (`toggle=`) and does not repeat while held. It stands
  in a TitleBar (G7034).
- **Its name is no handler.** A page that must do something before the
  action writes `on:activate=` on the button: that handler runs first,
  then the action. `event.prevent_default()` in the handler keeps the
  window as it is.
- **`when maximized`** in a WindowButton's block holds while the window
  is as large as its screen: the place for the other sign of the button
  that maximizes.
- **Every TitleBar says whether it shows on macOS and Linux**, where the
  system draws the window's title bar, on its own line (G7034 without
  it). Its WindowButtons are gone there either way: the system's bar has
  them. On Windows the word does nothing: the bar is the window's title
  bar.
  - `show_under_system_title_bar_macos_linux=true`: the bar is a row
    under the system's. For a bar that holds tabs or tools.
  - `show_under_system_title_bar_macos_linux=false`: the bar takes no
    room. For a bar that holds a title and buttons alone, as a dialog's.
- **Neither word changes with a state**: `action=` and
  `show_under_system_title_bar_macos_linux=` stand on the box's own line, not in a style
  and not in a `when` (G7034).
- **gogo knows no window.** The program that shows the page does the
  rest: TurboDot makes the window with no title bar of the system's
  (on Windows), moves it by the bar and does what the buttons say. Another
  host reads `Page::title_bar`, `Page::window_buttons` and
  `Page::window_action`, and says how large the window is with
  `Runtime::set_window_maximized`.

### AdBanner

`AdBanner` is the box an ad banner sits on. An ad banner is a view the
platform draws over the window, so gogo draws none of it: the box keeps
the banner's room, and the host puts the banner on it.

```gogo
View home {
    Column width=fill, valign=top {
        AdBanner adRow width=fill {
            Row plate width=fill, height=fill, background=#3A3320 {
                Label text="Free version, with ads.", width=fill, padding=8
                Button buyAdFree text="Buy ad-free"
            }
            when ad_loaded plate.visibility = gone
        }
        Label title text="Notes", font_size=24
    }
}
```

- **Its size.** The width is the file's: `width=fill` or a number asks
  for a banner that wide, and no width (or `width=hug`) is the standard
  banner. The height is the ad's: the host says how tall a banner is for
  that width (`TextMeasure::ad_banner_size`), before any ad loads, so
  the box has its room from the first layout. A written height
  (`height=`, `min_height=`, `max_height=`, a size pair) is G7022.
  Padding is around the banner. The box is never taller than that,
  wherever it sits: in a seat or a Row that would stretch it, it keeps
  the banner's height at the top of that room, and with no width
  written it is never wider than the standard banner.
- **No ads, no room.** While the host shows no ads the box is gone: no
  room, nothing drawn, as with `visibility=gone`. A page shows none
  until its host says so (`Runtime::set_shows_ads(true)`): a host with
  no ad service never does, and one build of the files serves a program
  with ads and one without.
- **What it holds.** Children place freely, as in a Panel, and do not
  size the box. They are what the page shows while no ad is loaded: a
  plate, a line that says why the row is there.
- **`ad_loaded`.** The box has one state of its own, raised by the host
  while an ad is loaded (`Runtime::set_ad_loaded`). A `when ad_loaded`
  line in the box's block, or in a block inside it, reads it. No other
  node has it.
- **`visibility=space_only`** keeps the box's room and draws nothing in
  it, for a page that waits before it shows an ad.
- On TurboDot (cargo feature `ads`) the program does the host's part:
  see COOKBOOK, "How do I show an ad banner?".

### ChildPage

`ChildPage` is an empty box the program's code sets another page into:
a **child page**. gogo draws nothing for it. The box says where the
child page goes, which page it is, and what the parent page hears from
it.

```gogo
View home {
    ChildPage welcome page="welcome.gogo", width=fill, height=fill,
        on:start_pressed=StartPressed
    Row bar valign=bottom, padding=16, spacing=8 {
        Button paint text="Paint"
        Button open text="Open"
    }
}
```

- **Where.** The engine lays the child page out in the box's rectangle
  and draws it at the box's place in the file: over what the file
  writes before the box, under what it writes after. Here the bar stays
  on top. The box takes the placement words every box takes, and
  `visibility=`: a box that is gone or `space_only` shows no child
  page. In a `space_only` box the child page is still laid out, in the
  room the box keeps.
- **Which page.** `page=` names the child page's file, a page of the
  same folder. The box's name then has a type of its own
  (`gogo_ui::ChildPageBox`), and code that sets a page of another file
  into it does not compile. Without `page=` the box takes any page, as
  any other node does.
- **What the parent hears.** The child page's file declares its
  signals in its `page` block (`signal start_pressed`), and its code
  raises them. `on:<signal>=<Handler>` on the box's line wires one to a
  handler of this page, which gets it as a variant of its `Handler`,
  with the signal's value when it carries one
  (`signal picked(i32)` gives `Handler::Picked(7)`). A signal the line
  does not wire goes nowhere.
- **Empty.** The box holds no nodes (G7023). While no child page is set
  it draws nothing and takes no touch.
- Only a page's own file names a page: a `ChildPage` in a widget or in
  a row of a `repeat` takes no `page=` and no `on:` signal (G7023).
- An `on:` word that is none of the named page's signals, a signal on
  a line with no `page=`, or one wired to an action: G7024.
- On TurboDot the page's code sets and removes the child page
  (`Nav::set_child_page`, `Nav::remove_child_page`): see COOKBOOK, "How
  do I show a page inside another page (a child page)?". A box keeps
  several pages, each under a key, and shows one of them
  (`Nav::show_child_page`, `Nav::close_child_page`): a page a tab, the
  others asleep. See COOKBOOK, "How do I show a page a tab, and keep
  each as it was left?".
- **`open_pages_inside=true`**: a page that the box's page opens
  (`Nav::go`) opens in the box too, and what is beside the box stays: a
  title bar with tabs, a bar at the bottom. Back goes from it to the page
  under it. The two pages play their `page_transition` as two pages of
  the window do: the one under plays `forward_exit` and comes back with
  `back_enter`, the new one waits where a slot says
  `wait_for_completion=true`, and a shared item flies
  (`page_shared_as=`). The word counts for every page inside, however deep; the
  nearest box with it is the one. An overlay (`PageKind::Overlay`) covers
  the window all the same. Without the word a page opens over the whole
  window. See COOKBOOK, "How do I keep a title bar or a tab bar in reach
  while pages open?".
- **`clip_contents=true`**: the box cuts what its pages draw at its own
  sides, as the window cuts a page that covers it. Needed where a
  `page_transition` turns a page in 3D beside a bar: a box that turns is
  drawn past the sides of its page. The cut stays straight on the
  screen while the page's boxes turn. A menu of such a page is cut too.
  Without the word a child page is drawn whole.
- **A size of its own.** On TurboDot,
  `host.ui.set_child_page_size(NAMES.page, Some(SizeEpx::new(412.0, 915.0)))`
  lays the child page out at 412 by 915, as on a phone of that size:
  its `when screen.portraitMedium` lines hold, and it has no safe area.
  The box shows it whole: smaller when the box is smaller, never larger
  than it is, in the box's middle. A box with `zoom=2` shows it up to twice
  as large, its letters sharp, and it keeps its layout: a picture one looks
  at closely. A press, the mouse and the wheel
  reach the box of the child page drawn under them. `None` gives it the
  box's size again. A tool that shows how a page looks on a phone, a
  tablet or a window uses it, as Storvald's preview of a `.gogo` file
  does. On the child page, `host.ui.to_window(at)` gives where the
  window shows a point of its layout, `to_page` the other way, and
  `fit()` the scale and the place (`turbodot::PageFit`). A child page
  of that page, in a box of its own, is not made smaller with it.
- **A size class of its own.** On TurboDot,
  `host.ui.set_child_page_class(NAMES.page, Some(ScreenClass::LotsOfSpace))`
  says which `when screen.<class>` lines of the child page hold, whatever
  its size. Upright or on its side stays what its size says. `None` gives
  it the class of its size again.
- **Marks over a page.** On TurboDot,
  `host.ui.set_marks(&[(node, look)])` marks boxes of a page, over the
  page and its child pages: a line around the box and a see-through
  color over it, as its `MarkLook { line, thickness, tint }` says. Each
  mark is drawn from the layout of the frame that draws it, so it stays
  on a box that moves, and what a list cuts off of a box has none.
  `host.ui.set_marks_in(node, &[(rect, look)])` marks parts of one box,
  counted from its corner: over a program that a `GuestBox` shows, or a
  picture.
  `host.ui.box_at(at)` gives the box drawn
  at a point of the window, a Label too, and `host.ui.boxes_at(at, &mut
  out)` every box drawn there, the one on top first. A tool that points
  at the boxes of a page uses them, as Storvald's Pick does (a click
  again at the same place picks the box under the one picked);
  `Compiled::file_of(node)` says which `uses` file wrote a box
  (`Node::line` its line). `host.ui.input_boxes(&mut out)` gives every
  box that a press or the wheel lands on: Storvald's Input tints them, so
  a Panel that lacks `interactive=true` is seen at once. A tool that shows
  a page as a child page calls `host.ui.hear_layouts_of(child_box, true)`
  and asks again in its own `after_layout`, which then comes in each frame
  that laid the child page out.
- **Why a box is this size.** On TurboDot,
  `host.ui.explain_size_of(Some(node))` asks each layout of a page to
  tell why `node` has its size, and `host.ui.size_story()` gives what
  the last one told (`SizeStory`): for its width and its height, the
  size, what the box holds, and the rule that gave the size (`SizeWhy`:
  a number written, raised to its `min_`, cut to its `max_`, as big as
  what it holds, all the room its parent gives, what a Row's or a
  Column's line leaves a `fill` box, a cut label that gives way, larger
  than its room for what it holds); and the box that placed it, with
  the room inside its padding and, in a Row or a Column, its place in
  the line. A child page that tells a story tells its parent page in
  `after_layout`, in the frame it is drawn. With no TurboDot,
  `gogo_ui::size_story(page, look, viewport, measure, node)` tells it
  after a layout. `CompileOptions { keeps_word_lines: true, .. }` keeps
  the line each word of a box is written on (`Compiled::word_lines`:
  `of(node)`, and `when_file(when)` for a `when`), and `State::word`
  spells a `when`'s state as the file does. Storvald's preview shows
  them under a box picked with Pick. `placing_lines(node)` gives the
  lines that place a widget by its outermost box (`Card first`), and
  `widget_depth(node)` in how many widgets' bodies a box's own line is:
  with the two, Pick goes from a tile's label to the line of the View
  that places the tile. `turbodot::box_lines::BoxLines` does that:
  `picks_at(page, at)` gives the boxes at a place with their lines, the
  one a person means first. Of a program that runs live,
  `rinko ask "at 120,300"` tells the same, and
  `rinko ask "at ui/menu.gogo:12"` where the boxes of a line are.
- **Where a name is written.** The same switch keeps
  `Compiled::written_names`, also for a file with a mistake:
  `written_names.at(text, byte)` says what the name at that place of the
  file's text leads to, as `LeadsTo::Line { file, line, name, sort }` (a `$value`,
  a `.Style`, a widget, an `anim`, an arrangement, a signal, a box), a
  `.gogo` file (`uses`, `page=`), a picture or font file, or a handler by its
  name in Rust (`LeadsTo::Handler`). `file` is `""`
  for the file itself, else the name its `uses` line has. Of two of one name
  the one that counts at that line is taken: a widget's own `$label` before
  the theme's. A line that writes a name leads nowhere, nor does a name that
  nothing writes. `name_in_line(line, name)` finds the name in the line it
  leads to. `written_names.colors()` says what color each `$value` and each
  palette word is. Storvald's Ctrl+click and the bars under its colors read
  them.
- **What fits at a place.** `written_names.completions(text, byte, files)`
  is the list an editor opens under the caret: the kinds and the words that
  start a line there, the properties of the line's kind, a property's words,
  the file's own styles, values, anims and boxes, and the files a text in
  quotes can name (`files` gives them: gogo looks in no folder). Each
  `Completion` has its `word`, a `note`, one sentence of what it does
  (`explained`), and what a pick writes; `edits(row)` is that as changes of
  the text, with the comma that is missing before a property. The text may
  be half a line, as a person types it. The names are those of the last
  compile: `filled_from(before)` keeps the ones that a mistake hides. `None`
  in a comment, a number and the words of a `text=`.
- **Which word a place is in.** `GogoWord::at(text, byte)` is the word of
  gogo's own there, and as what it stands: `selected` is a property on a
  line and a state after `when`. A property's value is that property, the
  rest of a line the word that starts it. `None` in a comment and in a name
  of the file's own. `explained()` is what the word does, in one sentence;
  its long page is its card in `docs/cards`. Storvald's docs under a page
  read them.

### Surface

`Surface` is a box that the program's code draws: a painting, a chart, a
game's world. The file says where the box is and what is over it, and
its `draw=` says how the code fills it. `draw=` is required and has no
default (G7015), so nobody gets one kind of drawing by forgetting to ask
for another.

| `draw=` | The code hands over | Cost while nothing changes | gogo does |
|---|---|---|---|
| `picture` | one picture (`Runtime::set_picture`) | none | `fit=`, `sampling=`, `window=`, turn, slide, fade, clip |
| `commands` | gogo draw commands: rectangles, circles, arcs, text | none: gogo keeps them | turn, slide, fade, clip |
| `gpu` | its own GPU draw calls, inside the pass that draws the pages | none: the code says when its drawing changed | turn, slide, fade, clip |

```gogo
View main {
    Layers width=fill, height=fill {
        Surface painting draw=picture, fit=distort, width=fill, height=fill,
            interactive=true, on:pointer_multi=painting_pointer
        Surface chart draw=commands, width=200, height=120,
            halign=right, valign=top
        Surface model draw=gpu, width=160, height=160,
            halign=left, valign=top
        Panel toolbar valign=bottom, height=56 { }
    }
}
```

- **No size of its own.** gogo does not know what the code draws, so the
  Surface's line writes its size, or `fill`. With no size word it is 0 by
  0 in a parent that asks its children for their size. A `draw=picture`
  Surface can take the shape of the picture the code hands it, as an
  `Image` takes its file's: `height=fill, aspect=natural` in a Row is as
  wide as the picture's shape makes it. Until the code hands one over it
  has no shape, and the side that follows is 0.
- **Top left, not centered.** A Surface with a written size sits at the
  top left of a Panel, as a `Rectangle` does. An `Image` there is
  centered, so a Surface that takes an Image's place needs
  `halign=center, valign=center`.
- **No child, no plate.** What goes over a Surface is a node after it in
  the same `Layers` (the toolbar above); a child in its block is an error
  (G7014). gogo draws nothing of a Surface, so it takes no `background=`:
  a plate under it is a `Rectangle` before it in the `Layers`.
- **`draw=picture`** shows the picture the code handed over, as an `Image`
  shows a file: `fit=` (default `contain`), `window=` and `sampling=`
  mean the same. Until the code hands one over it shows nothing. A
  TurboDot page can hand one rectangle of a texture
  (`texture.slice([left, top, width, height])`): that is the Surface's
  `window=`, written over the file's. With a texture it says whether the
  texture was drawn into since the last time (`Pixels::Changed`,
  `Pixels::Same`): gogo repaints only what changed, and cannot see into a
  texture.
- **`draw=commands`** shows draw commands the code writes in the
  Surface's own space: (0, 0) is its top left corner, in epx. gogo keeps
  them and draws them every frame, moved to where the Surface is and
  faded with it. It asks the code for them again in three cases: the
  Surface shows for the first time, its size changed, or the code said
  its content changed. New commands do not make gogo build the page's
  own draw list again, and a page that changes does not ask for the
  commands again. Commands may reach past the Surface's edge;
  `clip_contents=true` cuts them there. A `scale=` on the Surface moves
  its corner and does not shrink what the code drew.
- **`draw=gpu`** is where the code makes GPU draw calls of its own: 3D,
  a shader of its own. The calls run inside the pass that draws the
  pages, at the Surface's place among the nodes: over what comes before
  it, under what comes after. There is no pass of its own and no copy.
  gogo sets the viewport to the Surface's rectangle and the scissor to
  the part of it that shows, so the code draws as if the Surface were
  its whole screen: clip space -1 to 1 is the Surface. A page that
  slides in carries the Surface with it, and what clips the Surface cuts
  the drawing, with nothing done in the code. The code is handed the
  rectangle and the part that shows in device pixels, the pixels per
  epx and the target's format (`SurfacePlace`). After the calls
  gogo sets its own state again, so the code leaves the pass in any
  state.
- **The code says when a `draw=gpu` drawing changed.** gogo repaints only
  the parts of a window that changed, and cannot see what the code draws.
  So the build writes a trait for a file with such Surfaces,
  `ui::<file>::SurfaceChanges`, with one function for each:
  `has_world_changed` for `Surface world`, `has_hero_preview_changed` for
  the `Surface preview` of a widget `hero`. It returns `true` where the
  code draws something else now than at the last call. A page that does
  not implement it does not compile, and the compiler's error names the
  Surfaces. gogo itself counts a Surface as changed when it shows after a
  frame without it, and when it moved or has another size. A Surface in a
  `repeat`'s row, or one with no name, is asked for by
  `has_other_surface_changed`, which gets the Surface. The code is called
  after a `false` too, where something over or under the Surface changed:
  it then draws the same again, and the scissor is on that part alone. A
  call that sets a scissor of its own stays inside
  `SurfacePlace::visible_px`.
- **`depth=true`** on a `draw=gpu` Surface gives its draw calls a depth
  buffer: what is nearer hides what is farther, whatever the order of
  the calls. The build knows every page: with one such Surface in any of
  them, every frame of the program has a depth buffer (the build writes
  `HAS_DEPTH_SURFACE`); with none, the program never makes one and pays
  nothing. The depth is 1.0, the far end, inside the Surface when its
  code is called, also for the second such Surface of a frame: two of
  them do not see each other's depth. gogo's own drawing never tests or
  writes depth: a node after the Surface is drawn over it, however near
  the code drew. The code is handed the depth buffer's format
  (`SurfacePlace::depth_format`), and in a program that has a depth
  buffer EVERY pipeline drawn in a `draw=gpu` Surface names that format,
  also in a Surface without `depth=true`: the GPU refuses a pipeline
  with no depth format in a pass that has a depth buffer. Written on the
  Surface's own line only, as `true` or `false`, never in a `when` and
  never from a name or a row's field (G7018). No stencil, and
  no smoothing of edges for the whole pass (MSAA): a world that needs
  them draws into a texture of its own and shows it with
  `draw=picture`.
- **A `draw=gpu` Surface turns, fades and darkens as any box.**
  `rotate=`, a 3D turn (`rotate.x`, `rotate.y`, a `page_transition`),
  `opacity=` and `brightness=`, on the Surface or on a node above it:
  the code draws as it does at rest, and gogo does the rest. A viewport
  is an upright rectangle that shows the drawing at full strength, so
  in such a frame the code's calls go into a texture of the Surface's
  size first, and the pages' pass shows that texture as a picture. The
  code is called the same way: its place is the texture's top left,
  with the same formats. Cost: one more pass in each such frame, and
  the texture while it lasts; a Surface at rest and solid has neither.
  The code asks for its pass (`SurfaceTarget::pass`) when it has
  something to draw, and the texture and the pass are made at that
  call: a Surface whose code returns without it costs neither, and
  nothing is drawn at its place.
  What the code writes as alpha is how see-through its picture is: code
  that draws solid shapes with no blending writes alpha 1. A page
  shown as strips of its picture (`each page_strip`) has the drawing in
  that picture, as it is when the picture is made. A host with its own
  frame loop calls `UiRenderer::render_surface_pictures` before its
  pass (TurboDot does). A Surface whose drawing stayed the same keeps its
  texture, and its code is not called.
- **Fingers.** A Surface takes fingers as any box does. With
  `interactive=true` and `on:pointer_multi=<name>` it takes every finger
  that lands on it, each with a press of its own from its landing to its
  lift: the code tells one finger (a stroke) from two (a zoom). With
  `on:pointer=<name>` it holds one finger at a time. A Surface with
  neither wire lets a finger through to what is under it.
- **The keyboard.** With `on:key=<name>` a Surface takes the keyboard as
  a control does (a press on it, Tab; `keyboard_target=off` takes it
  out), and its code then hears EVERY key as a `key` event: letters, Tab,
  the arrows, and three no other node hears, `Key::Escape`,
  `Key::Insert` and `Key::F(5)`. The keys that mean something elsewhere
  come too: no shortcut of a page (`Page::shortcut`) runs, Ctrl+W closes
  no tab, Esc does not go back, Ctrl+C and Ctrl+V touch no clipboard.
  Ctrl+Tab and Ctrl+Shift+Tab alone still walk the tabs, so there is
  always a way off. A terminal is made so. The code asks for the
  clipboard's text itself (`host.platform.paste_text`).
- **`capture_mouse=true`** gives a Surface the mouse with no place: the
  cursor is hidden and held, and its moves do not stop at the edge of
  the screen. A game turns its camera that way, a 3D editor a model. It
  is true or false like any other such word: the file's line, a `when`
  or the code writes it (true when play starts, false at a pause). It
  is in effect only while three things hold: the word is true, the
  Surface's page is the top page, and the window has the keyboard. A
  page that opens over it (a pause menu) has the cursor with no code,
  and the Surface has the mouse again when that page leaves. While it
  is in effect, everything the mouse does goes to that Surface with no
  search for the node under it: a move with no button down to its
  `on:hover=`, a move with one down and each button to its
  `on:pointer=` (every button, whatever its `mouse_buttons=`), the wheel
  to its `on:wheel=`. A sample's `at`
  stays where the mouse was when it was captured; its `mouse_counts` are
  the mouse's own counts, before the system speeds a cursor up, and the
  program multiplies them by its own sensitivity; its `step` is zero. Every move the mouse
  reports is one event: none is summed, and none allocates. One Surface
  of a page at a time: when two say true, the first in the file has the
  mouse, and a debug build of a TurboDot program says so. On a device
  with no mouse the word does nothing. With no cursor the user can
  press no button of the page: give them a key that ends it.
- **A typed name.** The build writes a Surface's name with a type by its
  `draw=`: `NAMES.painting` is a `PictureSurface`, `NAMES.chart` a
  `CommandSurface`, `NAMES.model` a `GpuSurface`. `Runtime::set_picture` takes the first and nothing
  else, so code that fills a Surface another way than its file says does
  not compile. A call that takes any node takes the Surface's name as
  it is (`set_prop`, `set_visible`, its rectangle): no `.node()`. A call
  that needs one kind of node (a Label's text, a Slider's value) takes a
  node's id alone, and a repeat's calls take the repeat's own typed name
  (Repeat, "A repeat's name knows its rows"). `.node()` gives the id,
  for a list of nodes or a field that holds one. `draw=` is therefore
  written on the Surface's own line only, never in a `when`.
- The words of another `draw=` are refused (G7016): `fit=`, `window=`
  and `sampling=` are a `draw=picture` Surface's, `clip_contents=` a
  `draw=commands` one's, and a `draw=gpu` Surface takes none of them;
  `depth=` is a `draw=gpu` Surface's.

COOKBOOK has both recipes: "How do I draw custom visuals from code" and
"How do I show a picture my code renders".

### Circle

`Circle` is the disc/ring type — an antialiased disc drawn in a plain box. The
radius self-derives: `min(width, height) / 2`. Size the box, get the circle.

```gogo
Circle dot 24x24, color=accent                        // a filled disc
Circle ring width=50, height=50,                      // a ring: clear fill +
    border_color=accent, border_thickness=1.5         // a stroked rim
```

- Like every gogo panel, a bare Circle draws NOTHING (the blank slate):
  `color=` fills the disc; `border_color=`/`border_thickness=` stroke the
  rim (inward — the ring never overflows the box). All three are real
  properties: statics, whens and anims drive them
  (`when hovered color=#FF0000FF`).
- Box words route away — a circle has no box to pad or round
  (`corner_radius`/`padding` error; `background=` routes to `color=`).
- A non-square box still draws a CIRCLE (radius from the short side) —
  a true ellipse stays out of v1.

### Gradient

`Gradient` is the generated-gradient fill, drawn per pixel over the node's
box. Three fill patterns × three
repeat modes × arbitrary stops × from/to geometry.

```gogo
Gradient veil  fill=radial, stops=[accent, alpha(accent, 0)]        // fade to clear
Gradient sky   angle=90, stops=[blue, indigo], repeat=mirror // linear, aimed
Gradient wheel fill=conic, stops=[red, yellow, green, blue, red]
Gradient flash fill=radial, stops=[#FFFFFF6B@0, #FFFFFF6B@0.94, alpha(#FFFFFF6B, 0)@1]
```

- `stops=[...]` — REQUIRED (no hidden default ramp). Entries are any color
  spelling (hex, palette names, `$refs`, each in `alpha(…)` or not), optionally
  pinned with **`@position`** (0..1, after the `)` of an `alpha(…)`): no positions =
  even spacing; **if one entry is pinned, all must be** (all-or-none);
  positions never decrease (equal = a hard step). A `$ref` with no position
  follows the theme as it changes; one with a position keeps the color the
  file gives it. Under `repeat=mirror` positions
  stop at 0.5 (the second half is the reflection). One stop = error `G2003`
  with a behavior fix — a solid is a `Rectangle`. **Fading out**: stops
  mix with their alpha already multiplied in (premultiplied Oklab), so a
  stop at alpha 0 adds no color of its own — `alpha(white, 0)` and `#00000000`
  fade the same, clean, with no dark edge. Bare `transparent` is still
  refused in `stops=` (G2006): write `alpha(white, 0)` or `alpha(black, 0)`. (WPF's
  default stop color is transparent black — a XAML `GradientStop` with no
  `Color=` fades dark there; in gogo `#00000000` fades clean, so a dark
  edge that is the wanted look needs a dark stop of its own.)
- `fill=linear|radial|conic` (default `linear`). `repeat=
  none|repeat|mirror`.
- **Aiming**: `angle=` (linear only; the CSS compass — 0 = to top, 90 = to
  right) or `from=`/`to=` box points (`0.5x0.5` = center; 0..1 of the box) —
  spelling both is an error. `from=`/`to=` aim a linear fill only: on
  `radial` and `conic` the compiler accepts them and the draw ignores
  them. Defaults: linear runs left→right; the round
  fills center in the box and reach the right edge.
- **Stops stay live**: `stop_1_color`, `stop_1_offset`, ... are real
  per-stop properties — whens and anims drive them like anything else
  (`flash.stop_1_color.a from=0, to=0.42`). Numbered from **1** in
  declaration order: `stop_1` is the FIRST stop in `stops=[...]`, not an
  array index. A driven offset never goes below the stop before it, and
  it pushes the stops after it along when it passes them: the
  declared order stays law.
- `opacity` stays free for whole-node fades. The old `Radial` type retired into this:
  `Radial color=C, solid_until=S` → `Gradient fill=radial,
  stops=[C@0, C@S, C/0@1]`.

### choice — one of N

`choice` scopes an exclusive set of `Radio`s. It is a structure word
(lowercase): the scope is erased at build — children parent flat, in order —
and every `Radio` inside joins ONE group, however deep the layout nests:

```gogo
choice size value=medium {
    Radio small text="Small"
    Radio medium text="Medium"
    Radio large text="Large"
}
```

The same set, laid out in columns:

```gogo
choice size value=medium {
    Row {
        Column { Radio small text="Small";  Radio medium text="Medium" }
        Column { Radio large text="Large" }
    }
}
```

- Every `Radio` in the scope joins one exclusive group. Radios NEED names — each
  name is a variant of the choice's enum (below). `Check` is the independent on/off
  and never joins a group (inside a choice it errors, routing to Radio).
- **Templated radios** (D142): a Radio with a BODY draws none of the default
  radio visuals — the body is the whole look, on a blank plate
  (`background=`/styles color it; the FOCUS ring stays, so keyboard focus
  still indicates). `selected` + whens
  carry the selection visual. `text=` on a bodied Radio errors — letters
  live in the body's own Labels:

  ```gogo
  choice paintMode value=color {
      Radio color 52x50 {
          Circle colorRing 35x35, border_color=#FFFFFFFF, border_thickness=1.5
          Label text="color", font_size=11, valign=top, margin_top=36
          when selected colorRing.color=accent
      }
      Radio rainbow 52x50 { ... }
  }
  ```

  The same body spelling works on `Check`: a bodied `Check name { ... }`
  is the independent twin — the same blank plate and `selected`/whens, NO
  group, and a `change` carrying a bool like the plain form.

  A repeated look factors into a **host widget** (`widget RadioLook
  for=Radio` — see Widgets § Host widgets, D276): the widget is the whole
  body, and its widget-scope `when selected` binds to the hosting Radio.
- `value=<name>` pre-presses that Radio (optional — omit for none-selected),
  named as the file writes it, in a widget's body too.
- **Wiring**: a named choice reports its pick as a `Change` event whose
  value is the picked Radio's place (`Value::VPick(1)`: the second Radio
  the file writes); the handler it names is the choice's own name
  (`paintMode`), or the one written with `on:change=<handler>`, and it
  carries the pick as the choice's enum. A choice that reports to a
  handler needs a name (G0069): the name names the enum.
  Inside a widget a choice is heard only through its `on:change=` line,
  as a node there is: `emit(<signal>)`, or in a widget with code a
  handler of that code (G5009 warns of a choice with none). Items refuse
  `on:change` (the value is "which one" and lives on the group; rows
  expose `when selected`).
- **changed means CHANGED** (D142): one report per genuine transition, both
  radio kinds. Re-tapping the current pick keeps it pressed and does NOT
  re-report.
- **The pick in code**: the build writes an enum per named choice, one
  variant per Radio in the file's order — `<Widget><Choice>` for a
  choice in a widget's body (`choice mode` in `PaintModeRow` gives
  `PaintModeRowMode`), the choice's name on a page (`choice size` gives
  `Size` in the page's module). The handler carries the variant
  (`Handler::Size(Size::Large)`, `PaintModeRowHandler::Picked(PaintModeRowMode::Rainbow)`;
  in a repeat's row the row first). The names hold the choice
  (`NAMES.size: gogo_ui::Choice<Size, 3>`), and code writes a pick with
  it: `rt.pick(NAMES.size, Size::Large)` turns that Radio on and the
  choice's others off, and reports nothing. A `match` on the enum says
  what each Radio means, so a Radio added to the file stops the build
  there. A choice whose change raises a widget's signal
  (`on:change=emit(picked)`) passes on what the signal line says. A hot
  reload refuses an edit that moves a Radio into another choice or
  renames its choice.
- Exclusivity has a **lexical home**: radios in disjoint subtrees can't
  share a group — if two far-apart controls must be exclusive, restructure
  so one `choice` encloses both (a feature: the reader sees the whole set).
  Scopes don't nest. In a `repeat`, a choice inside the row is each row's
  own (a pick in one row leaves the others as they are); a choice around
  the repeat is one group across its rows.
- Too many for their row? Write `DropDown` in place of `choice` (next).

### DropDown

One of several in the room of one: a box that shows the row picked, and
opens the list of all of them.

```gogo
View page {
    DropDown paper value=a4, on:change=PaperPicked {
        Radio a3 text="A3"
        Radio a4 text="A4"
        Radio letter text="Letter"
        Divider
        Radio custom text="Custom size…"
    }
}
```

- **It is a `choice`**, and all of a [choice](#choice--one-of-n) holds:
  `value=` is the row picked at the start, `on:change=` hears a pick as
  the choice's enum (`Handler::PaperPicked(Paper::Letter)`), each Radio
  is named by its variant. With no `on:change=` a named one on a page
  reports to the handler of its own name.
- **What it holds** (G7033): its rows, a `Radio` each with `text=` and no
  body; `Divider`s between them; a `repeat` of `Radio`s, for rows from
  code. A `Menu` in it is what a right click on the box opens. A row with
  `disabled=true` shows and cannot be picked.
- **What the box shows**: the words of the row picked, on one line from
  its left edge, and an arrow. It has no `text=` of its own (G2002). With
  no row picked it shows no words.
- **How wide it is**: its widest row, so a pick moves nothing beside it.
  In a Column it fills the width, as a Button does. Narrower, by its
  `width=`, its words are cut with a "…".
- **What opens it.** The mouse as its button goes down, so a press, a drag
  onto a row and a lift pick in one go; a finger as it lifts; Enter,
  Space, Alt+Down.
- **The list** lies over the page under the box, or over the box where the
  page has more room there. It is as wide as the box at least. A list
  longer than that room scrolls, and opens at the row picked, which has a
  check mark.
- **What closes it.** A row that is picked, a press beside it or on the
  box, Escape, Alt+Up, Back, or `Runtime::close_menu`. A press beside it
  does nothing else.
- **The keys.** Closed: Up, Down, Home and End pick the row they go to,
  and a letter the next row that starts with it. Open: the same keys go
  from row to row and pick nothing until Enter or Space; Escape leaves the
  pick as it was. The wheel over a closed one does nothing, so a page that
  is scrolled changes no setting.
- **Rows from code** are a `repeat` of `Radio`s. `selected=$item.<field>`
  says which one is picked. Their pick is heard by their own
  `on:activate=`, which gets the row as any handler in a `repeat` does:

  ```gogo
  DropDown printers {
      repeat rows by $item.name {
          Radio text=$item.name, selected=$item.is_picked, on:activate=PrinterPicked
      }
  }
  ```

  With an `on:activate=` on each row and no `on:change=`, neither the
  DropDown nor its rows need a name, and there is no enum.
- **In code** one name is the box and its rows: `NAMES.paper` is a
  `gogo_ui::DropDown<Paper, 4>`. `rt.pick(NAMES.paper, Paper::Letter)`
  picks, and reports nothing; `rt.set_visible(&mut page, NAMES.paper,
  false)` hides the box. Without `on:change=` it is a plain node.
- **Its look** is a Button's: `background=`, `corner_radius=`,
  `border_color=`, `padding=`, `font_size=`, `font_color=`. `when
  menu_opened` is its look while the list is open.
- **The list's look** is a Menu's and its rows' a MenuItem's, so one theme
  has both: `theme { Menu background=#FFFFFF  MenuItem font_size=13 }`. The
  font is not the box's: say it there too. A row of its own takes
  `background=`, `font_color=` and `padding=`, and `when focused` for the
  lit one: the accent color when not written.
- Not built: a row with a picture, a field in the box to search the rows.

## Repeat (lists from data)

`repeat` renders N children from a code-supplied collection, reconciled by
key (design: `docs/design/2026-07-15-spec-repeat-and-list.md`; codes G90xx
build / G91xx runtime refusals).

```gogo partial
Column spacing=8 {
    Label text="Today"
    repeat tasks as $task by $task.id {     // as optional: default $item
        empty { Label text="Nothing due today" }
        TaskRow title=$task.title, done=$task.done
    }
    Label text="end"
}
```

Code hands the repeat its rows through the repeat's node, every time the
collection changes (here `host.rt` is the page's `Runtime`):

```rust
fn task(id: i64, title: &str, done: bool) -> Item {
    Item::Record(vec![("id".to_string(), ItemValue::Int(id)), ("title".to_string(), ItemValue::Str(title.to_string())), ("done".to_string(), ItemValue::Bool(done))])
}
```

```rust
    let tasks: NodeId = host.page.find("tasks").expect("repeat tasks");
    let picker: NodeId = host.page.find("picker").expect("List picker");

    // The whole collection, every time it changes. Rows are matched by
    // key: a kept key keeps its row.
    host.rt.set_items(&mut host.page, tasks, &[task(1, "Buy milk", false), task(2, "Call mom", true)]).expect("two rows with different keys");
```

- **The line**: `repeat <name> [as $binding] by <key-path> { ... }` — the
  name is required (it's the `set_items` address, unique per view; a repeat
  without one is a build error, G9002); clauses
  are keyword-anchored and COMMA-FREE (the arrow-endpoint precedent), `as`
  before `by`; looks belong on the parent or the template, not on the
  line. Omitted `as` is defined sugar for `as $item`;
  since `by` must key the binding (`by $item.id` names one field: an item
  is a flat record, so there are no nested fields; bare
  `by $item` = the item IS its key — G9003 otherwise), every repeat line
  displays its item variable. A binding that would shadow a theme value or
  widget param in scope errors with the rename fix-it (G9004).
- **Erased structure**: the repeat itself draws nothing and takes no room.
  Its rows lay out as children of the repeat's parent, so a `Column`'s
  `spacing` spaces them and static siblings mix freely, in source order.
  Multiple repeats per container are fine.
- **The counted form**: `repeat marks capacity=8 { <template> }` has no
  `by`. Code shows the first N rows with `Runtime::set_count` and fills
  them itself (`set_text`, `set_prop`). `capacity=` reserves rows up front
  and is never a ceiling: a bigger count grows past it.
- **`$binding.field` reads the item's data** — a STATIC value re-applied at
  each assignment (it does not change between two assignments).
  Dots on any other `$ref` are an error: reading one is G6001 (no such
  value), naming a value or a parameter with a dot is G9008. A field may
  feed any property: text, a number, true or false, a color, a word
  (`visibility=$item.vis`) or a size (`width=$item.w`), also through a
  widget's parameter (`TaskRow done=$item.done`). The field must hold
  what the property takes; structures don't bind whole. A widget with a
  `$value` takes its `value=`, `min=` and `max=` from the item too
  (`ProgressBar value=$item.percent`), numbers all three: the bar glides
  when its item changes, and is at its place at once in a row that is
  used for another item.
- **Reconcile by key** on every `set_items`: a kept key with equal data
  keeps its row untouched (focus, states, anim positions survive), changed
  data re-binds its row in place, an absent key frees its row for reuse,
  order follows the collection. A row follows its KEY: after a re-sort
  or an edit, a row's pressed, selected or focused look stays with its
  item.
- **One item again**: `Runtime::set_item(&mut page, repeat, &item)` puts
  `item` in the place of the one with the same key and writes its row
  alone, with every other row untouched. It returns `Ok(false)` when no
  item has that key (a new item takes `set_items`), and the errors
  `set_items` gives for an item that does not fit. In a Tree the item may
  have another `level=` or `leaf=`, and with `row_height=` another
  `type`.
- **Refusals, never halts**: a duplicate key, a missing `by` field, a key
  that is neither text nor a whole number, mixed key types, and data the
  template cannot take (a missing field, or a field of another type
  than its property takes: a whole number in `text=`, text in `color=`,
  text in `font=`, a word the property does not have) each refuse the WHOLE assignment — `set_items`
  returns an error carrying the code (G9101/G9102/G9103) and the last
  good rows stay. An empty list clears legitimately.
- **`empty { ... }`** — zero-items content (initial state included):
  nothing on its line, one child (G9007). Write at most one, first in the
  body: a second one, one after the row, and an `empty { }` outside a
  repeat or a List are build errors (G9007). A
  literal `empty { }` says "considered: show nothing". A plain repeat may
  leave it out; a `List` must have one (on the List's body, G9016).
  Replaces only the repeat's own expansion; statics stay.
- **Inside the body**: names are per-row local. An event from inside a
  row carries that row's node, and `Runtime::item_key(&page, ev.node)` is
  the row's key.
- **A handler written in a row carries the row first**: its place among
  the rows the repeat made, in the order they were made (a reused row
  keeps its place). `Button pick on:activate=CellPicked` in the row gives
  `Handler::CellPicked(row)`; a signal with a value raised there gives
  `Handler::Dimmed(row, on)`. `Runtime::row_of(&page, node)` gives the
  place from a node. A name written in a row and outside one is refused
  where the build writes the page's code (one name, one variant). In a
  `List`'s or a `Tree`'s row it carries the row's key in place of the
  number ("List", "Tree"), and in a Document's `template` the block of
  code or the item of the text.
- **A repeat's name knows its rows.** The build writes `NAMES.tasks` as a
  `RepeatNames` that holds the names of one row: a row that is a widget
  gives that widget's names (`RepeatNames<TaskRowNames>`), any other row
  a struct the build writes with the row's named parts as fields (`repeat
  bigRows` gives `BigRowsSlot`). `NAMES.big_rows.at(root)` gives the names
  of the row whose node is `root` (one of `Runtime::items`), so code reads
  `NAMES.big_rows.at(root).caption` and never writes a name path for a
  row's part. The repeat's calls (`set_count`, `set_items`, `items`,
  `row_slots`, `reserve`) take the name as it is; on a page compiled at
  run time they take the repeat's node (`page.find("tasks")`). A repeat
  in a widget's body is a field of the widget's names, with its row:
  `self.names.marks.at(root).knob` in the widget's code. Its plain row's
  struct is named with the widget first (`StripTagsSlot` for `repeat
  tags` in a `Strip`).
- **Made-up rows**: `Runtime::show_sample_rows(&mut page, 3)` gives every
  repeat of the page 3 rows of made-up items, for a page shown with no
  code (a tool's preview of a `.gogo` file). Each item has the fields its
  row reads, of the type the first property that reads it takes:
  `text=$item.title` reads "Title 1", "Title 2" …, a color, a length, true
  or false and a word of the property's set come round, a `value=` sits
  between its control's `min=` and `max=`, and a `type=` field names each
  type of row in turn. A Tree's rows are a folder, then a leaf under it,
  with its folders open; a counted repeat shows its first rows as its
  file writes them. At 0 the `empty { }` content shows. It returns the
  first repeat's refusal (a field `text=` and `value=` both read fits no
  item), after the other repeats are filled.
- **Not supported**: a repeat inside another repeat's template. It is
  a build error (G9018): code fills a repeat by its one name, and every
  outer row would hold one. A repeat inside a widget
  body works: every instance has its own, `NAMES.toolbar.marks`, found
  on a page compiled at run time as `<instance>/<repeat>`
  (`page.find("toolbar/marks")`). Selection,
  keyboard and activation belong to the `List` control (next section).

## List (selection over items)

`List` is the one control that owns selection (design: the repeat spec §5,
D118; self-scrolling + `ListItem` rows: D121). Its body is statics plus
**exactly one** direct child `repeat` (G9010) whose row root is a
**`ListItem`** (G9011), stacked top-to-bottom (`spacing=` like a Column)
inside the List's own scroll viewport. Zero new state names: the chosen
row's `ListItem` holds the universal **`selected`**, the keyboard cursor
is focus (the **`focused`** state), a press in flight is **`held`**.

```gogo partial
List picker select=many, spacing=4 {
    Label .SectionHeader text="Today"
    empty { Label .Muted text="Nothing due today" }
    repeat tasks by $item.id {
        ListItem .TaskLook { TaskRow title=$item.title }
    }
}
```

```rust
    // A tap on a row: `Change` when the selection changed, then
    // `Activate`, both on the row. Its key says which item it was.
    let first_row: NodeId = host.rt.items(&host.page, tasks)[0];
    for ev in host.tap(first_row, 1.0) {
        match ev.kind {
            EventKind::Change(_) | EventKind::Activate => assert_eq!(host.rt.item_key(&host.page, ev.node), Some(&ItemKey::Int(1))),
            _ => {}
        }
    }
    assert_eq!(host.rt.selected_keys(&host.page, picker), vec![ItemKey::Int(1)]);

    // Code writes the selection too: a list of keys, empty to clear.
    host.rt.set_selected(&host.page, picker, &[ItemKey::Int(2)]).expect("key 2 is a row");
    assert_eq!(host.rt.selected_keys(&host.page, picker), vec![ItemKey::Int(2)]);
```

- **It scrolls itself** (D121 — a list that doesn't scroll is a surprise,
  and virtualization needs the List to own its viewport). The internal
  scroll pans like a `Scroll` (touch pan, fling, spring edges) and follows
  focus (the cursor stays in view). Statics
  scroll with the rows. Never wrap a List in a `Scroll`. **`layout`**
  (D128) picks the items panel — a closed set, each owning its trio:
  `Column` (default, no block) scrolls vertically with an up/down cursor;
  `Row` is the strip (horizontal pan, left/right cursor, `width=hug` +
  `max_width=` transposed); `Flow`/`Tiles` wrap (vertical scroll, arrows
  move to the nearest row in their direction). The block holds exactly the one
  `repeat`; its props style the panel (`layout Flow spacing=8`). G9017
  fences misuse; `Grid` excluded (tracks vs dynamic rows underdefined).
  **`empty` lives on the LIST body** (D128, G9016) — required; shown
  beside the statics at zero items, hidden when data arrives; a List's
  repeat carries no inner empty (plain repeats keep G9007's form). **The box is the
  viewport**: an unplaced List EXPANDS to the space its parent offers (its
  own minimum is the viewport's, near zero — WPF ListBox); any authored
  placement (`height=200`, margins, `halign=`...) keeps full authority.
  **`height=hug`** (D123) flips the minimum to the CONTENT's — the
  menu-sized list for hug parents (a centered menu Column), where the
  viewport doctrine starves to zero height; a bare hug does not scroll
  (content past the screen overflows). **`max_height=`** (D124) bounds the
  hug: `height=hug, max_height=400` follows the items up to 400 epx, then
  the internal scroll takes over — the centered-menu arc (grows while
  there's room, scrolls when there isn't; WPF's MaxHeight). It requires
  `height=hug` (a plain viewport List already takes exactly the parent's
  offer — cap that with `height=`). **`bars=`** (D138) says when the internal
  scroll's bar shows — `auto` (over the rows, coming and going), `never`
  (hidden, still pans — the handheld look), `always`, `reserve` (comes
  and goes, its space always held); the same word
  `Scroll` takes. The AXIS stays the layout's (`allow=` is Scroll
  vocabulary — a List redirects to `layout`). **Fixed content counts into the
  minimum** (D127): statics and the `empty` block size the box like any
  authored content — a bare list shows its header and "none yet" text
  even in a hug parent; only ROWS are viewport-only. Starvation reports
  itself at BUILD time where the chain proves it (G9015 — walking up from
  the List to the first ancestor with a written `height=` or
  `min_height=`, the compiler warns at a `Scroll`, and at a Column or Row
  that is `valign=`-anchored or `height=hug`; Layers, Panel, Flow and Grid
  never warn themselves, conservative by design). A content-sized
  DEFAULT was rejected: it would un-scroll any list taller than its
  screen.
- **`layout` changes while the page runs.** The block says how the rows
  lie at the start. A `when` writes another layout on the List by its
  name, and code writes one with `rt.set_prop(picker, prop::LAYOUT,
  prop::Layout::Column)`; `clear_prop` takes the write back. The words
  are the block's: `Row`, `Column`, `Flow`, `Tiles`.

  ```gogo
  arrangement side

  View v {
      List picker width=fill, height=36 {
          empty { }
          layout Row spacing=2 {
              repeat tabs by $item.id {
                  ListItem { Label text=$item.title }
              }
          }
      }
  }

  when side {
      picker.layout = Column
      picker.width = 220
      picker.height = fill
  }
  ```

  The rows stay the nodes they are: the selection, the row that has the
  keyboard and each row's key are kept, and only the places change. The
  List scrolls on the new layout's axis; its offset on the other axis is
  kept for the turn back. Three rules, each a build error (G9017):
  - A List whose `layout` is written needs the block: a List with no
    block has no box to lay out another way.
  - `layout=` is never written on the List's own line: the block is
    where a List says it.
  - A write that turns the List onto its other axis (a strip into a
    column, or back) needs a size for that axis: on the List's line, or
    beside the write (`picker.height = fill`). A List takes the room of
    its scroll axis by itself only for the layout its block writes.

  The words on the block's line (`layout Tiles cols=3`) are the block's
  kind's own: a List turned into another kind lays out with that kind's
  defaults, and `spacing=` holds for each.
- **`template` writes a row's body once.** A `template ListItem` line
  in the List's body holds the body every row with none takes. Its
  `$params` are the words such a row writes:

  ```gogo
  List picker {
      template ListItem $title="", $note="" {
          Column {
              Label title text=$title
              Label text=$note, font_size=12
          }
          when selected title.font_weight=bold
      }
      empty { }
      repeat tasks by $item.id {
          ListItem title=$item.title, note=$item.note
      }
  }
  ```

  - **One node** inside, the row's body, with `when` lines beside it. A
    `when selected` (or `focused`, `held`) there answers the ROW's
    state. A word with no name before it is the row's (`when selected
    background=#2C2F38` colors the row from edge to edge); a word with
    a name is that node's (`title.font_weight=bold`), the body's own name too.
    Either takes the place of the row's default look for that state. A
    `when` on the row's own line wins where both write one property.
    In a List with a template a layout, a word with no name is refused
    (G9019): the row is one box for every layout, so its looks go on the
    row's line.
  - **A row's words**: the ones the template declares (`title=`) go to
    the template; a word a `ListItem` takes itself (`padding=`,
    `background=`) stays on the row. A word that is neither is an
    unknown property (G2001). A `$param` cannot be named as a word the
    row takes itself (G9019).
  - **A row that writes its body keeps it**: a template is for the rows
    with none.
  - **A handler's name inside a template is the page's**, as on any
    line of the page, and it carries the row's key first: `Button close
    on:activate=Closed` gives `Handler::Closed(key)`.
  - **Names inside a template are the template's own.** Its `when`
    lines use them; the build writes no name for them. Code reaches a
    row's parts through the row's words.
  - **One template a layout**, with `for_layout=` first on the line: a
    row shows the body of the template that is for the layout its List
    has now, and changes body in the frame the layout changes.

    ```gogo
    arrangement side

    View v {
        List picker width=fill, height=36 {
            template ListItem for_layout=Row, $title="" {
                Label text=$title
            }
            template ListItem for_layout=Column, $title="", $note="" {
                Column {
                    Label text=$title
                    Label text=$note, font_size=12
                }
            }
            empty { }
            layout Row spacing=2 {
                repeat tasks by $item.id {
                    ListItem title=$item.title, note=$item.note
                }
            }
        }
    }

    when side {
        picker.layout = Column
        picker.width = 220
        picker.height = fill
    }
    ```

    A template with no `for_layout=` serves every layout the others
    leave. Each layout the List can have must have one, when a row
    leans on a template: the layout its block writes, and each layout a
    `when` writes (G9019). A row gives each template the words that
    template declares: `note=` above reaches the Column template alone.
  - **What it costs**: a row of a List with a template a layout holds
    every template's body, and the ones not in use are gone (no room,
    not drawn, no touch). A change of layout allocates nothing, and
    what a body holds (a text half typed) is there when its layout
    comes back. A List with one template pays nothing for it.
  - **One template a type of row**, with `for_type=` first on the line,
    and `type=` on the row: an item's field says which body its row
    shows. A template with no `for_type=` serves every type the others
    leave.

    ```gogo
    List mail width=fill, height=fill {
        template ListItem for_type=day, $title="" {
            Label text=$title, font_size=12
        }
        template ListItem $title="", $from="" {
            Column {
                Label text=$title
                Label text=$from, font_size=12
            }
        }
        empty { Label text="No mail" }
        repeat letters by $item.id {
            ListItem type=$item.type, title=$item.title, from=$item.from
        }
    }
    ```

    The type is a text field of the item (`day` here), or a word when
    the file writes the row out (`TreeItem fonts type=group`). An item is
    asked only for the fields its own body reads: a `day` above needs no
    `from`. Items with a type no template is for are refused by
    `set_items` (G9101), and the message names the types there are. One
    List has templates for layouts or for types, not both (G9019). A
    `when` writes no `type=`: hand the item again with another one.
- **`row_height=` makes rows for the items in view only.** Without it
  every item gets a row, which is right for some hundred rows. With it a
  List of 10,000 items makes the thirty rows that fit in its box and a
  few more; as the List scrolls, a row that leaves the view shows the
  item that comes into it.

  ```gogo
  List log width=fill, height=fill, row_height=24 {
      empty { Label text="Nothing yet" }
      repeat lines by $item.id {
          ListItem { Label text=$item.text }
      }
  }
  ```

  Every row of a List with `row_height=` is that tall. **Rows of several
  heights** have a type each, and the type's template says how tall its
  rows are; a template that does not say takes the List's:

  ```gogo
  Tree files width=fill, height=fill, row_height=24 {
      template TreeItem for_type=markdown, row_height=40, $title="", $note="" {
          Column {
              Label text=$title
              Label text=$note, font_size=12
          }
      }
      template TreeItem $title="" {
          Label text=$title
      }
      empty { }
      repeat rows by $item.path {
          TreeItem type=$item.type, level=$item.level, leaf=$item.is_file, title=$item.title, note=$item.note
      }
  }
  ```

  - **What stays the same**: the scroll bar, the offset and every key go
    by all the items. Down at the last row in view goes to the next
    item, End to the last one, Shift+End picks all between. The picked
    rows, and a Tree's open ones, are kept by key, in view or not. The
    row with the keyboard's cursor, and one under a finger, keep their
    item while they are scrolled out of view.
  - **What a row does not keep once it is out of view**: everything the
    item does not say. A `Check` a person ticked, the text in an
    `Input`, what code wrote on a node of the row (`rt.set_prop`), a
    running animation. Keep such a value in the item
    (`selected=$item.is_done`) and hand the items again when it changes;
    a control in such a row with no field of the item for its value is a
    build warning (G9022).
  - **A row out of view has no node.** `rt.row_for_key(&page, NAMES.log,
    &key)` gives a row's node while it has one, else `None`;
    `rt.scroll_to_key(&page, NAMES.log, &key)` brings the item into view
    in the next frame, in a List of either kind. On TurboDot:
    `host.ui.row_for_key(NAMES.log, &key)` and
    `host.ui.scroll_to_key(NAMES.log, &key)`.
  - **The rules**, each a build error (G9022): every type has a height,
    its own or the List's, or none has; the `repeat` has `by`; the rows
    lie top to bottom (no `layout` but `Column`); no row writes a height
    of its own; no `when` writes `row_height=`; and no row holds a widget
    with a `code` line, as that code would keep one item's values and
    then meet another item.
  - **The rows do not widen the List**: the ones out of view have no
    width that is known. Give the List one (`width=fill`, `width=240`).
- **`ListItem` is the row root, always** (G9011; anywhere else: G9013).
  It is the unit selection (`selected`), the focus cursor and taps attach
  to, and a drawn box like `Panel` (`background=`/`padding=`/`corner_radius=`
  /`border_*=`, blank until told) — so the row's looks live ON it. One
  child fills it; multi-part rows lay out with a `Row`/`Column` inside.
  `when focused` styles the cursor.
- **Default looks** (D122, doctrine unchanged by the D181 respelling): a
  bare row shows selection, the cursor and the
  press OUT OF THE BOX — `selected` fills the row with white at 0.3 (spec
  "Default look"), `focused` with a quarter-strength echo, `held` with
  a half-strength fill while the press is held (the ladder orders them:
  held > selected > focused — an unselected row shades up, a selected one
  dims). The default is the base look, `when` overrides it —
  an authored `when selected`/`when focused`/`when held` (node or style)
  replaces that state's default entirely, PER STATE. `hovered` stays
  opt-in;
  `select=off` rows skip only the selected default (menus still flash on
  press). Two feel rules come with the defaults (user-caught): the press shade
  mirrors "release here would tap" — sliding off the row clears it, sliding
  back re-arms it — and the cursor echo draws only for key-driven focus (a
  tap parks focus silently). Since D129 that gating IS the `focused`
  state's
  one meaning — visible-focus — so authored `when focused` responses
  behave
  the same way; the row-local `kb_only` special case is gone.
- **`select=`** — `one` (default), `many`, or `off` (activation/focus
  without selection — menus; gogo's shipped opt-out word). Closed set
  (G0057). Code may write the mode
  (`rt.set_prop(list, prop::SELECT, Select::Many)`): the next tap follows it at
  once, and at the next `tick` the selection does too: `off` lets every
  row go, `one` keeps the first selected row in the List's order.
- **One handler on the List**: `List picker on:activate=Open,
  on:change=Picked` — a row that names no `on:` line of its own answers
  with its List's.
- **Handlers carry the row's key**, the value its `repeat`'s `by` names:
  `on:activate=Open` is `Handler::Open(ItemKey)`, `on:change=Picked` is
  `Handler::Picked(ItemKey)` (the row whose press changed the selection),
  and every `on:` line written inside a `ListItem` carries the key
  first, then the value its event has. A List whose `repeat` has no `by`
  has no keys: what is written in its rows carries the row's number, as
  in any `repeat`, and the List's own lines carry nothing.
- **`on:drag_out=` lets a person drag a row away**: with the mouse once it
  moves 4 epx, with a finger that held the row still for half a second.
  `on:drag_out=RowDraggedOut` is `Handler::RowDraggedOut(ItemKey,
  PointEpx)`: the row's key, and where the pointer is, in the page's epx.
  It comes once, with the pointer still down. The row stays where it is,
  no `activate` follows, and that drag does not scroll the List. Your code
  says what the drag is for: on TurboDot `host.drag_as_pane(key,
  DragLabel { name: "main.rs", icon: Some(icons::RUST), hint: "Esc to
  cancel" })` has the row's icon and name follow the pointer, and the
  `Dock` it is let go over opens it there (`on:pane_from_outside=`,
  § Dock).
- **Gestures** (user call, 2026-07-15): tap or Enter/Space on an item
  ALWAYS fires `activate` on the row; selection is the mode's side effect
  — `one` selects it (tapping the selected item never deselects — radio
  doctrine; clearing comes from code), `many` toggles it, `off` nothing.
  `change` fires, on the row too, only when the selection actually
  changed (changed means CHANGED). A write from code fires no event:
  `set_selected` answers whether the selection changed. The
  cursor follows the tap; an arrow moves it to the nearest box that takes
  the keyboard in that direction: the next row, or a `Button` among the
  statics or outside the List (a `Label` static and `empty` text take no
  keyboard, and neither is ever selected). A `Button`
  inside a row takes its own presses — tapping it fires the button, not
  the row (WP semantics).
- **A field picks in its List** with `unused_keys_to=` on the Input
  (`Input search unused_keys_to=results`): while the field has the
  keyboard, the keys it does not use go to the List or Tree it names.
  Down and Up pick the row after and before the one picked (with none
  picked, Down the first and Up the last), Page Down and Page Up a
  view's length, as below; the row picked scrolls into view, and a
  changed pick raises `change` as a tap does. The field keeps its
  typing, its Left, Right, Home, End and its Enter: code opens the row
  picked at the field's `key` (`on:key=`, raised at every Enter). In a
  widget's body the name is a box
  of that body. A List with `select=off` picks nothing. A name of no
  List or Tree does not build (G2039).
- **Home, End and the page keys**, with the keyboard's cursor on a row:
  Home and End go to the first and the last row. Page Down goes to the
  last row whole in view, and from that row one view's length further;
  Page Up the same toward the first row. The List scrolls the cursor
  into view. They move the cursor and select nothing.
- **Many rows with a mouse and with Shift** (`select=many`). A finger's
  tap flips its row, as above. A MOUSE picks as a file list's does: a
  plain click picks its row alone, a click with Ctrl flips one row, a
  click with Shift picks every row from the row picked last to the row
  under it, and Ctrl+Shift adds that range to the rows picked. On the
  keyboard, Shift with an arrow, Home, End or a page key picks from the
  row picked last (the row the cursor was on, when none was) to the
  cursor, and Ctrl+A picks every row. A click with Ctrl or Shift picks
  only: it raises `change` and no `activate`. Each of them raises one
  `change`, when the selection changed. Under `select=one` and
  `select=off` Shift and Ctrl mean nothing.
- **The selection** — `Runtime::selected_keys` reads it: no key or one
  under `one`, any number under `many`, present keys in collection order,
  then inert keys in the order they entered. **Inert keys** (no present
  item) render nothing, error nothing, and read back until reassigned or
  the item arrives — select-then-load needs no author code. Invalid writes
  (wrong shape, duplicate key, any write under `off`) are **refused whole**
  (G9104) and the last good selection stays — under `off` the write is
  refused but `activate` still fires per row.
- **Row styling** lives on the `ListItem`: `when selected` (selection),
  `when held` (press feedback — legal on rows like on buttons; the
  List's press tracking flips it, a pan-cancel or off-row release disarms),
  `when focused` (the cursor). A `when selected` on a node INSIDE the row
  never fires — the List drives the ROOT (linted, G9014; toggle buttons
  drive their own selected and stay quiet).
- **Reconcile keeps selection by key**: reorders move it, an item whose
  data changed keeps its row and its selection, and an empty collection
  leaves the selection inert. Hot reload carries it: a List's selection and a
  repeat's rows are on the reloaded page (`Runtime::carried_to`).

## Tabs (one tab picked, always)

A `Tabs` is a strip of tabs, or tabs down a side, with one of them
picked. It is the List's sibling: a `Tab` is its row as a `ListItem` is
a List's, a `template Tab` line gives the tabs their body, and a
`layout` block says how they lie. Three things differ from a List: one
tab is ALWAYS picked, tabs written out and tabs made from data sit in
one strip, and the page's code gets each tab as a variant of an enum.

```gogo
Tabs tabs width=fill, height=hug, on:change=TabPicked, on:close=TabClosed, on:reorder=TabMoved {
    template Tab $title="" {
        Row spacing=8, padding=8 {
            Label title text=$title
            Button close text="x", on:activate=TabClosed
        }
        when selected background=#2C2F38
    }
    layout Row spacing=2 {
        Tab all padding=8 {
            Label text="All notes"
            when selected background=#2C2F38
        }
        repeat notes by $item.id {
            Tab note title=$item.title
        }
    }
}
```

The page's code, on TurboDot (`examples/tour/src/lib.rs`, module `tabs`).
`Handler::TabPicked(tab)`, from a tap or Ctrl+Tab, comes with the tab picked
already: the page shows what belongs to it (`show_tabs`). The others:

```rust
                // A tab's own button, Ctrl+W, the mouse's middle button.
                // No tab closes by itself: the page takes the note out
                // of its list, and the tab before it is picked.
                Handler::TabClosed(Tab::Note(ItemKey::Int(id))) => {
                    self.open.retain(|(open, _)| *open != id);
                    // The tab's page goes with it: its `left`, then freed.
                    host.nav.close_child_page(NAMES.content, id);
                    self.show_tabs(host);
                }
                // "All notes" stays.
                Handler::TabClosed(_) => {}
                // A tab was dragged: the strip's order is the page's list.
                Handler::TabMoved(Tab::Note(ItemKey::Int(id)), place) => {
                    if let Some(from) = self.open.iter().position(|(open, _)| *open == id) {
                        let note: (i64, String) = self.open.remove(from);
                        self.open.insert(place, note);
                        self.show_tabs(host);
                    }
                }
                Handler::TabMoved(..) => {}
                Handler::SidePicked(side) => self.side = side,
```

- **The body** holds the Tabs' `template` lines and ONE `layout` block,
  and nothing else (G9020). A box beside the tabs (a "new tab" button,
  the tab's content) is written beside the `Tabs`, in the `Row` or
  `Column` around it.
- **`layout` is required** and holds the tabs: `layout Row` is a strip,
  `layout Column` tabs down a side, `layout Flow` and `layout Tiles`
  wrap. The block's words style it (`layout Row spacing=2`). A `when` or
  code turns the tabs another way (`tabs.layout = Column`), and
  `template Tab for_layout=Column` gives that way its own body: both as
  on a List. The Tabs scrolls itself along the way its tabs lie, as a
  List does; `height=hug` on a strip makes it as tall as its tallest tab.
- **A page a tab**: one `ChildPage` box beside the `Tabs`, and
  `Nav::show_child_page` in the handler of `on:change=`. The box keeps
  each tab's page, the hidden ones asleep: COOKBOOK, "How do I show a
  page a tab, and keep each as it was left?". With
  `open_pages_inside=true` on the box, what a tab's page opens belongs to
  that tab.
- **The tabs** are `Tab` lines written out, each with a name, and at
  most one `repeat … by` whose row is one named `Tab`. They lie in the
  order the file writes them: a tab written before the `repeat` stays
  first. The `repeat` needs `by`: a tab is known by its row's key. A
  Tabs has no `empty { }` and no `select=`.
- **One tab is picked**: at the start the first tab written out, or the
  one that says `selected=true`. The picked `Tab` holds `selected`; a
  tap picks, so do Enter and Space on the keyboard's cursor; a tap on
  the picked tab picks nothing (`on:reselect=` hears it). A Tabs whose tabs all come from its
  `repeat` picks the first row it gets.
- **The picked tab lies over its neighbours.** Tabs that overlap
  (`layout Row spacing=-10`) show the picked one whole, and a press
  where two overlap is the picked tab's. Of two others, the one nearer to
  the picked tab lies over the other. A tab picked out of view is
  brought into view in the frame that picks it.
- **The pick stays with its key.** `set_items` in another order keeps
  the same item picked. When the picked tab's item is gone, the tab
  before it is picked, with no event: the code that took the item away
  reads `picked_tab`. Hot reload carries the pick.
- **The enum of the tabs.** A build writes one a Tabs, named from the
  Tabs' name with `Tab` at its end: `Tabs side` gives `SideTab`; a name
  that ends in `tabs` loses its `s` (`Tabs tabs` gives `Tab`, `Tabs
  fileTabs` gives `FileTab`). A tab written out is a plain variant
  (`Tab all` is `Tab::All`); the `repeat`'s tab holds its row's key
  (`Tab note` is `Tab::Note(ItemKey)`). A Tabs with no `repeat` gets a
  `Copy` enum. In the page's names the Tabs is typed by it
  (`NAMES.tabs` is a `gogo_ui::TabsName<Tab>`), so a tab of another
  Tabs does not compile.
- **Handlers carry the tab.** `on:change=TabPicked` on the Tabs' line is
  `Handler::TabPicked(Tab)`, `on:close=TabClosed` is
  `Handler::TabClosed(Tab)`. Every `on:` line written inside a `Tab`
  (its body, its template) carries the tab first, then the value its
  event has (`Handler::Sized(Tab, f64)`): a tab's close button and the
  Tabs' `on:close=` name ONE handler. A `Tab`'s name says which tab it
  is, so it is no handler's name; `on:activate=` on a `Tab` or on the
  Tabs hears a click on a tab, the picked one too.
- **The mouse picks a tab as its button goes down**: `change` comes with the
  press, `activate` with the lift. A finger picks as it lifts, both events
  then: it may be about to scroll the strip. The mouse shows a hand over a
  tab. A tab dragged away leaves its strip, or its group of a `Dock`, with
  the tab picked that was picked before the press.
- **`on:reselect=TabReselected`** hears a click on the picked tab alone, with
  the tab (`Handler::TabReselected(Tab)`), and none when that click drags the
  tab: where a page goes back to the start
  of that tab, or scrolls its list to the top.
- **No tab closes by itself.** `on:close=` is a request: Ctrl+W asks for
  the picked tab, a press of the mouse's middle button for the tab under
  it. The page's handler takes the item out of its data and hands the
  `repeat` its items again.
- **`on:reorder=` lets the user drag a tab** along the strip, with the
  mouse or with a finger that held it still for half a second. A line in
  the page's `accent` shows where it will go. `on:reorder=TabMoved` is
  `Handler::TabMoved(Tab, usize)`: the tab, and its new place among the
  tabs of the `repeat`, from 0. Nothing has moved yet, for the order is
  your data's: take the item out, put it back in at that place, hand the
  `repeat` its items. The place is right for a list the item was taken
  out of, so `let item = list.remove(from); list.insert(place, item);`.
  Without the line no tab drags. A tab written out keeps its place, and a
  `Tabs` of such tabs alone refuses the line (G9020).
- **`on:drag_out=` hears a tab dragged out of the strip**: the pointer is
  24 epx or more away from it, still down. Where the host moves a window
  with the pointer (TurboDot on Windows), the tab leaves at the strip's
  edge: 4 epx out of it with a mouse. `on:drag_out=TabDraggedOut` is
  `Handler::TabDraggedOut(Tab, PointEpx)`: the tab, and where the pointer
  is, in the page's epx. It comes once, and the drag is over with it: the
  tab is where it was. Take its item out of your list, hand the `repeat`
  its items, and give the tab's page its new place, such as a window of
  its own (`Nav::show_window`, `Nav::move_child_page_here`). With the
  line, the one tab of a `repeat` drags out too; without it no tab leaves
  its strip. A tab written out never does.
- **Keys.** Arrows move the keyboard's cursor among the tabs and the
  buttons inside them (a tab, its close button, the next tab), as in a
  List; Home and End, with the cursor on a tab, go to the first and the
  last tab. Ctrl+Tab picks the next tab and Ctrl+Shift+Tab the one before,
  each around the ends, also while a text field has the keyboard. The
  Tabs that takes them: the innermost one around the node that has the
  keyboard, else the first Tabs of the page. TurboDot asks its pages
  from the topmost down, so the Tabs of the page that holds a child page
  takes the keys while a field of the child page is typed in.
- **The mouse wheel**, in a TurboDot program, pans a strip sideways.
- **From code**: `rt.pick_tab(&page, NAMES.tabs, &Tab::All)` picks,
  `rt.picked_tab(&page, NAMES.tabs)` reads; on TurboDot
  `host.ui.pick_tab(NAMES.tabs, &Tab::All)` and
  `host.ui.picked_tab(NAMES.tabs)`. A write from code raises no event.
  A tab of the `repeat` picked before its row is there is picked when
  `set_items` brings the row.
- **Looks.** A `Tab` is a drawn box as a `ListItem` is
  (`background=`, `padding=`, `corner_radius=`, `border_*=`), with a
  ListItem's default looks for `selected` and `focused`; a
  `when selected` the file writes replaces that state's default. A press
  has no look of its own: the mouse picks the tab as its button goes
  down. `when held` gives it one, for a finger, which picks as it lifts.
- **In a widget**: each copy of the widget has its own tabs, and the enum
  is the build's, with the widget's name in front (`Tabs tabs` in `widget
  Sections` gives `SectionsTab`). See Dock, "In a widget".
- **Not built yet**: a `Tabs` in a repeat's row (G9020), tabs that shrink
  to fit or a menu of the ones out of view,
  and a strip that scrolls while a tab is held at its end.

## Dock (panes a person arranges)

A `Dock` fills a page with panes: the file tree, the open files, an
outline. The person drags a pane by its tab to another place, moves the
bars between panes and picks their tabs.
The file says where the panes are at the start; what the person made of
it is one value the program keeps.

```gogo
View page {
    Dock work width=fill, height=fill, on:change=PanePicked, on:close=PaneClosed {
        template Tab $title="" {
            Row spacing=8, padding=8 {
                Label title text=$title
                Button close text="x", on:activate=PaneClosed
            }
            when selected background=#2C2F38
        }
        layout Row {
            Pane files title="Files", width=260, min_width=160 { Label one text="The files" }
            Tabs editors {
                repeat open by $item.path {
                    Pane file title=$item.name { Label body text=$item.name }
                }
                empty { Label hint text="Open a file" }
            }
            Column width=320 {
                Pane outline title="Outline" { Label two text="The outline" }
                Pane problems title="Problems", height=200 { Label three text="No problems" }
            }
        }
    }
}
```

- **The body** holds `template` lines and ONE `layout` block, and
  nothing else (G7028).
  - `template Tab` is the body of each pane's tab, with `$params` the
    `Pane` lines give (`title=`). It is required.
  - `template TabBar` says how every strip of tabs looks (`height=30,
    background=…, spacing=2`), `template Splitter` how every bar between
    two panes looks (`thickness=`, `color=`, a `when hovered`). Both may
    be left out.
  - **`template TabBar` may hold boxes**, such as a button that opens one
    more tab. Each strip has them, after its last tab:

    ```gogo partial
    template TabBar height=34, background=#24262E {
        Row newFileRoom visibility=gone {
            Button newFile text="+", accessibility_name="New file", valign=center, on:activate=NewFile
        }
        when selected newFileRoom.visibility = visible
    }
    ```

    - `gap fill` before a box puts it at the strip's right end, as in any
      `Row`.
    - With more tabs than fit, the boxes stand at the strip's right end,
      and the tabs scroll in the room beside them.
    - `when selected` in the block is for the strip of the group in use,
      the one the person pressed last. The button above shows there alone.
    - `Handler::NewFile` carries no row. A press on the button puts its
      group in use first: `host.ui.picked_tab(NAMES.work)` is the pane that
      shows there, and `host.ui.open_new_panes_beside(pane)` has the next
      new pane open beside it.
    - The tabs are those of the panes: a `Tab`, a `layout` or a `repeat` in
      the block does not build (G7028).
  - `template TitleBar` is the title bar of each window a pane is
    dragged into (`can_drag_pane_to_new_window=true`). It may be left
    out: the Dock then draws a plain bar. In a Dock whose line does not
    say that word it does not build.
  - `layout Row` puts the panes side by side, `layout Column` one over
    the other.
- **In the `layout` block**: a `Row` or a `Column` splits the room, a
  `Pane` is a pane with a place of its own, and a `Tabs` is one place for
  many panes. These lines say where things are and how large; looks go on
  the `Pane` or on the templates.
- **A size** is the one along the way the box lies: `width=` in a `Row`,
  `height=` in a `Column`. A number stays when the window grows; `fill`,
  or no size, takes what is left, and two of them share it. If no box of
  a split is `fill`, the last one takes what is left.
- **A pane that closes gives its room to one other pane**, and all others
  keep their sizes. The same when a pane is dragged away. The first of
  these takes the room:
  - the pane that gave it up, when the closed one was dropped beside it;
  - the nearest pane with no size on its line, the left or upper one
    before the other. `files` above has `width=260`: it keeps its width,
    and moves over when it lies in between;
  - with sizes on every line, the last one. It has its own size again
    once another pane opens.

  The panes of a `repeat` share one line, which has no size. If one of them
  is to keep its width, as a list of files does, say so once it is there:
  `host.ui.keep_pane_width(pane)`.
- **A pane goes anywhere, by its tab.** The mouse drags it, or a finger
  that held it still for half a second. A mark in the page's `accent`
  shows what the drop will do, and nothing moves before:
  - along a strip, a line: between those two tabs;
  - over the middle of a place, a tint of it: behind a tab there;
  - near a side of a place (the outer tenth), a tint of half of it: the
    place is split, and the pane gets that half;
  - at the Dock's own edge (the outer 8 epx, under the strips), a tint of
    a third of the Dock: beside everything in it.

  The empty room of a strip drags all its tabs at once. Where there is no
  mark a drop does nothing, and Escape puts everything back. The dropped
  pane is picked; `on:change=` comes when it did not show before.
- **`can_drag=false` on a `Pane` keeps it in its place**, as a start page
  that is always the first tab. Its tab drags nowhere, nor does its group
  by the empty room of the strip, and a tab let go before it lands after
  it.
- **`on:reselect=` on the `Dock`** hears a press on the tab of the pane in
  use, as on a `Tabs`. A press on the picked tab of another group puts that
  group in use: that is a `change`.
- **`can_drag_pane_to_new_window=true` lets a pane leave the window.** Written on the
  Dock's line. A tab dragged out of its strip, or the empty room of a
  strip with all its tabs, opens in a window of its own: a pane window.
  It opens under the pointer and follows it until the button lifts, and
  lands where the person lets go (Windows). TurboDot opens it as large as
  the pane was, and at most half as wide and half as high as the display.
  - Along its strip a tab goes to another place there, with a line
    between two tabs. It has its window once the pointer is out of the
    strip, as far as a press may shake (4 epx with a mouse).
  - Where a host's windows do not follow the pointer (macOS, Linux), the
    tab stays in the Dock, with the marks of a drop there, until it is
    24 epx out of the Dock. Its window opens where the system puts it.
    A host says which it is: `Input::set_can_windows_follow_pointer`.
  - The pane stays a pane of its page: its nodes, its name in the enum,
    its events. A page shown in it (`ChildPage`) goes along.
  - A pane window has the Dock's places: a tab dragged inside it joins a
    group, splits one, or lies beside everything.
  - Let go of the new window over another pane window, or over the Dock,
    and its pane lands there, as a strip dragged there does (Windows). So
    two panes share one window. While the window is held there, the Dock
    shows the mark of where it lands, and the window is see-through so
    the mark shows under it. One pane alone lands between two tabs of a
    strip it is let go over, also where those tabs sit in a title bar.
  - A pane window with several groups lands whole. Beside a place, or
    beside everything, its groups lie as they did. Behind the tabs of a
    place its panes are tabs there, in the order of its groups.
  - A pane window may lie behind other windows. In TurboDot a page
    brings it to the front by one of its panes:
    `host.nav.bring_pane_window_to_front(pane)`, for a press elsewhere
    that means that pane. For a pane in its Dock the call does nothing.
  - A pane window with one pane moves by that pane's tab: drag the tab,
    or its strip, and the window follows the pointer again. Let go over
    the Dock and the pane is back in it (Windows).
  - A pane window has a title bar the Dock draws, 36 epx high: the
    window's tabs, and buttons that minimize, maximize and close the
    window. The bar's free room moves the window as a `TitleBar`'s does,
    and a window moved by it lands as one dragged by its tab (Windows).
    On macOS and Linux the window keeps the system's title bar, and the
    Dock draws none.
  - The tabs of a window with one group sit in the bar, standing on the
    pane they pick: the window has one row on top. The free room beside
    them moves the window. A window split into several groups keeps each
    group's tabs over its panes, and its bar holds the buttons alone.
  - The taskbar names a pane window by that pane and then by the program:
    "notes.txt - Storvald". The name is the words of the pane's tab
    (`Runtime::pane_window_name`), also where `template TitleBar` writes
    the bar.
  - **`template TitleBar` writes that bar in the page's file.** Its line
    takes a `Row`'s words (`height=`, `background=`, `spacing=`), its
    block is what the bar holds, and a `WindowButton` in it acts on the
    pane's window.

    ```gogo partial
    template TitleBar height=34, background=#20232B, show_under_system_title_bar_macos_linux=false {
        PaneTabs
        WindowButton close action=close, text="×", width=46, height=fill
    }
    ```

    - **`PaneTabs` is where the window's tabs sit in the bar.** It fills
      what the bar's other boxes leave; `width=` and `height=` on its
      line say otherwise. It takes no name and no block, a bar has one,
      and it builds in a Dock's `template TitleBar` alone (G7028).
      Without the line the tabs stay under the bar, and the bar names
      the pane itself:

    ```gogo partial
    template TitleBar $title="", height=34, background=#20232B, show_under_system_title_bar_macos_linux=false {
        Label name text=$title, width=fill, padding_left=12, valign=center
        WindowButton close action=close, text="×", width=46, height=fill
    }
    ```

    - Each `$param` is the word of that name on the line of the `Pane`
      the window shows (`title="Files"`, `title=$item.name`), the same
      line that gives `template Tab` its words. A word only the bar
      takes is written there too. A line that leaves a word out gets
      what the template says for it (`$title=""`).
    - The bar follows the pane: another tab picked in the window, or an
      item set again with another name, and the bar shows it.
    - `show_under_system_title_bar_macos_linux=` is required, as on a
      page's `TitleBar`: `false`, the bar is gone where the system draws
      a window's title bar, and the tabs are over their panes; `true`, it
      stays as a row under the system's, with its `WindowButton`s gone.
    - A `$param` cannot have the name of a word a `Pane` takes itself
      (`$width`), nor `$window` (G7028).
  - The window's close button puts its panes back where a new pane of
    their line opens.
  - The last pane the Dock itself shows stays in it.
  - A menu or a list opened in a pane window stays inside that window.
  - Where the program shows one window alone (a phone, a program shown
    inside another), every pane stays in the Dock.
  - Code moves a pane of such a Dock the same way:
    `host.ui.move_pane_to_window(NAMES.files, size)`. It gives `None` for
    a pane of a Dock whose line does not say the word: that Dock is built
    with nothing for a pane window, and pays for none.
- **`on:pane_from_outside=` takes panes of another page.** Written on the
  Dock's line. A pane window of another page that is held over the Dock,
  or over a pane window of the Dock, shows the Dock's mark there, as a tab
  dragged in the Dock does. Let go, the Dock's page hears the event, and
  nothing has moved: its code takes the panes (Windows).
  - `host.with_page_of_outside_panes(|from: &mut P, host, panes| …)` calls
    the page the panes are of, with each pane as that page knows it, in
    the order of their tabs: `OutsidePane::Row(key)` for a row of a
    `repeat`, `OutsidePane::Written(node)` for a pane its file writes by
    itself. That page takes a row out of its list, and hides a pane it
    writes (`host.ui.set_visible(pane, false)`); its pane window closes
    with its last pane that shows.
  - The page that heard the event adds them to its own list
    (`set_items`), and `host.ui.land_panes_from_outside(&panes)` puts
    the new panes where the mark was: the first one there, each next one
    a tab behind it.
  - A pane the file writes by itself has no row to take away: its page
    gives what it shows, as a page in a `ChildPage` of it, and hides the
    pane. A page that gives nothing leaves the pane in its window.
  - A page that shows in a pane's `ChildPage` box goes along when the
    code moves it: `Nav::move_child_page_here`, or
    `Nav::move_child_page_here_as` where the two pages call the pane by
    two keys.
  - **A row of a list comes the same way**, on every system. In the handler
    of a List's or a Tree's `on:drag_out=`, `host.drag_as_pane(key,
    DragLabel { name: "main.rs", icon: Some(icons::RUST), hint: "Esc to
    cancel" })` has that name follow the pointer, with the icon left of it
    (`None`: none) and the smaller line under it (`""`: none), and each
    Dock under it that has `on:pane_from_outside=` shows its mark. Let go
    there, its page
    hears the event and opens what the key stands for. It gets the key as
    `OutsidePane::Row(key)`: from `with_page_of_outside_panes` for a list
    in another page, from `host.panes_from_outside()` for a list in its
    own.
  - Let go outside the program's windows, the row gets a window of its own,
    where the Dock also says `can_drag_pane_to_new_window=true`. On Windows
    that window goes along with the pointer before, with the name in its
    title bar; the page opens nothing until the person lets go. It is a
    quarter of the display: half as wide and half as high. Esc ends the
    drag, and a row let go over its list stays a row.
- **The bars are there by themselves**, one between each two boxes, and
  they are `Splitter`s: the same grab room, cursor, keys and looks
  (Properties § Splitter). A `Splitter` line in a Dock does not build.
- **How small a pane goes**: to its `min_width=` and `min_height=`, 40
  with none written. A `max_width=` holds a place when every pane in it
  has one. The same number in both holds a pane at that size. These words
  stand on the `Pane`'s own line: a style or a `when` cannot give them.
- **A pane cuts what does not fit it**, and what is in it has no say in
  the layout around it: a pane whose text grows lays out alone.
- **A `Tabs` in the block has a name and stays.** It holds `Pane` lines,
  `repeat`s that make one `Pane` an item (`by` is required), and one
  `empty { }`: what it shows when its last pane is gone. A place with no
  `Tabs` line goes away with its last pane.
  - While panes of its `repeat` are open in another place of the same Row
    or Column, it goes too: that place takes the room, and is the `Tabs`
    from then on. So nobody reads "Press a file to open it" beside an open
    file. A place that holds another pane as well, such as a list of
    files, does not count.
- **A pane dropped beside another gets half of its room**, a third of the
  Dock's at the Dock's own edge. One whose line has a `width=` keeps the
  width it has, up to that much; the same for `height=`, under or over
  another. The mark shows it.
- **Where a new item's pane opens**: in the `Tabs` the person last used
  among those with a pane of that `repeat`, else where the file has it;
  beside the item before it in the list, the first one before the
  others. It is not picked by itself: the
  code that opens a file picks it (`pick_tab`). A pane picked before its
  item is there is picked when `set_items` brings it.
- **The group in use** is the one the person pressed last (also in a
  child page shown in one of its panes), or the one with the keyboard. Its picked pane is the Dock's `picked_tab`. Ctrl+Tab
  and Ctrl+Shift+Tab walk its tabs, Ctrl+W asks to close its picked pane.
- **`on:change=` comes each time the pane in use is another**: a tab
  picked, a click on the picked tab of another group, a press anywhere
  in another group's pane, or the keyboard going there. A press on a tab
  says it once, when it picks the tab. A list of files that
  follows the file in view, as VS Code's does, needs only this handler.
- **The enum of the panes.** A build writes one a Dock, named from the
  Dock's name with `Pane` at its end: `Dock work` gives `WorkPane`; a
  name that ends in `panes` loses its `s` (`Dock panes` gives `Pane`). A
  pane written out is a plain variant (`WorkPane::Files`), a `repeat`'s
  holds its item's key (`WorkPane::File(ItemKey)`).
- **Handlers carry the pane**: `on:change=PanePicked` on the Dock's line
  is `Handler::PanePicked(WorkPane)`, `on:close=PaneClosed` is
  `Handler::PaneClosed(WorkPane)`, and so is each `on:` line inside
  `template Tab`. An `on:` line inside the `Pane` of a `repeat` carries
  the item's key first (`Handler::Saved(ItemKey)`), as in any row.
- **No pane closes by itself.** `on:close=` is a request, as in a `Tabs`:
  the handler takes the item out of its data and hands the `repeat` its
  items again. Ctrl+W and the mouse's middle button ask only for panes of
  a `repeat`; a pane written out stays.
- **Nothing is made or freed when a pane changes its place.** It keeps
  its text, its caret and where it was scrolled. A pane behind a tab is
  neither laid out nor drawn.
- **A page a pane**: a `ChildPage` box in the `Pane`, and
  `Nav::show_child_page` on that box with the pane's key: COOKBOOK, "How
  does the person arrange the panes of a page?".
- **Kept between runs** by the same three calls as a `Splitter`'s sizes:
  `host.ui.save_layout()`, `host.ui.restore_layout(&saved)` before the
  first frame, `host.ui.reset_layout()`. One value holds the whole page.
  It has nothing of a Dock the person never changed. A saved pane whose
  item has not come yet keeps its place until the `repeat` gets its
  items; a pane the saved layout does not name goes where the file has
  it.
- **From code**: `host.ui.pick_tab(NAMES.work, &WorkPane::Files)` and
  `host.ui.picked_tab(NAMES.work)`, as on a `Tabs`.
- **Hide a pane**: `host.ui.set_visible(NAMES.files, false)`, as for any
  box. Its tab goes with it, and when nothing else shows in its place, so
  do the place and its bar. `set_visible(NAMES.files, true)` puts it back
  where it was, as large as it was: in front if it was the picked one,
  else behind its tab. `pick_tab` on a hidden pane shows it and picks it.
  - `host.ui.is_pane_hidden(NAMES.files)` answers for a key that does
    both. A pane behind another tab is not hidden.
  - `host.ui.is_pane_shown(pane)` says whether a pane is the one that
    shows in its place, for a page that makes what a pane holds when it
    first shows: of twenty open files, the one in view is read.
  - `host.ui.is_new_pane_beside(pane)` says whether the next new pane of
    `pane`'s `repeat` opens where `pane` is, as a tab beside it: a new one
    goes where the person used one last. For a page whose next file takes
    the place of one that was only looked at, in that place alone.
  - `host.ui.open_new_panes_in_window_of(pane, |key| …)` has the next new
    pane of a `repeat` open in the window `pane` is in, in the group of
    tabs used last that shows a pane whose key the closure says yes to.
    For a page with lists of files in panes: a file pressed in one opens
    among the files there, and the lists stay in view. It returns false
    when that window has no place for such a pane: give the new pane one
    with `move_pane_beside`.
  - `visibility=gone` on the `Pane`'s line hides it until code shows it.
    The Pane of a `repeat` cannot say it, and a `when` cannot write it.
  - `save_layout` keeps which panes are hidden.
  - `save_layout` keeps each pane window: its panes, its size, and where
    on the desktop the person left it. `restore_layout` opens it again
    there. When no screen shows that place any more, the window opens
    where the system puts it.
  - A `Tabs` with an `empty { }` stays when all its panes are hidden, and
    shows that block.
- **In a widget** (a `Tabs` too): each copy has its own panes and its own
  layout. A saved layout finds it by the copy's name, so the copy needs
  one (G7028).

  ```gogo
  widget Frame {
      signal closed
      Panel around width=fill, height=fill, padding=10 {
          Dock work width=fill, height=fill, on:close=emit(closed) {
              template Tab $title="" { Label text=$title }
              layout Row {
                  Pane files title="Files", width=200 { }
                  Tabs editors { repeat open by $item.path { Pane file title=$item.path { } } }
              }
          }
      }
  }
  View page {
      Frame left width=fill, height=fill, on:closed=LeftClosed
  }
  ```

  - The panes' enum is the build's, one for all copies, with the widget's
    name in front: `FrameWorkPane`, and `FramePane` for a `Dock panes`.
    Code names it `crate::ui::FrameWorkPane`.
  - The names have the copy first: `NAMES.left.work` is the Dock,
    `NAMES.left.files` its pane, `NAMES.left.open` the `repeat`. A Dock
    that is the widget's whole body has its name there too, beside `root`.
  - A signal raised on the Dock or in a tab carries the pane to the page:
    `Handler::LeftClosed(FrameWorkPane)`. The `signal` line says nothing
    of it.
  - A widget with code hears it itself: `on:close=PaneClosed` is
    `FrameHandler::PaneClosed(FrameWorkPane)`. The tour's
    `examples/tour/ui/workbench.gogo` is one.
- **Not built yet**: a pane in a window of its own, a `Dock` in a
  `repeat`'s row, a pane that folds away when it is dragged small.

## Tree (rows that open and close)

A `Tree` is a List whose rows sit at levels: a row that is open shows
the rows that belong to it, and a row that is not folds them away. A
`TreeItem` is its row, as a `ListItem` is a List's.

```gogo
Tree files width=fill, height=fill, indent=18, on:activate=FilePressed, on:open=FolderOpened {
    template TreeItem $title="" {
        Row spacing=6, padding=6 {
            Label arrow text=">", width=14
            Label title text=$title
        }
        when opened arrow.text="v"
        when leaf arrow.visibility=space_only
    }
    empty { Label text="No files" }
    repeat rows by $item.path {
        TreeItem level=$item.level, leaf=$item.is_file, title=$item.title
    }
}
```

The page's code hands the rows as ONE list, in the order they show
with every folder open, and hears each tap with the row's key:

```rust
            match event.handler {
                // A folder opened that the page has not read: its files
                // go among the rows, after it. The folder is open
                // already, so they show at once.
                Handler::FolderOpened(ItemKey::Str(path), true) if path == "assets" && !self.is_assets_read => {
                    self.is_assets_read = true;
                    self.show_files(host);
                }
                // Any other folder, and a folder closed: the Tree has
                // shown or folded away its rows already.
                Handler::FolderOpened(..) => {}
                // A tap or Enter on any row, with the row's key.
                Handler::FilePressed(ItemKey::Str(path)) => {
                    host.ui.set_text(NAMES.picked, &path);
                    self.pressed = Some(path);
                }
                Handler::FilePressed(_) => {}
                // Picked in a row's menu, with the key of the row that was
                // clicked, whichever is picked.
                Handler::CopyPath(ItemKey::Str(path)) => host.platform.copy_text(&path),
                Handler::CopyPath(_) => {}
                Handler::CloseFolders(_) => host.ui.set_opened_keys(NAMES.files, &[]),
            }
```

- **A Tree is a List** in all a List does: `select=`, its own scroll
  (never put it in a `Scroll`), statics in its body, ONE `repeat`, one
  `empty { }` for no rows, `template TreeItem` for the rows' body, a
  ListItem's default looks for `selected`, `focused` and `held`. Its
  rows lie top to bottom: it takes no `layout` block (G9021).
- **Rows the file knows are written out**: `TreeItem` lines in the
  Tree's own body, flat, each with its `level=`, as a `repeat`'s rows
  are. Such a Tree needs no `repeat`, no `empty { }` and no code:

  ```gogo
  Tree settings width=fill, height=fill, on:activate=RowPressed {
      template TreeItem $title="" {
          Row spacing=6 {
              Label arrow text=">", width=14
              Label title text=$title
          }
          when opened arrow.text="v"
          when leaf arrow.visibility=space_only
      }
      TreeItem general title="General"
      TreeItem fonts level=1, leaf=true, title="Fonts"
      TreeItem colors level=1, leaf=true, title="Colors"
      TreeItem about leaf=true, title="About"
  }
  ```

  A written row needs a name (G9021): **its name is its key**. The
  handler above gets `ItemKey::Str("fonts")` for the second row, and
  `opened_keys` and `selected_keys` hold the same. So a written row's
  name is no handler's name, as a `Tab`'s is none: its press is heard
  by `on:activate=`, on its own line or on its Tree's. Written rows
  and a `repeat` go together: each row lies where the file writes it,
  so the rows a `repeat` makes sit under a written row before them
  when their `level=` is deeper. An item may not have a written row's
  name for its key (G9103), and the `empty { }` shows while the
  `repeat` has no item.
- **`level=`** on a row is how deep it sits, a whole number from 0. A
  row belongs to the nearest row before it of a smaller level, so the
  rows are handed flat: a folder, then what it holds, each one level
  deeper.
- **`indent=`** on the Tree is how far a level moves a row's content
  in, in epx (16 when not written). Only the content moves: the row's
  own box keeps the Tree's width.
- **A row is lit edge to edge** by a word with no name before it in a
  `when` of the `template`, or of the `TreeItem` line: `when selected
  background=#2C2F38` is the row's, and the row's box starts at the
  Tree's left edge. The template's own node starts after the indent: to
  color that alone, name it (`when selected card.background=#2C2F38`).
- **A row opens, unless it says `leaf=true`.** `leaf` is a state as
  well, as `selected` is: `when leaf` answers a row that does not open
  (a file among folders), and `when opened` a row that is open. Both
  are a `TreeItem`'s only (G9021 on another node), written on the row's
  line or in its `template` beside the node they change.
- **The arrow is the file's own.** gogo draws none: any node of the
  row's body, turned by `when opened` and hidden by `when leaf`. Write
  its text in the file, not from the item: a value an item or code
  writes is over every `when`, so `when opened` could not turn it.
- **A tap** on a row picks it (as its Tree's `select=` says), opens or
  closes it when it is no leaf, and presses it. Enter and Space on the
  keyboard's cursor do the same. Three events, in that order, each on
  the row: `change` when the selection changed, `open` with the row's
  new side, `activate`. A row with no `on:` line of its own answers
  with its Tree's, so each is written once, on the Tree's line.
- **Handlers carry the row's key**, the value its `repeat`'s `by`
  names: `on:activate=FilePressed` is `Handler::FilePressed(ItemKey)`,
  `on:open=FolderOpened` is `Handler::FolderOpened(ItemKey, bool)`, and
  every `on:` line written inside a `TreeItem` carries the key first,
  then the value its event has. A row's number changes when a folder
  above it opens; its key does not. The `repeat` needs `by` (G9021).
- **`on:drag_out=` lets a person drag a row away**, as in a List (§ List):
  `Handler::RowDraggedOut(ItemKey, PointEpx)`. For a row that is not to
  drag, such as a folder, do nothing in the handler.
- **The rows that are open are kept by key.** Rows handed again in
  another order stay open, a row under a closed row that was open is
  open again when it shows, and a key with no row is kept for when its
  row comes back.
- **A folder not read yet** is a row with no `leaf=true` and no deeper
  row after it. Opening it raises `on:open=` with `true`; the handler
  reads the folder and hands the rows again, the folder's own after it.
  They show at once: the folder is open already.
- **Keys.** Up and Down move the keyboard's cursor among the rows that
  show. Right opens a closed row, and on an open one goes to its first
  row inside. Left closes an open row, and on a closed one or a leaf
  goes to the row it belongs to. Home, End and the page keys are a
  List's: a row folded away is no row to them.
- **Many rows** (`select=many`) are picked as in a List: a mouse's
  click with Ctrl or Shift, Shift with a key that moves the cursor,
  Ctrl+A. A range holds the rows that show between its two ends, not
  the rows folded away there. A click with Ctrl or Shift opens no row.
  The `change` of a range is raised on the row the click or the cursor
  landed on.
- **From code**: `rt.set_opened(&page, NAMES.files, &key, true)` opens
  a row and `false` closes it, `rt.opened_keys(NAMES.files)` reads the
  open rows' keys in the order they opened, and
  `rt.set_opened_keys(&page, NAMES.files, &keys)` puts a saved set back
  in one call; on TurboDot `host.ui.set_opened(NAMES.files, &key,
  true)`, `host.ui.opened_keys(NAMES.files)` and
  `host.ui.set_opened_keys(NAMES.files, &keys)`. A write from code
  raises no event.
- **A Tree in a widget** is a Tree of each line that places the
  widget: its own rows, its own open rows. Its rows' events leave as
  the widget's signals, and the page's handler gets the row's key
  first, as from a Tree of its own:

  ```gogo
  widget FileTree {
      signal file_pressed, folder_opened(bool)
      Tree files width=fill, height=fill, on:activate=emit(file_pressed), on:open=emit(folder_opened) {
          empty { Label text="No files" }
          repeat rows by $item.path {
              TreeItem level=$item.level, leaf=$item.is_file { Label text=$item.title }
          }
      }
  }
  View page {
      FileTree project on:file_pressed=FilePressed, on:folder_opened=FolderOpened
  }
  ```

  Here `Handler::FilePressed(ItemKey)` and
  `Handler::FolderOpened(ItemKey, bool)`; the page hands the rows with
  `set_items(NAMES.project.rows, …)`. In a widget with a `code` line the
  Tree's `on:` lines name handlers of that code, and they carry the key
  the same way (`FileTreeHandler::RowPressed(ItemKey)`).
- **A widget with code in a row** tells the page which row: the handler
  its signal is wired to carries the row's key first, then the signal's
  value. `CustomStepperWithInt32 copies on:changed=CopiesChanged` in a
  `TreeItem` is `Handler::CopiesChanged(ItemKey, i32)`. Each row has a
  widget of its own. The tour's page is
  `examples/tour/ui/tree_counts_page.gogo`.
- **A tree of thousands of files**: write `row_height=` on the Tree,
  and rows are made for the items in view only, as in a List (see
  [List](#list-selection-over-items), with an example of rows of two
  heights). A row the file writes out is as tall as its type says.
- **Not built yet**: typed letters that find a row; a `Tree` in a
  repeat's row (G9021).

## States

**The UI is a function of its states.** While a state holds, its
`when` responses overlay the declarations; when it ends, the base look
restores. One concept at three scopes — *responses live at the state's
scope, and dotted names descend from that scope*:

| scope | state | who flips it | overlays |
|-------|-----------|--------------|----------|
| app | `theme dark` variant | `Runtime::set_theme_variant` | `$values` |
| app | `when screen.landscapeSmall` class | `Runtime::set_screen` (when the screen changes size) | props + placement — closed five-class set, composes with arrangements (equal rank: the later line wins) |
| view | `arrangement expanded` | `Runtime::go` / `go()` / `toggle()` | props + placement — **exclusive**, one active |
| node | built-in `held` `hovered` `focused` `focus_within` `selected` `disabled` | input | props — they **stack** |
| a Tree's row | `opened` `leaf` | a tap or a key, the row's `leaf=` | props — they stack with the ones above |
| what a Menu is in, a `DropDown` | `menu_opened` | its `Menu` or its list opened and closed | props — they stack with the ones above |
| a `WindowButton` | `maximized` | the program that shows the page, while the window is as large as its screen | props, in the button's block |

Timing is a separate concern: [`transition` rules](#transitions). A press
highlight sits on top of whatever arrangement the screen is in.

```gogo
style GalleryItem background=charcoal {
    transition any -> selected duration=0.1, easing=cubic_out
    when held background=#FFFFFF22          // momentary, while the press is held
    when selected background=accent         // persists while toggled on
    when disabled opacity=0.4
}
Button dangerRow .GalleryItem { when held background=#B00020 }  // node-level override
```

- Built-ins: `held`, `hovered`, `focused`, `focus_within`, `disabled`,
  `selected` — always available, no declaration (an unknown state word is
  build error G0036, which names them; the retired `pressed`/`hover`/
  `focus`/`checked` are answered with the new spelling, G0035).
  `hovered`/`focused`/`focus_within`/`disabled`/`selected` are
  **universal** — legal on any node, dormant until a provider flips them.
  `disabled=true` on a node that takes input blocks it — a Button, a
  Slider, a widget that takes input, or a box with `interactive=true` (the touch stops there and reports nothing);
  on a node that takes none it's a styling flag (greys via
  `when disabled`). `selected` is "this
  one is chosen": a toggle-mode button holds its own, a `choice`'s Radios
  carry it, a `List` flips it on the chosen item's root. `held` needs a
  press surface — the Button family, a `List` row's `ListItem` (D121), a
  `Slider` (the drag brackets it), or a widget declaring
  `state_builtin held`. On any other node a `when held` builds and never
  fires (the Godot addon refused it; the Rust compiler only refuses it on
  a widget that does not declare it, G0036). From code,
  `rt.set_state(node, DISABLED, true)`
  and `rt.set_state(node, SELECTED, true)` flip a state at once and
  `rt.has(node, SELECTED)` reads one. A write of the file's word does the
  same: `rt.set_prop(node, prop::DISABLED, true)` sets the disabled
  state, and `prop::SELECTED` the selected one.
- **`disabled` cascades** (D133 — the WPF IsEnabled law): effective = own
  OR any ancestor's own, no opt-out; re-enabling the ancestor restores each
  descendant's OWN flag, and `when disabled` fires on the effective value,
  so gray-out styling flows with it. The only state that flows down
  (`focus_within` and `hovered` look up: every ancestor of the focused or
  hovered box holds them too). Code: `rt.set_state` on
  the group root; `rt.disabled(&page, node)` asks for the effective value.
- `hovered` answers a **real mouse only** — a finger isn't a pointer. The
  host feeds hover from a mouse (`Input::hover`) and never from a finger,
  so no look is stranded where a finger lifted (drag-scroll a list and no
  row stays lit). Hover styles are safe to author as
  pointer-device niceties — phones simply never show them. **Hover follows
  capture**: a mouse press pins the hovered look through a mid-drag slip
  off the control; the release re-checks the pointer and settles it.
- `focused` is **visible-focus** (D129, semantics unchanged by the D181
  respelling) — focused AND an indicator is
  warranted: focus arrived by keyboard, or a key was pressed while
  focused. A tap/click moves focus **without showing it**, and a later
  pointer press turns the indicator off. Text fields are the caret
  exception — a clicked `Input` always indicates. There is no raw-focus
  spelling; code asks `Input::focused()` which node holds focus. Buttons
  ship a default `when focused` response, a ring (key-driven only);
  authoring `when focused` replaces it — same replacement doctrine
  as the `ListItem` defaults.
- `focus_within` (D129) holds while the focus is on the node **or anywhere
  inside it** (CSS `:focus_within`, WPF `IsKeyboardFocusWithin`) — the
  container highlight for keyboard UIs: the settings row lights
  while its inner slider is focused, the active pane brightens its border.
  Visible-focus flavored like `focused` (and the one non-participle
  spelling: it names a relation, not a condition of the node).
- `when` props layer over the base look and restore when the state ends.
  Merge order: in the base look a node prop wins over the style's; the
  responses sit over the base look, and for one state and property a node
  `when` wins over the style's (between two styles, the one worn later on
  the node's line). A plain prop on the node never switches a
  style's response
  off; opt a node out by writing the same state on it (`when held opacity=1`
  over a style's `when held opacity=0.5`). Priority when several states hold:
  arrangements < focus_within < focused < hovered < leaf < opened <
  selected < held < disabled.
- Friendly response props: `opacity`, `background`, `font_color`; a node's
  own look words (a `Rectangle`'s or `Circle`'s `color`, a `Gradient`'s
  `stop_1_color`) work too. Floats and colors tween; bools/enums apply
  instantly. A `background` or `font_color` response on a control that
  never declared one of its own starts from the control's default look and
  hands the channel back to it when the state ends.
- **Motion words are responses too**: `when held scale=0.95` holds the
  scale while the press is held and hands it back on release, timed by the same
  `transition` rules as every other response — the WP press-squish in one
  line. `scale=` is uniform, pops from the center, and scales the whole
  picture — glyphs, corner radii and borders shrink with the box, and the
  layout around it never moves; `scale.x=`/`scale.y=`
  take one axis, `translate.x=`/`translate.y=` are epx offsets, `rotate=` is
  degrees. One writer per property: a
  transition `anim=` in the same scope that drives a property a `when` also
  holds is a build error — pick the held value or the choreography, not
  both. (A motion word on the node's own line is its resting transform:
  `scale=0.5` draws the node at half size about its center and the layout
  keeps the full box; a `when` overrides it. Size a look that never
  changes with `width`/`height`, or with `zoom=` when all in the box is to
  be larger and have room.)
- **Child targets**: a dotted key whose head is a NODE NAME drives that node
  instead of the styled control — `when held flash.visibility=visible` shows
  a named child while held (the WPF template-part pattern). Names resolve
  widget-local first, so a widget used six times flips each instance's own
  `flash`. The friendly vocabulary applies to the target (`flash.opacity=1`);
  values are whatever the target's property takes — numbers (epx-aware),
  booleans, colors and words such as `visible`. A control property of the
  same name wins over a node name; an unknown name is a build error (G0060).
- A style may also respond to a **declared arrangement** — `when expanded
  visibility=visible` inside a style follows the *view's* flip on every wearer,
  with the view's transition timing (one flip, one feel).

### Arrangements

```gogo partial
arrangement expanded            // declares one configuration of the view
arrangement fullscreen          // (base is predeclared: the declarations)

transition duration=0.3, easing=cubic_out   // how every flip feels

when expanded {                 // the pose, in one place — dots descend
    bar.margin_bottom = 0       // from the view root
    bar.height = 90
    scrim.opacity = 0.5
}
```

An `arrangement` declares one configuration of the view's **exclusive set**
(drawer open/closed, toolbar expanded/collapsed) — its enum. `base` is
predeclared and needs no `when`: it IS the declarations. Flip from code with
`rt.go(Arrangement::Expanded)` (the page's generated enum; `rt.go_id` on a
page compiled while the program runs) or declaratively with
`on:activate=go(expanded)` — and a disclosure button (expand on press,
collapse on the next) is `on:activate=toggle(expanded)`: it goes home when
its arrangement is active, to the arrangement from anywhere else. Style the
button itself through the arrangement
(`when expanded { moreButton.rotate = 180 }`) rather than button toggle
MODE — `toggle=true` plus `toggle(expanded)` is two separate on/off states
that drift apart. (The Godot addon warned about the pair; the Rust
compiler builds it without a word.)

**"Pose"** in these docs is defined shorthand, not a keyword: the set of
values one `when` condition holds — an arrangement's, a screen class's, or
a composed pair's. Wherever a rule says "pose", it applies to all three
condition kinds alike; rules that differ between them name the kind.

For a pose that GROWS the layout — a panel sliding open to include more
content — give the appearing node `reveal_y=0` and let the pose reveal it
(`when expanded { hello.reveal_y = 1 }`): the space fraction is a float, so
the flip slides smoothly under the transition rule, siblings and the border
reflowing with it (see the `reveal_*` props row and the COOKBOOK
smooth-slide recipe).

- Responses are top-level `when <name>` blocks: dotted `node.prop=value`
  pairs. **Placement keys** (the margin and padding sides, `width`,
  `height`, `size`, the floors `min_width`, `min_height`, `min_size`, the
  caps `max_width`, `max_height`, and `halign`/`valign`) overlay the
  target's placement and compile per arrangement at build time;
  everything else goes through the normal state machinery.
- The flip tweens edge offsets and style props with the matching
  `transition` rule.
- **A standing pose**: the ACTIVE arrangement's pose holds across rotation
  and hot reload — no two-writers, no teleporting panels after a rotation.
  Hot reload keeps the active arrangement (it's user state, like slider
  values).
- **A posed size behaves exactly as if declared** (D249), for as long as
  the block applies — including the minimum the box reports, so a pose CAN
  shrink a node below its declared size. Composition matches declarations:
  a posed `width` still loses to a declared `min_width` floor (the floor
  clamps every posed value — WPF's MinWidth-over-Width order), a posed
  `min_width`/`min_height` replaces the declared floor, and content still
  sets a button's non-exact axis above any floor. On a timed flip the
  box glides to its new size, and a parent that hugs it follows the glide,
  both ways.
- Reserved names: `base`, `any`, the built-in state names.
  Arrangements rank below every built-in state when both touch a
  property.

### Arrangements inside a widget

A page's `arrangement` is one for the whole page. Put a switch with two
poses on a page twice, write its poses as the page's arrangements, and a
tap on one switch flips both. So a `widget` declares
arrangements of its own, beside its body, and each instance is in one of
them:

```gogo
widget OptionSwitch {
    arrangement first
    arrangement second

    transition first -> second duration=0.5, easing=cubic_out
    transition second -> first duration=0.5, easing=cubic_out

    when first { other.margin_top = -60 }
    when second { one.margin_top = 60 }

    Layers box width=60, height=60 {
        Button other 60x60, halign=left, valign=top, overlay=true,
            text="2", on:activate=go(second)
        Button one 60x60, halign=left, valign=top, overlay=true,
            text="1", on:activate=go(first)
    }
}

View page {
    Row switches halign=center, valign=center, spacing=20 {
        OptionSwitch restoreSwitch
        OptionSwitch adjustSwitch
    }
}
```

A tap on `restoreSwitch` moves its two tiles and leaves `adjustSwitch`
where it is.

- **`base`** is an instance with no arrangement on: the body as written.
- **A name the widget declares is the widget's own in its body.** In a
  `when`, a `transition`, a `go(…)` or a `toggle(…)` written in the
  widget's body, `first` is `OptionSwitch`'s arrangement, whatever the
  page declares. A name the widget does not declare is the page's, as
  in any node. A `when <name> { … }` block beside the body names the
  body's nodes (`one.margin_top = 60`); inside a node it sets that
  node's own words. `when <name> screen.<class>` composes as on a page.
- **The page's own lines cannot name a widget's arrangement.** That is
  a build error which says whose the name is. The instance's own line,
  the blocks under it and what the page puts into a slot are the page's
  lines: `OptionSwitch s on:press=go(expanded)` flips the page.
- **The instance's line says where it starts**: `OptionSwitch
  adjustSwitch arrangement=second` shows `adjustSwitch` in `second` from
  the page's first frame, with no motion. The name is one the widget
  declares, or `base` (G5015). Code and taps move the instance from
  there. A row a `repeat` makes starts where its template's line starts
  it; a hot reload moves an instance still at its start to the edited
  line's start, and keeps one that code or a tap moved.
- **Timing.** A `transition` beside the body times the flips of one
  instance; a node of the body times its own share with an exact pair
  (`duration=0`: that node jumps). The boxes of the instance glide to
  their new places. A box outside the instance that the flip moves
  jumps.
- **In a `repeat` row** each row is in an arrangement of its own.

From code, a build writes one `enum` per widget that declares
arrangements, and the calls name the instance:

```rust
rt.go_in(&NAMES.restore_switch, OptionSwitchArrangement::Second);
rt.toggle_in(&NAMES.adjust_switch, OptionSwitchArrangement::First);
// `Base`: in neither arrangement, the body as its file writes it.
let is_adjust_as_written: bool = rt.arrangement_in(&NAMES.adjust_switch) == OptionSwitchArrangement::Base;
```

`OptionSwitchArrangement` belongs to `OptionSwitchNames`: handing it to
another widget's instance, or to `rt.go` (the page's own), does not
compile. `rt.go_in_instant` flips with no motion. On a page compiled
while the program runs, `page.widget_arrangement(root, "second")` finds
the arrangement by its name and `rt.go_in_id(root, …)` sets it.

**When a flip has landed.** Code that waits for a flip to end (labels
hidden once a bar has closed) writes `on:arrangement_settled=` on the
root line of the widget's body:

```gogo
widget Drawer {
    code crate::drawer::Drawer
    signal closed
    arrangement open
    transition duration=0.2
    when open { strip.height = 80 }

    Column drawerRoot on:arrangement_settled=PoseSettled {
        Button flip text="Drawer", width=120, height=40, on:activate=FlipTapped
        Panel strip width=120, height=20, background=#404040 {
            Label note text="Inside", visibility=gone
        }
    }
}

View page {
    Drawer drawer on:closed=DrawerClosed
}
```

- gogo calls the widget's code in the frame the last box of that
  instance comes to rest, with the arrangement landed in
  (`DrawerHandler::PoseSettled(DrawerArrangement::Base)`). What the code
  writes then is laid out in that frame.
- The page hears a signal the widget raises (`on:closed=`), never the
  widget's arrangement: the word on the line that places a widget is
  G5005.
- A widget with no code raises a signal straight out
  (`on:arrangement_settled=emit(landed)`); it carries no value. `play`,
  `go` and `toggle` work there too.
- On a page's root line the event is for the page's own arrangement,
  and the handler carries the page's `Arrangement`. A page's flip has
  landed when nothing on the page moves.
- A flip with no motion lands in the frame it was asked. A flip to the
  arrangement already in force is no flip. An instance flipped again
  before it landed is told once, where it ended.
- On a line that is no root, or where no arrangement is declared, the
  word is G0087.

### Screen classes and orientation (`when screen.*`)

```gogo partial
when screen.landscapeSmall {
    middlePanel.width = 280
    middlePanel.margin_left = 0
    hintLabel.opacity = 0.5
}
when screen.landscape {          // the ORIENTATION axis (D265)
    bodyStack.visibility = gone
    wideRow.visibility = visible
}
```

Two more independent pose axes, both named by the host app — never by
user actions (`Runtime::set_screen`, whenever the screen changes size).
The size CLASS says how much room there is; the ORIENTATION says which
way it runs (landscape = wider than tall). Both vocabularies are closed: classes
`screen.portraitSmall` / `screen.portraitMedium` / `screen.portraitLarge`
/ `screen.landscapeSmall` / `screen.lotsOfSpace`; orientations
`screen.portrait` / `screen.landscape` (an unknown name refuses at build,
listing both). No declaration line — they exist whether or not a file
poses for them; with nothing set (or none posed) the declarations stand.
Key the axis the design actually means: "is it sideways?" is the
orientation — enumerating the landscape-ish classes instead silently
catches big PORTRAIT tablets, because `lotsOfSpace` covers both shapes.

- **One vocabulary per target (G3005)** — a class and an orientation hold
  at the same time, so one style prop, one node's placement, or one seat
  move posed from BOTH would be decided by a rank the file never states:
  build error. Say the intersection as one condition instead —
  `when screen.landscape screen.lotsOfSpace { ... }` (orientation first,
  class second). Arrangements are exempt (a user pose, not a screen
  fact) and keep the ladder below.
- **Composes with arrangements** — the axes are independent (a dialog can
  hold its expanded pose on a rotated screen). Where BOTH re-pin the same
  node, each contested key goes to the block written LATER in the file
  (an arrangement `when` and a screen `when` rank equal — one condition
  each) and the other pose keeps the rest; leaving the arrangement lands
  back on the screen pose, not on base. Ranking for style props: base <
  single poses (arrangement / screen class / orientation, later line wins)
  < composed pairs (below) < built-in states.
- **Composed blocks** — three shapes, each a view-level block holding only
  while BOTH its conditions do, for poses neither axis owns alone:
  `when <arrangement> screen.<class> { ... }` and
  `when <arrangement> screen.<orientation> { ... }` (arrangement first),
  and `when screen.<orientation> screen.<class> { ... }`: `when
  largeColor screen.landscapeSmall { recentPanel.margin_left = 300 }`
  lays the panel out that way only when the dialog's largeColor
  arrangement is open ON that screen. One rule for every contested key:
  more conditions win (a pair beats either half), equal count → the later
  line in the file wins (two active pairs settle by file order). Either
  half dropping releases the block (back to whichever single-axis pose
  still holds).
- **A placement word means in a pose what it means on a line**:
  `fill(2)`, `hug`, `max_width = fill`, `min_size = 200x100`, a theme's
  `$number` and `safe` are read the same way in a view-level `when`, from
  code and on a node's line. The later word is the whole answer for its
  side: `bar.margin_bottom = 0`, over a line that says
  `margin_bottom=safe`, puts `bar` on the screen's edge with no inset.
- **A seat written from code is checked like a file's**:
  `rt.set_prop_raw(node, PropKey::SeatOf, Value::VIdent(name))` moves `node`
  into the seat called `name` (`home` = back where its line put it). A
  name that is no declared seat, or a seat inside `node`, stops a debug
  build with a message; a release build leaves `node` at home.
- **Any pose may re-anchor and re-seat**: alignment keys and seat moves
  are legal in every view-level `when` — screen whens and arrangement
  whens (plain or composed) alike. A screen flip lands at once. Under an
  arrangement a `transition` rule times, the box glides from where it sat
  to where the new alignment or seat puts it. (The Godot addon refused
  the timed form at build, G3003/G3004; the Rust crate glides it.)
- **Seat moves** — the one response that REPARENTS: `seat sideSeat`
  declares an empty socket in the tree (lowercase like `slot`/`gap` —
  sockets, not painted controls), and `x.seat = sideSeat` in a `when`
  moves the declared node into it. The seat hugs to zero alone and
  to the occupant's minimum when occupied — a `width=fill` or exact-width
  occupant measures wrap-text ORDINARY on both axes (wrapped; fill asks
  the socket for size, a number IS the box, and a posed width counts as
  exact while its block applies), a hug occupant UNWRAPPED like every hug
  axis (D254). A hug occupant whose single-line wrap-text is wider than
  the window can never fit any pane (the width-feedback trap); the fix is
  `width=fill` on the occupant.
  Dropping every condition
  returns the node to its declared home, parent and position, and
  `x.seat = home` says the same thing AS a move — for the more specific
  block that wants the node back where a less specific one seated it
  (`home` is reserved; declaring `seat home` is a build error). Contested
  seats follow the rule above: more conditions win, equal count → the
  later line in the file. A seat and a resting home may sit under any
  parent, a container or a free one (`Layers`, the `View`). One occupant
  per seat is checked per condition: two occupants claiming one seat in
  the same condition refuse (G1016); claims under different conditions
  are accepted (two arrangements never hold together; an arrangement
  claim and a screen claim can, and then the rule above picks the one
  occupant — the other stays at its declared home);
  a bare class claim and a bare orientation claim on one occupant refuse
  outright (G3005). Full rules on the seat card.
- **Flips are instant** by design — a rotation is the OS snapping the
  window, and a tween here would show panels sliding to their landscape
  seats after the screen already turned. `transition` rules don't apply
  (a rule that names a class or an orientation as an endpoint is a build
  error, G0034).
- Placement keys are the arrangement set (above), `halign`/`valign`
  among them — a posed alignment key replaces the declared alignment
  word and nothing else: the declared margins and size stay unless the
  pose writes them too (`middlePanel.halign=left,
  middlePanel.width=280, middlePanel.margin_left=60` flips a
  stretch-with-margins panel into a left-docked one). An arrangement pose
  takes the alignment keys too — see the bullet above. Everything else
  goes through the state machinery. Container rule: a pose may RESIZE a
  Container-seated child (numeric `width`/`height`/`min_width`/
  `min_height` behave exactly as if declared while the condition applies,
  and a posed `width`/`height` makes a fill child stop taking the
  leftover; instant, nothing to tween) and re-align it across its parent
  (`halign` in a Column, `valign` in a Row), but never move it with a
  margin — a posed margin on a container child is a build error (G1014).
- The active class holds across hot reload.
- A style or a node block may answer the screen too: `when
  screen.landscape opacity=0.5` inside a style restyles every wearer while
  the screen is landscape.

### Transitions

How changes between standing truths feel — a directive line, never a block:

```gogo partial
transition duration=0.3, easing=cubic_out            // the default: any -> any
transition base -> expanded duration=0.25, easing=cubic_out
transition expanded -> base duration=0.2,  easing=cubic_in
transition any -> settings duration=0.25             // one-sided wildcard
```

- Payload: `duration=`, `easing=` (+ params), `anim=<name>` (choreography
  played with the flip; the state ending cancels it and puts the
  displaced properties back at once).
- **Specificity, most specific wins**: exact pair → entering one-sided
  (`any -> X`) → leaving one-sided (`X -> any`) → bare default. The same
  endpoints declared twice in one scope is a build error, not a silent
  pick. Going home (`X -> base`) with no rule of its own **mirrors the rule
  that brought you out** (timing only, never its anim). Untimed = snap.
- **At node scope** (inside a style/node block) the endpoints are built-in
  states, one side at a time (`transition any -> held
  duration=0.05` enters, `transition held -> any duration=0.2` leaves) —
  built-ins stack, so exact pairs between two of them have no single flip to
  time (G0034). `base` may stand for the rest side
  (`transition base -> held`), and a rule with no endpoints
  (`transition duration=0.15`) times every state change of that node.
- **A node's share of a pose flip** (2026-08-16): a node block may carry an
  exact POSE pair (`base` counts as a pose) — it times THAT node's tween in
  the flip, overriding the view-level rule; `duration=0` snaps the node to
  its new seat while the rest glides. Timing only — `anim=` and one-sided
  arrangement rules stay at the view's top level.

  ```gogo partial
  Rectangle plate 60x120 {
      transition option2 -> option1 duration=0.6, easing=cubic_out
      transition option1 -> option2 duration=0.4, easing=cubic_out
  }
  ```
- **A rule alone subscribes its endpoint state** (D182): a press pulse needs
  no standing `when held` response —

  ```gogo
  anim nudge { self.scale to=0.95, duration=0.1, autoreverse=true }
  Button saveButton text="Save" {
      transition any -> held anim=nudge
  }
  ```

  The enter plays the anim, the exit reverts what it displaced. Endpoints
  carry the same availability gate as `when` (`held` needs a press surface).
- Re-entering cancels the opposite tween and starts from current values.
- **A property's own timing** (2026-09-27): name `node.prop` targets
  instead of an arrow, at the top level —

  ```gogo partial
  transition commandBar.{margin_left, margin_top, opacity} duration=0.4, easing=expo_in_out
  transition underline.margin_left duration=0.4, easing=expo_in_out
  ```

  Any change of the property's value slides there from what shows: a code
  write (`Runtime::set_prop`), a `when` response, a pose. A change
  mid-slide turns around from where the slide is. `.{a, b}` names several
  properties of one node; `margin` / `padding` = the four edges; a comma
  lists more targets. Lands at once instead: the first value, a node that
  doesn't show, `Runtime::set_prop_instant` (a `set_prop` right after it
  slides from that value), and a `go_instant` flip's own `when` values.
  `visibility` never slides — fade `opacity` (G3007). One timing per
  property: a second rule for it, or a timed `A -> B` over a `when` that
  sets it, is a build error naming both lines (G3008).

## Animations

One model (D136): *an anim is a CHAIN of steps, and every step says when it
runs.* A step is a property line, a `group { }`, a `play <anim>`, an
`each ... { }` or a `delay=` pause; every step after the first carries a
connective — `and` (runs WITH the previous step) or `then` (runs after it
and everything `and`-joined to it) — or an `after=<group>` reference
instead. Sequencing is always written, never defaulted.

```gogo partial
anim disappear duration_each=0.25, easing=cubic_in { // header defaults:
    brushPanel.translate.x to=-60                    // duration_each= is EACH
    and brushPanel.opacity to=0, duration=0.4        // step's default; a
}                                                    // line's own wins

anim openMenu {                                  // groups share timing and
    group dim { backdrop.opacity to=0.6, duration=0.15 }   // carry the name
    then group drop duration_each=0.25 {         // after= references
        menu.translate.y from=-40, to=0, easing=back_out
        and menu.opacity from=0, to=1
    }
}

anim appear duration_each=0.2 {                  // each: who / when / what
    each .MenuButton stagger_by=0.1 {            // every wearer, file order
        translate.y from=40, to=0, easing=back_out
        and opacity from=0, to=1
        then scale.x to=1.05, duration=0.08, autoreverse=true
    }
}
```

- **Property lines** are `target.property[.component]` paths — the target
  is a named node (or `self` inside widget/style scope); components are
  `.x`/`.y` (on `translate` and `scale`) or `.a` (a color's alpha; a
  color has no `.r`/`.g`/`.b` lane). Step words on a line:
  `duration=`, `easing=`, `autoreverse=`, and the signed `offset=` shift.
  Inside an `each`, lines are bare (the each names the target; prefixing
  them there is an error).
- **Prop lanes**: any word a `transition` rule can move is
  an anim target — `b.background to=#FF3B30FF`, `card.corner_radius
  from=4, to=12`, `card.width to=200`, `g.stop_1_color.a to=0.42` (the
  live stop family included). `.a` on any color word moves alpha alone;
  the hue keeps
  following its ladder, so a `when` can restyle the color mid-fade. One
  ownership law with the motion channels: a playing anim owns its lane —
  `when`/code writes yield, a `transition` on an owned lane spawns no
  tween, a newer player takes over, `stop` restores, a finished anim
  holds its end pose. `key` children stay numeric — a color lane spells
  its segments as chained `then` steps. Colors mix under gogo's ONE
  mixing law: premultiplied Oklab — gradient stops, `transition` tweens
  and anim lanes all mix through the same code, so a fade to transparent
  never darkens and cross-hue midpoints never go muddy.
- **The connective law**: the first step stands alone; a second step with
  no connective is an error. `and` shares the previous step's start;
  `then` waits for every end in the previous `and`-cluster (autoreverse's
  way back included). A step carrying `after=<group>` takes NO connective —
  one placement per step, and the reference is it.
- **`group [name] duration_each=, easing=, autoreverse=, offset=, after=`**
  distributes step words to its own chain — a line resolves each word from
  the NEAREST enclosing scope that sets it (groups at any depth, then the
  anim header) — and carries the name `after=` references. Names are
  opt-in: only referenced groups need one.
- **The anim header** carries playback (`repeat=forever`, `speed=`) and the
  same distributing defaults, honestly named: `duration_each=` is per-step
  by NAME (a `then`-chain can't make it read as the anim's total), plus
  `easing=` and `autoreverse=`. Plain `duration=` on any header refuses,
  teaching `duration_each=`.
- **`anim <name> for=<Image>`** plays the motion in the Image's picture:
  an SVG's CSS `@keyframes` or its own animation elements
  ([assets.md](assets.md#an-svg-that-moves)). No body; the header takes
  `repeat=forever` and `speed=` alone (G4005).

  For a picture that moves for as long as it shows, write
  `is_playing=true` on the Image instead.

  ```gogo
  anim think for=spark
  View page {
      Image spark 48x48, source="res://assets/spark.svg", color=#D97757, on:show=play(think)
  }
  ```

  - It plays as long as the file says: to its last animation's end, or
    until stopped when one is `infinite`. `repeat=forever` starts a
    picture that ends again.
- **`<image>.part.<id>.<word>`** in an anim moves one element of the
  Image's SVG: the one with that `id`. The words are `opacity`,
  `rotate` (degrees), `scale`, `scale.x`, `scale.y`, `translate.x` and
  `translate.y` (in the SVG's own units), and each takes what a line of
  an anim takes: `from=`, `to=`, `duration=`, `easing=`, keys.

  ```gogo
  anim wave {
      spark.part.rays.rotate from=0, to=90, duration=0.6, easing=cubic_out
      and spark.part.core.opacity to=0.4, duration=0.6
  }
  View page {
      Button turn on:activate=play(wave) {
          Image spark 48x48, source="res://assets/spark.svg"
      }
  }
  ```

  - A part turns and grows about its own middle, or about the point its
    `transform-origin` writes in the SVG.
  - Where the SVG's own animation moves the same part, the page's
    `rotate`, `scale` and `translate` take the place of that move, and
    the page's `opacity` of that fade. A page that gives a part only an
    `opacity` leaves its move to the file.
  - The same words go on the Image's line (`part.core.opacity=0.5`) and
    in a `when`.
  - An `id` that is no plain word goes in quotes, as the SVG writes it:
    `spark.part."left-eye".rotate`, `part."Vector 1".opacity=0.5`.
  - The build warns of an `id` the file does not have (G4008).
  - Not played, or stopped with `restore`, the picture shows at rest: as
    the SVG draws with no animation.
  - Another `source=` on the Image while it plays starts that picture
    from its beginning. A picture with no motion ends the play at once
    (`take_finished` names the anim).
  - While the Image is not visible, the clock stands and no frame is
    asked for.
  - It can't be a `play` step of another anim.
  - From code, `prop::PICTURE_TIME` shows one moment:
    `rt.set_prop(spark, prop::PICTURE_TIME, Seconds(1.5))`; cleared, the
    picture is at rest again. A playing anim writes over it.
- **`after=<group>`** goes on a `group` line only (on a property line it
  is a build error, G0062) and starts that group when the named group's
  chain completes —
  the escape hatch for dependencies that CROSS the flow. Names are
  anim-flat: forward references are legal, wrappers are reachable-into;
  unknown names and cycles refuse at build. `offset=` shifts any placed
  start (negative overlaps the anchor's tail; the final start clamps at 0).
- **`delay=N`** is a PAUSE — its own step in the chain, always positive
  (starting a step early is `offset=`, signed). The old delay ATTRIBUTE is
  retired.
- **`play <anim>`** runs another anim as one step, inlined at bake — its
  `speed=` folds in, its internal names stay private, and a
  `repeat=forever` anim never completes so it can't be a step.
- **`each <node|.Style> [stagger_by=N]`** is a step whose chain every
  wearer copies (file order: a wearer before the wearers inside it),
  shifted by `stagger_by`. With `stagger_by` >
  0 its length only exists at play time — nothing may sequence after it
  (`and` beside it is fine: that shares its start).
- **The capture rule**: `to=` alone starts from the LIVE value when the
  step begins (WPF "To" animations — perfect for interruptible fades).
  Adding `from=` pins the start. On the first step that moves a
  property the pin **holds from play start**, so staggered entrances
  never flash their base; on a later step it is where that step starts
  (a blink is two steps with the same `from=`). Two from-pinned steps on
  one property that run at the same time = build error.
- **`from=current`** pins the live value read at PLAY start — the open
  start made spellable, and HELD through a delay window (an open start
  would flash the base there). `from=`-only. Pose-flip motion doesn't ride
  this: arrangement flips glide via `transition` pair rules (per-node
  timing included), which retarget from live values by construction.
- **Handoff on play (WPF Begin)**: a new play OWNS the properties it
  animates — in-flight players stop writing them (their clocks and other
  tracks run on) and hand over their restore base, so `stop` after a
  re-play chain restores the true pre-anim value. A FINISHED player's held
  end pose is a standing value; a new play just captures it.
- Key lines: `t=` (seconds), `v=`, `easing=` (into this key; default linear),
  `jump=true`. Same `t` twice = discontinuity. A keyframed line's duration
  **is** its last key's `t`.
- Numbers on length properties are epx; values may be colors.

### Motion — layout is declared, motion is transformed

The motion words move a **visual-only channel** — layout never budges, containers
can't stomp it, and hover/press state survives. The vocabulary:

| Word | Notes |
|------|-------|
| `translate.x` / `translate.y` | epx |
| `scale` (uniform) / `scale.x`/`.y` | about the box's center unless `pivot=` says otherwise — the WP "pop from the center" |
| `rotate` | degrees, about the same point. A box that clips (a Scroll, a List, `clip_contents=true`) turns its clip with it: its content is cut along the turned sides, and takes touches inside them. This holds for a clipping box inside a turned box too |
| `opacity` | the one dual citizen — also a static style prop |

Two things write this channel: anim steps (transient flourishes) and `when`
responses (standing values held while a state holds). A `when` that holds
a property and a `transition … anim=` of the same scope whose anim drives
it are a build error (G4003); an anim that code plays over a standing
`when` value wins while it plays. Hits follow the motion:
a moved, scaled or rotated box takes touches where it is drawn, and so
does everything inside it. A button there fires on a lift where it is
drawn, and a finger that slides off it as drawn lets go. Because
motion works on any node — container children included — never
restructure a tree to animate it.

**A size, a margin or a padding moves the box itself.** An anim line on
`width`, `height`, `min_width`, `min_height`, a `margin_*` or a
`padding_*` (`card.width to=200`) changes the box, as `transition
card.width` does, so the box and what is around it are laid out again on
every frame of the play. Where only the picture has to move, a motion
word (`scale`, `translate.x/.y`) does it with no new layout (`reveal_x/_y`
changes the room the box takes, so it is laid out again as it moves):
transient pulse → `scale.x`/`scale.y`; changing and staying →
`arrangement` + `when` + `transition`. A side written `fill` or `hug`
starts from the size the box has. Engine words (`position`, `offset_*`,
`rotation`) are not gogo words and are refused (G0063). A finished anim
holds its end pose, so an anim meant as a pulse is written to end where
it began.

### Easing

WPF-compatible math. Names take
an optional `_in` / `_out` / `_in_out` suffix; a bare base name means
ease-out. Parameters are written as sibling props next to `easing=`:

| Base | Parameters (default) |
|------|----------------------|
| `linear`, `sine`, `quad`, `cubic`, `quart`, `quint`, `circle` | — |
| `expo` | `exponent` (7; WPF's `ExponentialEase` is `exponent=2`) |
| `power` | `power` (2) |
| `back` | `amplitude` (1) |
| `bounce` | `bounces` (3), `bounciness` (2) |
| `elastic` | `oscillations` (3), `springiness` (3) |
| `spring` | `bounce` (0.45; from 0.05 to 0.95) |

```gogo partial
line.scale.y to=1.5, duration=0.5, easing=bounce_out, bounces=1, bounciness=3
```

A curve of your own is `bezier(x1, y1, x2, y2)`: the curve CSS writes
`cubic-bezier(…)`, with its four numbers inside the word. `x1` and `x2`
are from 0 to 1. It takes no suffix and no parameter words.

```gogo partial
line.scale.y to=1.5, duration=0.5, easing=bezier(0.3, 1.6, 0.6, 1)
```

### Playing

On a page compiled while the program runs, an anim is found by its name
(`host.rt` is the page's `Runtime`):

```rust
    // An anim's id on a page compiled while the program runs.
    let appear: StrId = host.page.intern_lookup("appear");
    host.rt.play_id(&host.page, appear, Finish::Nothing); // restarts if already running
    assert!(host.rt.is_playing_id(appear));
    host.frame(0.5); // the anim lasts 0.3 s
    assert!(!host.rt.is_playing_id(appear));
    assert!(host.rt.take_finished().contains(&appear)); // the finished anims, once each

    host.rt.play_id(&host.page, appear, Finish::Nothing);
    host.rt.stop_id(appear, true); // true: every property goes back to what stands without the anim
    assert!(!host.rt.is_playing_id(appear));
```

A build generates an `enum Anim` per page, and the calls are then
`rt.play(&page, Anim::Appear, Finish::Nothing)`, `rt.stop(Anim::Appear,
true)` and `rt.is_playing(Anim::Appear)`: a misspelled anim does not
compile.

**An anim of a widget** — an `anim` written beside the body of a
`widget` is copied for every instance, and `play(x)` in the
body plays the copy of the instance the node is in:

```gogo
widget Lamp {
    anim dim { bulb.opacity from=1, to=0, duration=0.3 }
    Button box width=40, height=40, background=#00000000,
        on:activate=play(dim) {
        Rectangle bulb width=40, height=40, color=#FFFFFFFF
    }
}
View page {
    Row lamps spacing=8 { Lamp hallLamp; Lamp deskLamp }
}
```

A tap on `hallLamp` dims its bulb and leaves the bulb of `deskLamp` as
it was. From code, a build writes one `enum` per widget that declares
anims, and the calls name the instance:

```rust
rt.play_in(&page, &NAMES.hall_lamp, LampAnim::Dim, Finish::Nothing);
if rt.is_playing_in(&page, &NAMES.desk_lamp, LampAnim::Dim) {
    rt.stop_in(&page, &NAMES.desk_lamp, LampAnim::Dim, true);
}
```

`LampAnim` belongs to `LampNames`: handing it to another widget's
instance, or to `rt.play` (the page's own anims), does not compile.
`page.anim_in(&NAMES.hall_lamp, LampAnim::Dim)` is the name
`rt.take_finished` hands out for that copy. On a page compiled while the
program runs, the copy is found by its name:
`page.intern_lookup("hallLamp/dim")`.

**What `stop` puts back** — every property the anim wrote returns to what
the file says without the anim: the declared value; the `when` value
holding at the time; or a FINISHED anim's end pose the play started from
(a standing value the author chose — it stays). A stopped anim is not in
the list `take_finished` hands out. Example:

```gogo
anim pulse repeat=forever {
    dot.scale from=1, to=1.2, duration=0.4, autoreverse=true
}
anim vanish {
    dot.opacity to=0, duration=0.2
}
style DotLook {
    when held dot.scale=0.9
}
Button dotButton .DotLook width=40, height=40 {
    Circle dot width=24, height=24, color=accent, halign=center, valign=center
}
```

- Play `pulse`, then stop it: `dot.scale` is 1, the declared value.
- The same with `dotButton` held: `dot.scale` is 0.9, because the `when
  held` value is what the file says now.
- Play `vanish` to its end: `dot.opacity` is 0, and stays 0. Play it again
  and stop it: still 0 — the replay started from the held end pose, not
  from 1.

`stop` reads the file's answer at stop time, so a `when` that flipped
while the anim ran counts too.

## Translations

Any string a control DISPLAYS can carry a translation term:

```gogo
Label tip text="new stroke"/newStroke, font_size=15
```

- **The literal is the English source text** — the design-time value, the
  fallback for any locale that lacks the key, and the string translators
  translate. Your `.gogo` files ARE the English table; no separate English
  strings file exists to drift out of date.
- **The key indexes the language table the host program hands the page**:
  `Locale::build(KEYS, pairs)` makes one language from (key, text) pairs,
  and `Runtime::set_locale(Some(locale))` shows it — every keyed string on
  the page is measured and drawn in that language at the next frame.
  `set_locale(None)` returns to the literals. A key the language lacks
  shows its English.

  ```rust
      // One language: (key, translated text). A key the list leaves out
      // shows its English.
      let title_key: KeyId = keys.get("appTitle").expect("the page names /appTitle");
      let german: Locale = Locale::build(MENU_KEYS, &[(title_key, "Malen")]);
      host.rt.set_locale(Some(Arc::new(german)));
  ```

  (`MENU_KEYS` is the list of every key with its English, in id order; a
  build generates it as `KEYS`, with an `enum Key` whose `from_name` turns
  a translation file's key into its id.)
- **One key, one English string** (error `G8001`): the same key may repeat
  with the SAME literal (shared strings — that's how views share a term),
  but a different literal under an existing key fails the build, pointing at
  both places. Editing a literal in its own file is always legal.
- Keys work wherever the string lands: node props, style props, widget
  params (`Chip label="keep changes"/keepChanges`). They are rejected where
  nothing is displayed — theme `$values`
  (key the literal where it shows), resource paths, `uses` paths.
- **Code-side strings** (toasts, formatted messages):
  `rt.translate("PaintingSaved", "Your painting has been saved")` — same
  key + English-fallback rule as `/key`. Format params stay in your code.
- **A node's text from code**: `Runtime::set_key(node, Key::PaintingSaved)`
  shows another key's text (translated), and `Runtime::set_text` writes a
  literal that is never translated — two writes, two meanings.
- **Text that stays English on purpose**: `"test only"/_` — the
  `_` is no key, so the text is never translated and never counts as a
  key (two `/_` strings may differ; G8001 does not apply). For a whole
  file, write `allow untranslated` as a line at the top (dev pages, a
  release-notes page): the check below skips every string written in that
  file. Each file answers for its own text — a widget's body follows the
  widget's file, an instance line's `caption="…"` the page's.
- **The missing-key check**: a build that ships in several
  languages sets `CompileOptions::require_keys`, and every displayed string
  with no key is an error (`G8002`) naming the file and line. Not checked:
  paths (`res://`), `areas=` rows, and text with no letter in it
  (`"100%"`, `"1/1"`). `allow` takes
  exactly `untranslated`, at the top of a file (`G8003`).

```gogo
allow untranslated              // this whole file stays English

View devPage {
    Label text="probe"                      // fine: the file allows it
}
```

```gogo
View settings {
    Label text="Privacy"/settingsPrivacy    // translated
    Label text="Leon Shaw"/_                // a name: English on purpose
    Label text="100%"                       // no letters: never checked
}
```

## Events and triggers

`on:<event>=` answers a moment. The events are a closed set of bare stems
(D181); any other word after `on:` is build error G0049.

| event | fires | value |
|---|---|---|
| `activate` | the node's OWN trigger gesture completed — Button: a completed tap or Enter/Space; List: tap or Enter/Space on a row; MenuItem: picked, or its `keys=` pressed. Never fires disabled | — (List: the event's node is the row; `Runtime::item_key` gives its key) |
| `double_click` | a second tap or click in a row on the same node: right after its `activate`. Two clicks of the mouse may be as far apart as the system's own setting says (half a second, where it says nothing), a finger's two taps 0.35 seconds. The first one's `activate` is not held back, so the page hears `activate`, `activate`, `double_click`: let the first do what is right for both (show a file), and the double click the rest (keep its tab). On whatever raises `activate` (G0072 on another kind): for a `List` or a `Tree` two clicks on one row, for a `Tabs` or a `Dock` on one tab. A click with Ctrl or Shift that only picks a row counts for none. No key raises it: give the keyboard another way to the same thing | as `activate`: the row's key, the tab |
| `press` / `release` | a finger landed on a press surface, a Slider or the root of a widget with a `behavior` line, and that gesture ended — `release` fires exactly once per `press`, as its last event (after the press's `change`, `activate` and `double_click`), however the gesture ends (lift inside or out, cancel, a Scroll taking it, a second finger giving it to a box with `on:pointer_multi=` around it, the node disabling under the finger) | — |
| `change` | the committed value is now different — once per commit, genuine transitions only | Check/Toggle a bool, Slider a number, Splitter the pane's size, Input the text, a Document that is typed in nothing (the keyboard left it and its text is another: `source_of` has it), `choice` the picked Radio's name; for a List read the keys with `Runtime::selected_keys` |
| `edit` | a live, UNCOMMITTED value moved — Slider and Splitter per drag tick, Input per keystroke that changes the text; a Button, Check or Toggle has no edit | the live value |
| `close` | a tab was asked to close: Ctrl+W for the picked tab of a `Tabs`, a press of the mouse's middle button for the tab under it. On a `Tabs` or a `Tab` (G0072 on another kind). Nothing closes by itself | the tab, as the Tabs' enum: the handler is `Handler::TabClosed(Tab)` |
| `reselect` | the tab that is picked already was pressed, or got Enter or Space, before its `activate`: where a press on another tab raises `change`. The second click of a double click that picked the tab raises none. On a `Tabs` or a `Tab` (G0072 on another kind) | the tab, as the Tabs' enum: the handler is `Handler::TabReselected(Tab)` |
| `reorder` | a tab was dragged to another place in the strip of its `Tabs`. On a `Tabs` with a `repeat` (G0072 on another kind). Nothing has moved yet: the page orders its items | the tab, then its new place among the `repeat`'s tabs (`usize`) |
| `drag_out` | a tab was dragged out of the strip of its `Tabs`, 24 epx or more (4 epx with a mouse where the host moves a window with the pointer), or a row of a `List` or a `Tree` out of its place. On a `Tabs` with a `repeat`, a `List`, a `Tree` or a row of them (G0072 on another kind). It comes once, while the pointer is down, and gogo's drag is over. Nothing has moved yet: the page does what the drag is for | the tab or the row's key, then where the pointer is, in the page's epx (`PointEpx`) |
| `pane_from_outside` | the person let go of a pane of another page over a `Dock`: of the window that pane was dragged out into, or of a row that a page's code drags as a pane (`Host::drag_as_pane`). On a `Dock` (G0072 on another kind). A host raises it. Nothing has moved yet: the page's code takes the panes (`Host::with_page_of_outside_panes`, `PageUi::land_panes_from_outside`) | none: the handler is `Handler::PanesArrived` |
| `open` | a Tree's row opened or closed: a tap or Enter on a row that is no leaf, Right on a closed row, Left on an open one. On a `Tree` or a `TreeItem`; on a `Menu`, as it opens (G0072 on another kind). The rows under it are shown or folded away already | the row's key, then its new side: the handler is `Handler::FolderOpened(ItemKey, bool)`; a Menu's has the row's key alone |
| `autorepeat` | a Button held down that repeats while held (`autorepeat_after_sec=`, `autorepeat_per_sec=`; for a pace that speeds up, `autorepeat_speed_up_sec=`): one event for each repeat that fell due since the frame before. Each wait counts from the time the repeat before it was due, so a frame that comes late sends every repeat it missed, and the count a second is the written one at any frame rate. None comes after the press's `release`, nor once the Button turns disabled, gone or hidden under the finger (by its own line or by a box around it, a toolbar that hides), even a finger held still. Only a Button raises it (G0072); the words are read when the finger lands, so a `when` cannot change them (G2024) | — |
| `show` / `hide` | the node was shown or hidden — takes `play(anim)` | — |
| `pointer` | a press on a box the program's code handles itself, every sample from landing to lift (the node needs `interactive=true`, G0073). The pointer stays with the box until it lifts, wherever it moves. One finger at a time: a second finger on the box does nothing. The mouse's primary button alone, unless the box says `mouse_buttons=any` | the sample: its phase, the place inside the box (epx), the place in the window (epx, `window`; device pixels, `window_px`), the move since the last sample, the finger's id, the tool (finger, mouse, pen, eraser), the buttons down, the pressure, a pen's lean, the time, the keys held |
| `pointer_multi` | the same, for every finger that touches the box: each finger has a press of its own, from its touch to its lift. Once two fingers are down on the box or on nodes inside it, both are the box's: a Button or Slider inside lets go of its finger, as when a Scroll takes a drag (an `on:pointer=` box gets `Cancel`, a Button no `activate`), and the box gets that finger from then on. A node beside the box keeps its finger. For a box whose code tells one finger from two (a drag from a pinch). A node writes `pointer` or `pointer_multi`, never both (G0086) | the same sample; its finger's id says which finger it is, and `started_on_descendant` is true for a finger that started on a node inside the box |
| `hover` | a pointer over such a box with nothing pressed (a mouse with no button down, a pen above the screen), and once more when it is gone from the box. Needs `interactive=true` (G0073) | the same sample, and whether the pointer is over the box or left it (`Over`, `Left`) |
| `wheel` | the mouse wheel turned over such a box. Needs `interactive=true` (G0073). The box takes the turn before a Scroll around it | the place inside the box, the notches (above 0: away from the user), the keys held |
| `zoom` | the person zooms over the box: Ctrl and the wheel, two fingers on a touchpad, or Ctrl+0 for the size as written. The innermost box with the line hears it. Nothing has changed yet: the handler writes the zoom, on this box or on more of them | the zoom to take (`to`), what the person did (`by`: `ZoomBy::Notches(n)`, `ZoomBy::Factor(f)`, `ZoomBy::Reset`), the place inside the box (`at`): `EventKind::Zoom { to, by, at }` |
| `run_activate` | a press lifted on the words of a link in the text of a Label or a Document (`RichText::push_link`, a Markdown link), on the Label or the Document (G0072 on another kind). Pressed as a `Run` is: a finger's reach around the words, a lift on other words takes nothing. After the page's handlers TurboDot opens the link's address, if it is a web page's (`https://`, `http://`) or a mail's (`mailto:`), unless a handler called `event.prevent_default()`; any other address it leaves to a handler (`host.platform.open_url`). Tab goes to each link of a text, of a Document to those in view, and Enter presses it; `rt.focused_link()` says which has the keyboard. A Document that is typed in keeps Tab | the link's id (`LinkId`): the handler is `Handler::Retry(LinkId)` |
| `task_toggle` | a tap or a key flipped the `Check` of a task in the Markdown on a Label or a Document (`- [ ] buy milk`), on the Label or the Document (G0072 on another kind). A tap on the task's words flips it too, as on a checkbox with its words beside it; a link among them keeps its own press, and a drag over them selects and flips nothing. The Check flips at once and sends no `change` of its own. With no `on:task_toggle=` on the Label or the Document, a task's Check and its words take no tap | the task (`TaskToggle`): its place among the text's tasks (`index`), its new side (`is_done`), the byte of its `[` in the Markdown (`at`); `write_into` writes the new side into the text. The handler is `Handler::Ticked(TaskToggle)` |
| `select` | the selection of a Document changed: a click put it somewhere else (a click selects nothing, and still puts it), a drag or a key moved it, or code wrote one (`Runtime::select_places`); on the Document (G0072 on another kind). gogo raises it in the frame that changed it, after the layout found the letters, and what the code writes then is laid out in that frame. The same click again raises none | nothing: code reads where it is (`Runtime::selection_start`, `selected_places`) |
| `arrangement_settled` | a flip of an arrangement has landed: every box that moved for it is at rest. On the root line of a widget's body it is that widget's own arrangement, on a page's root line the page's (a page's flip has landed when nothing on the page moves); on any other line it is G0087. gogo raises it in the frame the flip lands, and what the code writes then is laid out in that frame. A flip with no motion lands in the frame it was asked. A flip to the arrangement already in force is no flip. An instance flipped again before it landed is told once, where it ended | the arrangement landed in, as the enum of the handler's level (`<Widget>Arrangement`, a page's `Arrangement`); a signal raised from it (`emit`) carries nothing |

Per kind: **Slider** — `edit` streams while dragging (`held`),
`change` commits on release; a key step commits directly (`change`
only, no `edit`). **Splitter** — as a Slider. **Input** — `edit` per keystroke that changes the text; `change` on Enter or
focus loss. With `on:key=`, `key` at every Enter (after `change`; Shift
told apart in `mods`) and at Up, Down, Page Up and Page Down, which then
stay in the field (with `unused_keys_to=` they pick rows instead). With
`multiline=true` Enter may start a line: see "An Input of many lines".
**Surface** — with `on:key=`, `key` at every key while it has the keyboard.
**Toggle** — `change` on settle, only if the settled side
differs from the pre-gesture side. **choice** — `change` on the GROUP
(the value is the picked Radio's name; items refuse it). **List** —
`change` on the List when the selection changed, then `activate` on the
row. **Tabs** — `change` when another tab is picked, then `activate` on
the tab; both carry the tab. **Tree** — `change` when the selection
changed, `open` when the row opened or closed, then `activate`: all on
the row, each with the row's key.

Events come from input. A write from code (`Runtime::set_value`,
`set_prop`, `set_selected`) reports nothing: the code that wrote already
knows.

What `on:` takes:

- **A handler name**: `on:activate=HandleOk`. The host program reads it
  off the event (`page.handler_name(&ev)`); a build also generates an `enum Handler` per page with
  one variant per name (`Handler::HandleOk`), so code naming a handler
  the file no longer has does not compile.
- **A change handler carries the value.** The variant a node's own
  `on:change=` or `on:edit=` names holds what the event gives: a Check's,
  a Toggle's or a toggle Button's new side
  (`Toggle mute on:change=MuteChanged` gives `Handler::MuteChanged(bool)`),
  a Slider's or a slider behavior's number, as gogo keeps it
  (`Slider size on:change=SizeChanged` gives `Handler::SizeChanged(f32)`),
  and the size a Splitter gave its pane.
  A text box's change carries none: code reads its text. On a page and in
  a widget with code alike; in a `repeat`'s row, after the row's place.
- **Nothing**: on a page, with no `on:` line for an event, the handler
  it names is the node's own name (`saveButton`). A name is the handler
  of what its control reports, so one tap calls it once:
  - a Button's or a ListItem's name hears its press
    (`Button saveButton` gives `Handler::SaveButton`). The change a tap
    also raises on a Button with `toggle=true` or on a Radio is heard
    only with `on:change=` written (a Radio's on its `choice`).
  - but a Radio is named for its pick (`Radio phone` is `Size::Phone`),
    and its `choice` reports the pick: its name is no handler. Nor is
    the name of a Button that writes `on:change=`. Their press is heard
    only with `on:activate=` written.
  - a Check's or a Toggle's name hears its change and carries its new
    side (`Toggle mute` gives `Handler::Mute(bool)`). Its press is
    heard only with `on:activate=` written. With `on:change=` or
    `on:activate=` written, its name is no handler.
  - a Slider's or an Input's name hears its `change` and its `edit`;
    the event's kind says which one happened.

  `press`, `release`, `pointer`, `pointer_multi`, `hover` and `wheel`
  are never heard by a name: gogo reports them only on a node whose
  line has that `on:`.
  A node inside a widget is heard only through its own `on:` line: the
  page knows the widget's signals, not the nodes inside it (G5009 warns
  of one that sends nothing).
- **`emit(<signal>)`**, inside a widget: raises one of the widget's
  signals, which the line that places the widget wires (Widgets §
  Signals). On a page it is refused (G5014): write the handler's name,
  and several nodes name one handler by writing it on each
  (`on:activate=Back` on two buttons).
- **A signal, on a widget's placement**: `on:<signal>=` wires one of the
  widget's signals, to the page's handler
  (`Fader volume on:value_changed=VolumeChanged`) or, inside another
  widget, on to its signal (`on:value_changed=emit(changed)`). An event
  word is refused there (G5005).
- **Anim triggers**: `on:<event>=play(animName)`.
- **Arrangement triggers**: `on:<event>=go(arrangementName)` flips the
  view's arrangement declaratively — `go(base)` returns home. No host
  handler needed. `on:<event>=toggle(arrangementName)` flips BETWEEN the
  pose and base (active == it ? base : it — the disclosure button; from a
  different pose it goes to the named one). `toggle(base)` is a build
  error (G0050). Keep such a button momentary: a button's `toggle=true`
  and the pose are two separate on/off states — style it with
  `when <pose> { ... }`.
- **Visibility pair**: `on:show=play(appear)`,
  `on:hide=play(disappear)`. The two hooks take `play(…)` only: any
  other action or a handler name is a build error (G0084), since nothing
  would carry it out. The hide plays first and hides on finish
  (deferred hide), then restores the base look; showing during a hide cancels
  it and plays the show anim from current values. A node that is
  already visible when the page first shows plays its show anim once as an
  **entrance** — to a user, "appeared" and "was shown" are the same
  event; the host asks for it once per page (`Runtime::play_entrances`).
  An initial `visibility=gone` stays state, not a trigger (the show plays
  on the flip). From code, `Runtime::show(&mut page, node, visible)` goes
  through the pair at once and `Runtime::set_visible` on the next frame;
  either way a hide waits for the node's `on:hide` anim, and a node with
  none hides at once.
- **Page transition**: `page_transition <name> { forward_enter { … }
  forward_exit { … } back_exit { … } back_enter { … } }` says how a
  page comes onto the screen and leaves it, and the page's root names
  it (`page_transition=<name>`). All four slots are written (G4009).
  gogo has thirteen of its own, which a root names with no block and
  no `uses`: `turnstile`, `feather`, `continuum`, `ripple`, `swivel`,
  `tiles`, `zipper`, `domino`, `flap`, `burst`, `revolve`, `blinds`,
  `louvers`. A block of the same name in the program's files is used
  in its place.
  A step in a slot names no node and moves the whole page;
  `each page_item { … }` moves each box marked `page_item=true`, those
  on screen, in the block's `order=`, `stagger_by=` apart and never
  later than `stagger_max_total=` (G4010, G4011).
  `pressed_item=last` on the block's line holds the item the person
  pressed back until every other one has started, in the two exit
  slots. A step whose `offset=` is a calculation starts each item by
  its own number, and `stagger_max_total=` caps how far apart those
  starts are. `rotate.y` and
  `rotate.x` turn a node in 3D about its pivot, in an anim and in a
  slot; in a slot the hinge is the block's `pivot_page=` point of the
  page or its `pivot_item=` point of each item's own box when it has
  one, and one camera in front of the page's center sees every item,
  `field_of_view=` degrees wide, measured on the page's longer side
  (57 when not written). `pivot_depth=`
  puts the hinge behind the page, in widths of the page, and
  `back_side=hidden` draws no item the camera sees from behind.
  `translate.z` brings a node toward that camera, in epx: nearer is
  larger.
  `every_other_item=mirrored` plays each slot as its mirror image,
  left to right, for the second item, the fourth and so on.
  `each page_strip columns=8 { … }` (or `rows=6`) in the place of
  `each page_item` moves strips of a picture of the page, made once
  when the slot starts.
  `wait_for_completion=true` on an exit slot holds the other page back
  until the slot ends. A host plays a slot with
  `Runtime::play_page_slot`; TurboDot does at each open and Back.
  The cookbook has the page that slides: "How do I slide a page in
  and out?".

How the host program reads the handler name off an event is in the
cookbook: "How do I hear a button in my code?".

## epx units

Every number on a length property is an **effective pixel**: sizes,
spacing, insets, paddings, margins, `translate`, corner radius, border
thickness, `font_size`, and anim/when values on those.
gogo lays out in epx only and never sees a device pixel: the host program
passes the screen's size in epx as the frame's viewport, and its renderer
multiplies by the display's scale when it paints.

Text is the one place where the device pixel shows. The text engine
(`gogo-text`) draws a font at the size asked for, to a quarter of a device
pixel (the size in epx times the scale, cut down: 13 epx at 150 % is 19.5
pixels), and stands each line on a whole one. It sets the lines of a
wrapped label one font height plus 1 epx apart, that gap rounded to a whole
device pixel and never under one. Both come from `TextPx::from_epx`, which
the layout's measure (`EpxMeasure`) and the renderer share. Code that draws
letters in a `Surface` and counts their places itself asks it too
(`turbodot::TextPx`).

**One writer per property.** Base declarations own layout, arrangements
own the alternative standing poses, and anims own the motion channel
(identity at rest) and the prop lanes they play. A code write
(`Runtime::set_prop`) wins over the file
until `Runtime::clear_prop` takes it back, so don't have code keep
adjusting a property the file also poses (the classic: adding a safe-area
inset onto a declared margin — that's the `safe` value's job); either
declare the value in gogo, make it an `arrangement`, or leave the
property entirely to code.

## Units in code (`Epx`, `Px`, `Mpx`, `Dp`)

In a `.gogo` file a length is a plain number, and it is epx. In Rust a
length says its unit in its type, so a place in device pixels handed
where epx is asked does not build.

| Type | What one is | Where you meet it |
|---|---|---|
| `Epx` | gogo's layout unit, sized for the eye | everything a page lays out: `layout.rect(node)`, a pointer sample's `at`, `set_prop(node, prop::WIDTH, Epx(120.0))` |
| `Px` | a device pixel | a pointer sample's `window_px`, the text engine, the renderer, a texture's size |
| `Mpx` | the motor unit, sized for the hand | how fast a pointer moves (a stroke's speed), the same on every screen and in a view drawn smaller |
| `Dp` | the OS's density unit (Android's dp, a desktop's logical pixel) | the notch, an ad's size, `Screen::size_dp()` |

**Shapes.** `PointEpx`, `SizeEpx`, `RectEpx`, `EdgesEpx`, and the same
four for `Px` (`PointPx`, `SizePx`, `RectPx`, `EdgesPx`); `SizeDp`.
Their fields are of the unit: `rect.x` is an `Epx`. From literals:
`RectEpx::new(0.0, 0.0, 400.0, 300.0)`, `PointEpx::new(360.0, 240.0)`.
From lengths you already have: the struct's own fields,
`RectEpx { x, y, w, h }`.

**Whole pixels.** `WholeSizePx { w, h }` holds two `u32`: the screen's
size (`host.device.screen().size_px`), a texture's, a picture's
(`set_picture(surface, WholeSizePx::new(64, 64), rgba)`).
`size.to_size_px()` gives a `SizePx` for layout math;
`(rect.size() * scale).to_whole()` rounds a size to whole pixels.
Its sides are unsigned: subtract in `SizePx`, or with `saturating_sub`.

**Sums read as with plain numbers.**

| You write | You get |
|---|---|
| `rect.x + rect.w / 2.0` | an `Epx` |
| `(now.x - down.x).abs()` | an `Epx` |
| `travel / rect.w` | an `f32`: two lengths of one unit give a plain ratio |
| `a.distance_to(b)` | an `Epx`, the straight line between two `PointEpx` |
| `rect.contains(sample.at)` | whether the place is inside |
| `rect.inset(EdgesEpx::all(Epx(8.0)))` | a `RectEpx` smaller by 8 on every side |

**A literal says its unit:** `rect.x + Epx(4.0)`. `Epx(1.0) + 4.0` does
not build, and neither does `Epx(1.0) + Px(1.0)`.

**A scale takes a length to another unit.**

| Scale | Where it comes from | Use |
|---|---|---|
| `PxPerEpx` | `host.device.screen().px_per_epx` | `Epx(12.0) * scale` is a `Px`; `place_px / scale` is a `PointEpx` |
| `PxPerDp` | `host.device.screen().density` | `Dp(24.0) * density` is a `Px` |
| `MpxPerPx` | `host.device.screen().mpx_per_px(sample.tool)` | `px * scale` is an `Mpx` |

The screen has the common ones as calls: `px_from_epx`, `epx_from_px`,
`mpx_from_px(px, tool)`, `px_from_mpx(mpx, tool)`. One `Mpx` is one
`Dp` under a mouse; a finger, a pen and an eraser count 5.1 `Mpx` for
each `Dp` they move (gogo's `FINGER_MPX_PER_DP`). Code with a density and no
screen asks gogo itself: `MpxPerPx::of(density, tool)`.

**Dead zones.** A pressed pointer travels a little before its travel
counts. How far is one table, `DeadZone`, read by gogo's controls and
by a page's own gesture code alike:

| `DeadZone` | The question | Finger, pen | Mouse |
|---|---|---|---|
| `Pan` | when does a `Scroll` or `List` take the press from the child under it | 16 | 4 |
| `Drag` | when does a `Toggle`'s knob, or a handle, start to follow the pointer | 6 | 2 |
| `Tap` | how near the press must a lift be to count as a tap | 12 | 4 |
| `SecondPress` | how near the first press on a text must a quick second one be to select the word | 40 | 4 |

The lengths are in `Dp`: a finger rolls the same way on the glass
whatever the view's scale. A mouse's are shorter because a pressed
mouse hardly moves. A page asks its screen, with the sample's tool:
`host.device.screen().dead_zone(DeadZone::Tap, sample.tool)` is an
`Epx`. A widget's code asks its runtime, which gives the same answer:
`cx.rt.dead_zone(DeadZone::Drag, sample.tool)`. A behavior reads
`cx.drag_dead_zone`. When a pan's dead zone
ends, the content moves by the travel after it, with no jump to the
pointer; a knob or a handle is at the pointer.

A dead zone is not written in `Mpx`. That unit measures speed and
counts a finger's travel 5.1 times a mouse's, so a dead zone in it
would be longer for a mouse than for a finger.

**A property's value.** A number written for a length property is a
length, in a file and from code: `width=120` in a `.gogo` file,
`set_prop(node, prop::WIDTH, Epx(120.0))` in Rust. Opacity, angles,
scales and a control's value are plain numbers. A plain number written
for a length does not build: see "Properties from code" below.

- A row's field from an item is checked when `set_items` runs, not
  when the program builds: a length field takes
  `ItemValue::Len(Epx(..))`.

**`.0` reads the bare number.** Needed only where a length goes to
something with no unit: a GPU buffer, a sine. Before you reach for it,
divide by a length of the same unit: `sample.step.x / DRAG_EPX_PER_COUNT`
is a plain number, and it says what the number means.

## Properties from code (`prop`)

Code writes a property through its key in `gogo_ui::prop` (TurboDot's
prelude brings `prop` in). A key is named as the file writes its word,
in capitals: `halign=` is `prop::HALIGN`, `scale.x` is `prop::SCALE_X`.
A key knows what its property holds.

```rust
    // A key says what its property holds: a length, a plain number, a
    // word. A value of another kind does not build.
    host.rt.set_prop(title, prop::WIDTH, Sizing::FILL);
    host.rt.set_prop(title, prop::OPACITY, 0.5);
    host.rt.set_prop(title, prop::HALIGN, Halign::Right);
    host.frame(0.0);
    assert_eq!(host.kept.look().get(&host.page, title, prop::OPACITY), Some(0.5));
    host.rt.clear_prop(title, prop::OPACITY);
```

| Call | What it does |
|---|---|
| `rt.set_prop(node, key, value)` | Writes the property. The write wins over the file, and slides when the property has a `transition`. |
| `rt.set_prop_instant(node, key, value)` | The same write, landing at once. |
| `rt.clear_prop(node, key)` | Takes the write back: the file's value shows again. |
| `look.get(page, node, key)` | Reads what the property shows now, as the key's type. `look` is the page's resolved look (`kept.look()`). `None`: nothing wrote the property. |

**What each key holds.**

| Holds | Keys | You write |
|---|---|---|
| `Epx` | `FONT_SIZE`, `SPACING`, `THICKNESS`, `BORDER_THICKNESS`, `ROW_HEIGHT`, `CORNER_RADIUS` and its four corners (`CORNER_RADIUS_TOP_LEFT`), `MARGIN` and `PADDING` and their four sides (`MARGIN_LEFT`), `MIN_WIDTH`, `MIN_HEIGHT`, `MAX_WIDTH`, `MAX_HEIGHT`, `TRANSLATE_X`, `TRANSLATE_Y` | `Epx(12.0)` |
| `Sizing` | `WIDTH`, `HEIGHT` | `Epx(120.0)`, `Sizing::FILL`, `Sizing::Fill(2.0)` for `fill(2)`, `Sizing::HUG` |
| `SizeEpx` | `SIZE`, `MIN_SIZE` | `SizeEpx::new(48.0, 48.0)` |
| `f32` | `OPACITY`, `DISABLED_OPACITY`, `COLOR_A`, `SCALE`, `SCALE_X`, `SCALE_Y`, `ROTATE`, `ANGLE`, `SWEEP`, `ARC_FROM`, `REVEAL_X`, `REVEAL_Y`, `VALUE`, `MIN`, `MAX`, `STEP`, `AUTOREPEAT_AFTER_SEC`, `AUTOREPEAT_SPEED_UP_SEC`, `stop_offset(n)` | `0.5` |
| `u32` | `COLS`, `COL_SPAN`, `ROW_SPAN`, `SPAN`, `MAX_LENGTH` | `3` |
| `bool` | `DISABLED`, `SELECTED`, `TOGGLE`, `OVERLAY`, `INTERACTIVE`, `WRAP`, `CLIP_CONTENTS`, `FULL_ROW`, `TAP_PULSE`, `CAPTURE_MOUSE`, `DEPTH` | `true` |
| `Color_Straight_Srgb_4xU8_RGBA` | `BACKGROUND`, `COLOR`, `BORDER_COLOR`, `FONT_COLOR`, `SELECTION_COLOR`, `stop_color(n)` | a color |
| `ImageKey` | `SOURCE` | a picture's key, an atlas slice (`atlas::ANIMALS[3]`) |
| `(f32, f32)` | `PIVOT`, `FROM`, `TO` | `(0.5, 0.5)`, a point of the box |
| a word | `HALIGN` and `HORIZONTAL_ALIGNMENT` (`Halign`), `VALIGN` and `VERTICAL_ALIGNMENT` (`Valign`), `VISIBILITY` (`Visibility`), `FIT` (`Fit`), `TEXT_FIT` (`TextFit`), `TEXT_FLIP` (`TextFlip`), `CLIP_TEXT` (`ClipText`), `ALLOW` (`Allow`), `BARS` (`Bars`), `CELLS` (`Cells`), `ORIENTATION` (`Axis`), `SELECT` (`Select`), `LAYOUT` (`Layout`), `FILL` (`GradientKind`), `REPEAT` (`GradientRepeat`), `LOADING` (`Loading`), `SAMPLING` (`Sampling`), `MOUSE_BUTTONS` (`MouseButtons`) | `Halign::Right` |

- A word's enum is in `prop` too, and its cases are the file's words:
  `visibility=space_only` is `Visibility::SpaceOnly`. The file's word
  `none` is `TextFit::NoFit`, `TextFlip::NoFlip`, `ClipText::NoClip` and
  `GradientRepeat::NoRepeat`.
- `from=` holds two kinds: a point of the box on a Gradient
  (`prop::FROM`), an angle on an Arc (`prop::ARC_FROM`).
- A gradient's stops are calls, counted from 1: `prop::stop_color(3)`
  is the file's `stop3.color`.

**A value of another kind does not build.** A plain number written for
a width:

```text
error[E0277]: this property holds `Sizing`, and `{float}` is not one
  |
5 |     rt.set_prop(node, prop::WIDTH, 120.0);
  |                                    ^^^^^ write a `Sizing` here
  |
  = note: a length is written `Epx(120.0)`; a plain number (`0.5`) has no unit
```

**A property with no key in `prop`.** Its value has no one Rust type: a
widget's own parameter, a list (`stops=`, `dash=`, `border_dash=`,
`areas=`, `autorepeat_per_sec=`), `window=`, `aspect=`, `automatic=`,
`seat=`, `side=`, `align=`, `touch_target=`, `keyboard_target=`,
`release=`, `draw=`, and the words `safe` (a margin, a padding) and
`fill` (`max_width`, `max_height`). Code writes one as gogo stores it:
`rt.set_prop_raw(node, PropKey::SeatOf, Value::VIdent(name))`
(`set_prop_raw_instant` lands at once), and reads one with
`look.prop(page, node, PropKey::SeatOf)`. A text has `set_text`, a font
`set_font`.

- **WARNING:** `set_prop_raw` with a value of the wrong kind (a plain
  number for a length) stops the program with a message that names the
  property. The check runs when the call does, not when the program
  builds.

## Rich text in a `.gogo` file (`rich"…"`)

A file name in bold, or a link in the middle of a sentence, used to take
several Labels in a Row, which do not wrap as one text. `rich` before a
Label's string makes it a **sentence**: its words wrap as one text, and
marks in it give words their formats. The marks are Markdown's, and mean
what they mean in Markdown code writes (`set_markdown`, under Markdown);
a text of several lines may hold Markdown's headings and lists too
(below).

```gogo
$file_name = "notes.md"

View saved {
    Label status wrap=true, width=fill, text=rich"""
            Saved to **{$file_name}** in [your documents](docs).
        """/savedTo {
        Run docs font_color=#2060FF, underline=true
    }
}
```

- `**words**` is bold, `*words*` italic, `***words***` both.
- `[words](https://example.com/terms)` links the words to an address:
  underlined, and TurboDot opens the address when they are pressed. The
  Label's `on:run_activate=` hears the press first, with the link's id
  (`LinkId(0)` for the sentence's first link), and can keep it closed
  (`event.prevent_default()`). The Label's text theme gives every link
  its look (`link font_color=…`, see Text themes). A target that is a
  bare name (letters, digits and `_`) is a `Run`'s:
- `[words](name)` gives the words the format of the Label's `Run` named
  `name`. A `Run` takes `font=`, `font_size=`, `font_color=`,
  `background=`, `bold=`, `italic=` and `underline=`; it takes no room
  and draws nothing of its own. A style works on it as on any node
  (`Run docs .Link`), and so does code
  (`rt.set_prop(docs, prop::FONT_COLOR, red)`): the words show the new
  format at the next frame.
- **A `Run` can be pressed, as a Button is.** `on:activate=openDocs`
  runs a handler when its words are tapped or clicked.
  `url="https://example.com/terms"` opens the address in the system's
  browser, with no handler in code: TurboDot does it (`open_url`) for a
  web page's address and a mail's (`mailto:`), and for no other; a
  host of its own reads `rt.url_of(&page, run)` on the `Run`'s
  `activate`. The address takes a key like any text
  (`url="https://…"/termsUrl`), so a language can open a page of its
  own. With both, the handler runs first, then the address opens, unless
  the handler calls `event.prevent_default()`, to ask first or to say
  there is no network:

  ```rust
  Handler::OpenGuide => {
      if host.app.is_offline {
          event.prevent_default();
          host.ui.set_text(NAMES.help_title, "Help: the guide needs a network");
      }
  }
  ```

  A press counts on the words' letters, on every line they are on.
  A finger also counts a little off them, up to 44 epx high around the
  line; a finger on the sentence's other words takes nothing. `hovered`
  and `held` are the `Run`'s states, so
  `when hovered { font_color=#FF0000 }` recolors its words, and a
  recolor lays nothing out. Over the words of a `Run` that can be
  pressed, of a Markdown link and of a link code wrote, the mouse shows
  the system's hand: TurboDot's window does it, and a host with a window
  of its own reads `Program::mouse_cursor()` (`MouseCursor::Hand` or
  `Arrow` there; with no TurboDot, `input.mouse_cursor()`). Over the
  rest of a Document's text and over an `Input`, whose words a drag
  selects, it shows the system's text cursor (`MouseCursor::Text`); over
  a `Tab`, a `Button`, a `Radio` and a `DropDown`, the hand; over a
  disabled one, a scroll bar and the words written in a Document, the
  arrow. Not built yet: Tab
  and Enter on a `Run`, and a press on a run code makes.
- `{name}` lays the Label's child `name` into the line: a picture, a
  Button or a widget between the words, as one letter that never
  breaks. It keeps its own size (`12x12`, or it hugs what it holds;
  `fill` does not build, `G2033`), and its margins count in the line.
  Its bottom sits on the line's baseline as a letter's does;
  `valign=center` puts its middle in the middle of the small letters.
  A taller box makes its line taller, and a box that is `gone` takes no
  room. It is drawn and pressed where its line put it, as any child is,
  and a translation moves it with its words. A picture may be written
  more than once (`rich"Press {save} to save, not {save} to wait"`): the
  build makes a copy for each place after the first (`save#2`), and a
  write from code reaches `save`, the first. A box that can be pressed,
  or has a `when` or an `on:` line, is written once (`G2035`): give each
  place its own child. A translation writes a box as often as the
  English does.

  ```gogo
  View note {
      Label tip wrap=true, width=fill, text=rich"Press {save} to keep your work." {
          Image save source="res://icons/save.png", size=16, valign=center
      }
  }
  ```
- `{$name}` shows a value's text: a page value (`$name = "…"` at the top
  of the file) or a parameter of the widget the Label is in. Its text is
  never read for marks, and its run is kept apart from the words around
  it in its reading direction (`TextFormat::is_isolated`, as HTML's
  `<bdi>`), so a Latin file name in an Arabic sentence stays whole;
  `text_of` returns the words alone. Code writes a page value with
  `rt.set_theme_text(&mut page, Theme::file_name, "draft.md")`: every
  sentence and every `text=$file_name` shows it from the next frame. A
  write lays the page out whole, as a new language does; a text that
  changes every frame is `set_text` or `set_rich`.
- **Every mark letter is a mark.** A star meant as a star is `\*`, and
  so are `\[`, `\]`, `\{` and `\}`; any punctuation may be escaped
  (`\_`, `\#`), as in Markdown. A mark with no end does not build, nor
  does a star beside a space (`2 * 3`): Markdown starts a mark right
  before a word and ends it right after one (`G2026`).
- **One sentence, one translation.** `/savedTo` keys the whole sentence:
  the key's English is the sentence as written, marks and names in it. A
  translation keeps the names, in any order:
  `**{$file_name}** liegt in [deinen Dokumenten](docs).` A program's
  translation test calls `gogo_ui::check_translation(english, translated)`;
  a translation that lost a name, or has one more, shows the English
  sentence when the program runs.
- **The frame road builds a sentence**, in the shown language, before it
  lays the page out: `frame_retained` takes the page as `&mut Page`.
  `rt.text_of(&page, node)` reads the sentence's letters, and
  `rt.rich_of(&page, node)` its runs and formats.
- Not built yet: a sentence in a row of a `repeat` (`G2031`; code
  writes a row's rich text with `set_rich`).

**Markdown's blocks, in a text of several lines.** A help text with a
heading and a list is written as Markdown writes it:

```gogo
$file_name = "notes.md"

text_theme Help {
    h2 font_size=22
}

View help {
    Label helpText wrap=true, width=fill, text_theme=Help, text=rich"""
            ## Saving {save}
            Press **Save** to keep **{$file_name}**.

            - Read [the guide](https://example.com/guide)
            - or open the [settings](settings)
        """/helpSaving {
        Image save source="res://icons/save.png", size=16, valign=center
        Run settings font_color=#2060FF, underline=true, on:activate=openSettings
    }
}
```

- **A rich string of three or more quotes keeps its lines**, the indent
  they share taken off. A line that starts with `#` is a heading, `- ` or
  `1. ` an item of a list, `> ` a quote, ` ``` ` a block of code; an empty
  line starts a paragraph, shown after an empty line. A text with none of
  these is one sentence, each line end a space.
- `` `words` `` shows words in code's format and `_words_` is italic, as
  in Markdown.
- **Its parts take their looks from the Label's text theme**
  (`text_theme=Help`, see Text themes): every `h2` in Help's size. A part
  the text theme writes nothing for takes gogo's look, made from the
  Label's own size and color (`MarkdownFormats`, under Markdown).
- **The file's names** (`{name}`, `{$name}`, `[words](name)`) work as in
  a sentence, and the build checks them; Markdown code writes reads none.
- Gogo reads such a text with Markdown's reader, behind the `markdown`
  feature (on by default); a program that turned the feature off does not
  build one (`G2038`). A sentence is read by gogo's own reader, which
  allocates nothing.
- A translation of the text is read the same way. A translator gets the
  whole text as one key: a long help text belongs in a `.md` file per
  language, which code shows with `set_markdown`.
- **A picture is one the build holds**: `![The map](res://assets/map.png)`
  puts the file into the program, and the Label shows the picture in
  place of its words. A file's or the web's picture does not build
  (`G2026`): code shows it, with `set_markdown_in` (see Markdown).
- **A Document takes `text=rich"…"` too**, a whole page of Markdown with no
  names in it: see A long text.
- Errors: `G2025` (`rich"…"` anywhere but the own `text=` of a Label or a
  Document),
  `G2027` (no `Run` for a `[…](name)`), `G2028` (a `Run` with no name,
  outside a Label, or naming no words: a `Run h2` the text does not mark
  points to a text theme), `G2029` (a `{name}` that names no child),
  `G2030` (a value with no text), `G2033` to `G2036` (a box with `fill`,
  with `valign=top` or `bottom`, one that can be pressed written twice,
  or a child the sentence does not name), `G2038` (a text with
  Markdown's blocks, with no `markdown` feature).

## Rich text from code (`RichText`)

A Label shows its text in one font, one size and one color. A rich text
shows its letters in runs, each run in a **format** of its own: a bold
file name, a link's color and underline, a word in another font or
size. Code builds one and writes it on a Label:

```rust
let link: TextFormat = TextFormat { color: Some(Color_Straight_Srgb_4xU8_RGBA::opaque(0x2060FF)), is_underlined: true, ..TextFormat::PLAIN };
let mut text: RichText = RichText::new();
text.push("Saved to ");
text.push_with("notes.md", &link);
host.rt.set_rich(&mut host.page, title, text.as_rich_str());
```

- **A format** (`TextFormat`) holds `font`, `font_size`, `is_bold`,
  `is_italic`, `color`, `is_underlined`, `is_struck_through` (a line
  through the words) and `background`. `can_turn_bold` and
  `can_turn_italic` say the words may turn bold or italic later and
  keep that look's room now, as a `Run` with `when hovered font_weight=bold`
  does: write the same format with `is_bold` flipped and no other word
  moves. `None` and
  `false` are the label's own: a format with no color draws in the label's
  `font_color`. `TextFormat::PLAIN` is the label's format itself, and
  `push` adds text in it. Its `tap` is what a press on the words
  presses: `Tap::Run(node)`, a sentence's `Run`, which a sentence fills,
  or `Tap::Link(id)`, which `push_link` fills (below). With
  `is_isolated` the run keeps its reading direction apart from the words
  around it (a user's name in a chat line), with no mark in the letters.
- **The rich text carries its formats.** `push_with` finds an equal format in
  the text's own table, or adds it there; no page and no style is needed.
- **No format is read from the letters.** A file name with a star in it
  shows its star: the runs say the formats, nothing else does.
- **Filled again in place.** `text.clear()` keeps the room the text has,
  and `set_rich` copies into the room the label's rich text already has
  in the page.
- **Words that arrive one by one**: `rt.append_rich(&mut page, node, "word")`
  adds them to the last run, in its format.
- **A size or a font of its own is laid out; the rest only paints.** A
  run in a bigger size makes its line taller. A run turned to another
  color, underlined or given a background lays out nothing again: a
  hover that recolors a link costs a draw. So does a run made bold or
  italic in a font file with no bold or italic of its own, which is
  drawn (the regular letters, thicker or skewed). In a variable font
  file with a weight axis, a bold run is laid out in the file's own
  bold letters, which are wider.
- **A Label alone shows a rich text.** `set_rich` on another kind stops
  the program. `set_text` after it shows the plain text again, and
  `rt.rich_of(&page, node)` reads the rich text a node shows.
- **A borrowed rich text** (`RichStr::new(text, runs, formats)`) is checked
  when it is made, and is `None` unless its runs (`TextRun { len, format }`)
  cover the text, none of them empty, each ending on a letter's edge and
  naming a format it has.

**A picture in the line.** `push_box` lays a child of the Label into the
text, as a sentence's `{name}` does: a picture or a widget between the
words, written inside the Label in the `.gogo` file
(`Label title … { Rectangle saved 16x16, valign=center }`):

```rust
let saved: NodeId = host.page.find("saved").expect("saved");
text.clear();
text.push("Saved ");
text.push_box(saved);
host.rt.set_rich(&mut host.page, title, text.as_rich_str());
```

- **A Label's child sits in its line or nowhere.** A child that no box of
  the shown text places is not drawn, pressed or reached by Tab. One
  Label can hold a check mark and a cross, and code's text shows one of
  them. A plain text places none.
- The box is laid out as a sentence's is: at its own size, on the
  baseline or with `valign=center` in the middle of the letters. `fill`,
  `valign=top` and `valign=bottom` do not build on any Label's child
  (`G2033`, `G2034`). `push_box_with(node, &format)` gives the box's
  letter a format, whose size sets the line, as a heading's does.
- **A child has one place.** `set_rich` stops the program for a box that
  holds no child of the Label, holds a `Run`, or holds a child another
  box holds: give each place its own child.

**A link in the words.** `push_link_to(words, id, url, &format)` makes
words a link to an address, with an id code picks. A press on them sends
the Label's `on:run_activate=` handler that id; then TurboDot opens the
address, unless a handler called `event.prevent_default()`, as for a
`Run`'s `url=`:

```rust
let mut text: RichText = RichText::new();
text.push("Help: read the ");
text.push_link_to("notes", LinkId(0), "https://example.com/notes", &TextFormat::of_style(ui::help_page::TextStyle::Link));
host.ui.set_rich(HELP.help_title, text.as_rich_str());
```

`push_link(words, id, &format)` makes a link with no address, for a press
code handles alone ("Not sent. Try again"). A link whose words take two
formats (a bold word inside) is two `push_link`s with one id, and one
`set_link_url(id, url)`.

A Label hears the press with `on:run_activate=`; the build makes
`Handler::Retry(LinkId)`, with the id of the link pressed:

```gogo
View statusPage {
    Label status text="Not sent.", on:run_activate=retry
}
```

- **Pressed as a `Run` is**: a finger's reach around the words (44 epx
  high where the lines leave room), the mouse on the letters; a press
  lifted on other words, or on another link, takes nothing.
- **The id is code's own**: a row's number, a place in a list of
  addresses. Two pushes with one id are one link (a bold word inside a
  link). With no `on:run_activate=` line, a link to a web page or a mail
  still opens it. No other address opens by itself: the OS would run a
  program a `file:` address names.
- **No look of its own yet**: a `Run` has `hovered` and `held`, but code's
  words are no node, so a mouse over them changes nothing on screen.
- A host of its own reads `rt.link_url(&page, label, link)` and opens the
  address. A TurboDot handler reads it with `host.ui.link_url(label,
  link)`. A `set_text` after the rich text leaves no link to press.

**A format from a style.** A format code writes itself is the same in every
theme. `TextFormat::of_style` names a style of the page's file instead:
the page reads the style's words when the rich text is written, and again
when the theme variant changes, so a theme that recolors links recolors
the links code writes too:

```rust
let link: TextFormat = TextFormat::of_style(ui::help_page::TextStyle::Link);
let mut text: RichText = RichText::new();
text.push("Read the ");
text.push_with("guide", &link);
host.ui.set_rich(ui::help_page::NAMES.help_title, text.as_rich_str());
```

- Every word comes from the style: a link that is also bold is a style
  of the file, `style BoldLink .Link, font_weight=bold`.
- A build writes `enum TextStyle` for a page with styles that give text
  a format: a style with no `for=` and at least one of `font`,
  `font_size`, `font_color`, `background`, `bold`, `italic` and
  `underline`. Its other words are not read.
- A style it starts from gives the words the style does not
  write. Its `when` blocks are not read: code's text has no states.
- `host.ui.style_format(TextStyle::Link)` reads a style's words as they
  are now: a copy, which a theme change leaves as it is. A host of its
  own calls `rt.style_format(&page, TextStyle::Link)`.

## Markdown (`gogo_ui::markdown`)

A Markdown file or an AI's reply shows its stars and its hashes as
letters. `read_markdown` reads it into **blocks**: a heading, a
paragraph, an item of a list, a quote, a block of code, a rule. Each block
is a rich text whose words are bold, italic, code or a link. A Label
shows a short text whole:

```rust
let formats: MarkdownFormats = MarkdownFormats::new(Epx(15.0), Color_Straight_Srgb_4xU8_RGBA::opaque(0x202020));
let mut blocks: Blocks = Blocks::new();
read_markdown("Saved **notes.md**.\n\n- one\n- two", &formats, &mut blocks);
let mut text: RichText = RichText::new();
blocks.write_rich(&mut text);
host.rt.set_rich(&mut host.page, title, text.as_rich_str());
```

- **`MarkdownFormats::new(font_size, color)` is gogo's**, made from the
  text's own size and color so it reads in any theme: headings bold and
  bigger by a browser's ratios (2, 1.5, 1.17, 1, 0.83 and 0.67 of the
  text's size), code on a tint of the text's color, a link underlined in
  the text's color, a quote dimmer. Change a field, or name a style of the
  file: `formats.link = TextFormat::of_style(TextStyle::Link)`.
- **A block of code tagged with its language** (its fence's first word:
  `gogo`, `rust`, `rs`, `cs`, `json`) shows each word in its color, as a
  file of that language shown as text does, over code's look: keywords,
  names, strings and comments apart. The languages are those under "Code
  in its colors" below. A block tagged `diff` shows a change: the lines it
  adds green, the ones it takes away red. `formats.code_colors` holds the
  colors, made from the text's color for a light page or a dark one. A
  block tagged otherwise, or with no tag, is in code's look alone.
- **A block of code that leads somewhere** has a link on the line that opens
  it, after its language: `` ```diff [48 more lines](all.diff) ``. The link's
  words are the block's last line, in the text's own font. In a Document the
  whole block is that link: the mouse shows a hand over it, and a press
  anywhere on it goes to `on:run_activate=`. A drag of the mouse still
  selects its lines, and presses nothing.
- **A part's format goes on top of its block's**: a bold word in a
  heading is the heading's size, and bold.
- **`Blocks::write_rich`** writes one rich text: an empty line between
  blocks, a line break between items of a list, "• " or "1. " before an
  item, "▍ " before a quote's words, "———" for a rule.
  `write_rich_with(&mut text, "–", &|_| None)` writes another bullet.
- **A reply that arrives word by word**: `blocks.append("word")` grows the
  last block, in its last run's format.
- **Any Label shows Markdown code writes** (`set_markdown`, below), each
  part in the looks of the Label's text theme.
- **A link opens its address when pressed.** Each link gets an id, its
  place among the links from 0 (`LinkId(0)`), and keeps its address
  (`blocks.link_url(LinkId(0))`). `write_rich` hands both on, so on a
  Label TurboDot opens a web page's or a mail's address with no code.
  The Label's `on:run_activate=` handler hears the press first and can
  keep it closed (`event.prevent_default()`).
- **`Blocks::write_block(index, &mut text)`** writes one block as a rich
  text of its own, its links in it. `Blocks::block(index)` gives a block's
  words and formats without its links: a link is kept beside its words,
  not in a format of its own, so a text of many links keeps a few formats.
- **A picture keeps its words**: `![The map](maps/north.png)` is the
  words "The map" in its block, its address kept beside them; with no
  words, its file's name ("north.png"). A picture alone in its paragraph
  is a block of its own (`BlockKind::Picture`). A writer that knows the
  picture shows it in place of its words, as one letter that is the
  picture: `write_rich_with(&mut text, "•", &|address| …)` and
  `write_block_with(index, &mut text, &|address| …)` ask for each
  picture by its address, and take a `PictureBox` (its key, its size,
  its corners) or `None`, which keeps the words. On a Label and a
  Document gogo asks the host (below).
- **A table reads a block a row** (`BlockKind::TableRow { is_head }`),
  its cells' words with a tab between them, so a copy gives
  tab-separated rows. Its head row is bold. `blocks.table_columns(index)`
  gives a row's columns' alignments: `:-:` centered (`TextAlign::Center`),
  `--:` at the right (`TextAlign::End`). `write_rich` writes a row a
  line, "  |  " between its cells; a Document lays a table out as a grid
  (below).
- **`~~words~~` draws a line through its words**, in their color
  (`TextFormat::is_struck_through`).
- **A task is a `Check`** (`- [ ] to do`, `- [x] done`) in its line,
  checked once the task is done. An item of a list of bullets that is a
  task shows its Check with no bullet; a numbered one keeps its number.
  The blocks keep its letter, "☐" or "☑", which a copy gives. A text
  theme's `task` line sizes it and may name its style (`task .TaskCheck
  size=14`); the page's `theme { Check … }` reaches it as it reaches
  every Check. It stands on its line as a capital letter does: its
  middle at the middle of the capital letters. With no
  `on:task_toggle=` on the Label or the Document it takes no tap. With
  one, a tap on it or on the task's words ticks it and the handler hears
  the task (`TaskToggle`, COOKBOOK "How do I let the reader tick a
  task?"); a link among the words keeps its own press. A
  Document has Checks for its first 1,024 tasks; a task past them, and
  a task in a rich text code builds (`RichText::push_task`, `TaskMark`),
  shows a box gogo draws: a square in its words' color, with a check
  mark once done.
- **`<span style="color:red">TODO</span>` shows its words in that color**,
  as GitHub's and VS Code's previews do: a name of CSS's (`deepskyblue`)
  or `#RRGGBB`, `#RGB`, and either with two more digits or one for its
  opacity. The style's other words do nothing. A link in it keeps the
  link's color. One with no `</span>` ends with its paragraph, its item
  or its cell.
- All other HTML, and math, show their source. A long file shows on a
  `Document` (below), which lays out only the blocks in its view.
- Behind the `markdown` feature, on by default: a program with
  `default-features = false` builds no `pulldown-cmark`, the crate that
  reads it.

**Markdown on a Label.** Code writes Markdown on any Label. The Label's
text theme gives each part its look:

```gogo
text_theme Notes {
    h1 font_size=28
    link font_color=#2060FF, underline=false
}

View notesPage {
    Label notes wrap=true, width=fill, text_theme=Notes
}
```

Code writes the Markdown with `set_markdown` (in TurboDot,
`host.ui.set_markdown(NAMES.notes, &text)`):

```rust
let notes: NodeId = host.page.find("notes").expect("notes");
host.rt.set_markdown(&mut host.page, notes, "## Notes\n\nSee [the guide](https://example.com/guide).");
```

- **The parts** are `h1` to `h6`, `code`, `link` and `quote`, and a
  list's bullet (see Text themes). Each word the text theme writes
  replaces gogo's: `h1 font_weight=regular` makes a heading plain. A part it
  writes nothing for takes gogo's look, made from the Label's own size
  and color.
- **Read before the next frame's layout**, so the text shows in that
  frame; `text_of` and `rich_of` return the old text until then. A reply
  written again at each word is read once a frame. Read again when the
  theme variant changes, so a part's `font_color=$accent` follows the
  theme, and a variant's own text theme shows.
- **Markdown code writes reads no names**: `{name}` and `{$name}` show as
  written, and a link's target is always an address. The text's writer (a
  file the user opens, an AI's reply) does not know the page, and must not
  run its handlers or show its values. The marks are the ones a file's
  `rich"…"` writes.
- A link to a web page or a mail opens when pressed; the Label's
  `on:run_activate=` hears the press first. Any other address opens only
  if the handler opens it.
- `set_text`, `set_rich` or `set_key` after it shows that text instead,
  and the Markdown is dropped. A `text=` in the file shows as written
  until code writes.

**Pictures in Markdown.** A help text shows a map with
`![The map](res://assets/map.png)`; a note the user opened shows the
photo beside it with `![Our lake](lake.jpg)`. Code shows such a note
with the folder its pictures sit in: `set_markdown_in(&mut page, notes,
&text, folder)` (in TurboDot, `host.ui.set_markdown_in(NAMES.notes,
&text, folder)`).

- **Where a picture is read from.** `res://…` is the build's: a page's
  `rich"…"` text and every `.md` file under the resource folder put
  theirs into the program, so they show in the text's first frame. A
  path is a file's: an absolute one as written, a relative one against
  the folder `set_markdown_in` gave (with `set_markdown`, none: it shows
  its words). `https://…` is the web's, in TurboDot with its feature
  `web_pictures` (on by default: `ureq` on `rustls` with `aws-lc-rs`,
  its key exchange post-quantum, its own certificates). Any other
  address shows its words.
- **Its words show until it lands**: a file or a web picture loads on a
  thread, and no frame waits for it. Once it lands, the text is written
  again with the picture, in that frame.
- **Its size**: one picture pixel per layout unit, made smaller to the
  text's width, and to the text theme's `picture max_width=` and
  `max_height=`, its shape kept; never bigger. `corner_radius=` rounds
  it. It sits on the line's baseline, as a word. It adds nothing to the
  narrowest width a wrapping text folds to: a wrapping Label that fills
  a Row as wide as its children is as wide as its longest word, and the
  Row as tall as the picture the Label shows.
- **A copy gives its words**, and a picture inside a link is pressed as
  the link: `[![Logo](logo.png)](https://example.com)`.
- **The host finds it.** gogo asks its `TextMeasure`:
  `find_picture(address, folder)` answers `FoundPicture::Ready { image,
  size }`, `Loading` or `Missing`, and `pictures_serial()` changes each
  time one that was loading lands or fails. TurboDot answers both. A
  measure of your own answers `Missing` unless it writes them, and every
  picture shows its words.
- **TurboDot's limits**: a file or a download of 32 MB at most; a picture
  of more than 100 million pixels is not decoded, and one of more than 8
  million, or wider or taller than 4,096, is made smaller to fit. The
  pictures of texts hold 64 MB of the GPU at most: past it, the one drawn
  longest ago that the frame does not draw lets its pixels go, and is
  decoded again from its kept file when it shows. Its size stays, so
  nothing moves.

## A long text: `Document`

A **Document** shows a long text, which stands on its line or comes from
code: a help page, a Markdown file, a log, an AI's reply that grows a few
words at a time. It is made of:

- its **text**, cut into **blocks**: a heading, a paragraph, an item of a
  list, a quote, a block of code, a rule, a row of a table; plain text is
  a block a line;
- its **statics**, the nodes its file writes inside it (a title above the
  text), which scroll with the text;
- its **text theme**, which gives its parts and its blocks their looks
  (see Text themes);
- its scroll bar.

**A long text on a Label freezes the page.** Someone opens a changelog of
10 MB on a Label. The Label lays every line out before it shows the first:
the screen stays still for seconds, and the lay-out holds about 400 MB. A
Document lays out the blocks near its view only. It guesses the height of
every other block from its letters, and lays a block out before it comes
into view. The line you look at stays where it is when a guess above it
turns out wrong.

```gogo
text_theme Reader {
    h1 font_size=28
    link font_color=#2060FF, underline=false
    code_block background=#F2F2F2
}

View readerPage {
    Document readme width=fill, height=fill, padding=12, text_theme=Reader, text=rich"""
            # Changes

            A large file opens at once. [Read more](https://example.com).

            ```sh
            cargo run --release
            ```
        """ {
        Label title text="Version 2", font_size=12
    }
}
```

- **`text=rich"""…"""` is Markdown**, read as `set_markdown` reads it. The
  indent the lines share is taken off, so a line that starts a block of code
  with three backticks may stand under the words. A key after the quotes
  (`"""/help`) translates it. `text="…"` is plain text, as `set_text`
  shows it, and `text=$help` shows a page value's.
- **It is Markdown as a `.md` file has it**: a star or a bracket that marks
  nothing is a letter (`2 * 3`), where a Label's sentence does not build. It
  names nothing of the page: `{$name}`, `{name}` and `[words](name)` are a
  Label's, and in a Document they are build error `G2041`. A link has its
  whole address, `https://…` or one of your own that `on:run_activate=`
  knows (`app:settings`).
- **A Label or a Document?** A Label for a text of some lines, a Document for
  one that scrolls, has blocks of code, or is to be selected. A text of many
  pages is easier to edit in a `.md` file, which code shows.

Code writes another text in its place (in TurboDot,
`host.ui.set_markdown(NAMES.readme, &text)`), which then stays in every
language:

```rust
let readme: NodeId = host.page.find("readme").expect("readme");
host.rt.set_markdown(&mut host.page, readme, "# Read me\n\nA long text, a block at a time.");
// A reply that arrives a few words at a time: the new words alone.
host.rt.append_markdown(&mut host.page, readme, " More words.");
host.frame(0.0);
```

- **Three calls write its text.** `set_markdown` reads Markdown, each part
  in its text theme's looks over gogo's (see "Markdown on a Label"
  above). `set_text` shows plain text, a block a line, its stars and
  hashes as letters: a log, a file of code. A tab in any text goes to the
  next of the columns 4 letters apart: exact in a font whose letters are
  all one width, and at a line's start in any. `append_markdown` adds words
  to the end: only the blocks the new words changed are laid out again.
  `replace_markdown_end` writes the last bytes of the text anew, for a line
  that changes while the text grows; the reader keeps what they selected,
  but for a selection of changed letters alone.
  The text is read before the next frame's layout, and read again when a
  part's look changes (a theme turned dark, another text theme picked).
  `rt.source_of(readme)` (in TurboDot, `host.ui.source_of(NAMES.readme)`)
  gives back its text, as written: `text_of` does not see a Document's
  text.
- **A long file is read on another thread.** Reading a text into blocks
  takes about 9 ms a megabyte on a desktop PC, and the three calls read
  it on the window's thread. `rt.text_reader(&page, readme)` gives what
  the text needs to be read: its parts' formats, a value any thread
  takes. There, `reader.read_markdown(text)` or `reader.read_plain(text)`
  reads it. Back on the window's thread, `rt.set_read_text(&mut page,
  readme, read)` shows it from the next frame, as `set_markdown` or
  `set_text` would (`set_read_text_in` takes a folder for pictures, as
  `set_markdown_in` does). In TurboDot: `host.ui.text_reader(NAMES.readme)`
  and `host.ui.set_read_text(NAMES.readme, read)`. A reader taken before
  the page's first frame has the page's looks. If the Document's looks
  changed meanwhile (a theme turned dark), the next frame reads the text
  again itself, so it never shows in old looks.
- **Code in its colors.** `reader.read_code(text, Syntax::of_file("main.rs"))`
  reads a file of code as `read_plain` does, a block a line, each word in
  the color of what it is (`syntax::CodeWord`): a keyword, a type, what is
  called, a member or a key, `if` and `return`, an annotation, a constant,
  a string, a number, a comment. gogo knows Rust, C#, C, C++, Java,
  Kotlin, JavaScript, TypeScript, Go, Swift, Python, GDScript, PowerShell,
  shell scripts, TOML, YAML, JSON, HTML and XML, CSS, WGSL, HLSL, GLSL and
  Godot's shaders, Unity's shaders, Markdown as it is written, `.gogo` and
  `.diff`; any other file is `Syntax::None`. It tells words apart by a table
  for each language (`gogo_edit::languages`) and not by its grammar: fast,
  about 12 ms for a megabyte with the reading, and now and then a word in
  the color of another kind. The language also says what Ctrl+/ and a typed
  bracket do in a Document that is typed in.
- **A large file of code shows its first screen at once.**
  `reader.read_code_start(text, syntax, 64 * 1024)` colors the first 64 KB
  alone and leaves the rest plain, which takes about 2 ms a megabyte. Show
  that, then the whole `read_code` of the same text when the thread has it:
  no line moves, as a color takes no room, and what was selected or typed
  meanwhile stays.
- **In a `.gogo` file** (`Syntax::Gogo`) the colors tell a keyword (`View`,
  `when`, `hovered`, `true`), the kind that begins a line (`Button`, a
  widget's name), a name (`copy`), a property before its `=`, a word
  after it (`center`, a handler), a `$value` or a text's `/key`, a
  `.Style`, words in quotes, a number or a color (its unit dimmed), a
  comment, the marks between (`{ , = .`).
- **The colors of code** are Godot's script
  editor's, as gogo's Godot plugin colored a file: a kind in Godot's
  engine type color, a property in its member color, a `$value` in its
  annotation color. They come from the Document's text color: Godot's
  dark theme's set for light text, its light theme's for dark text, and
  a text whose color turns is read again in the new set. They only
  paint: a colored line takes the room a plain one does. `Syntax::None`
  is `read_plain`. `Syntax::Diff` reads the lines of a change as `git
  diff` writes them: a line that starts with `+` is green, one with `-`
  red, the files' names and the `@@` lines dimmed. A Markdown block of
  code tagged with its language has these colors too.
- **What is laid out**: the blocks in view, and half a view above and
  below it. A block not laid out has a guessed height: half an em a
  letter, 1.25 ems a line. A guess above the view that is corrected moves
  the offset by as much, so nothing you see moves; a drag or a glide on
  the Document goes on from there.
- **It scrolls itself, as a List does.** Never wrap a Document in a
  `Scroll`. It takes the room its parent gives, and its statics are its
  least size.
- **`height=hug, max_height=…` makes it as tall as its words**, to the
  cap, then it scrolls: a short text that may run long, such as an error
  under a field. The hug needs its cap (G1018): with none, a text of
  megabytes would be laid out whole. Its text is laid out to the cap in
  the frame it changes, so the box is never a frame late. `bars=` takes a Scroll's words. The text is as wide with a
  bar as without one, so a reply that grows past the view is not laid out
  again when its bar shows.
- **Its statics** stack at the top, in the order the file writes them,
  with the Document's `spacing=` between the last one and the text (0.75
  em unwritten), as a Column's `spacing=` is between its children.
- **Its looks**: `font=`, `font_size=` and `font_color=` are its text's.
  The room between two blocks is its text theme's `spacing=` (0.75 em
  unwritten): a third of it between two items of a list, half as much
  again above a heading, none between two lines of plain text. A block of
  code sits on a plate (code's tint unwritten), a quote has a bar for
  each quote it is in, an item of a list has its bullet or its number in
  the room it moves in by (1.6 em unwritten), and a rule is a line: each
  in its text theme's looks.
- **A table is a grid**: a line around each cell (the text's color,
  dimmer, unwritten), 0.35 em of room around a cell's words, its head row
  bold on its `header_background=` (no plate unwritten): its text theme's
  `table` line. Each column is as wide as its widest cell's words on one
  line, when they all fit; else each is its longest word wide and they
  share the room left as each would be wider, as a web page lays a table
  out. A cell's words wrap in their column, at the column's alignment. A
  picture in a cell is made smaller to its column.
- **A link is pressed as on a Label**: the Document's `on:run_activate=`
  hears the press first, then TurboDot opens the link's address if it is
  a web page's or a mail's;
  `Runtime::link_url(&page, readme, LinkId(0))` reads it (in TurboDot,
  `host.ui.link_url(NAMES.readme, link)`).
- **What its blocks of code show**: a `template CodeBlock` holds the boxes
  that each block of code of a Markdown text shows, such as its lines with a
  button that copies them. gogo makes a copy for each block:

  ```gogo
  Document talk width=fill, height=fill, text=rich"""
          Run the tests:

          ```sh
          cargo test
          ```

          Then change the speed:

          ```rust
          let speed = 12.5;
          ```
      """ {
      template CodeBlock for_type=sh {
          Row spacing=6 {
              CodeLines
              Button copy valign=top, text="Copy", on:activate=CopyCode
              Button run valign=top, text="Run", on:activate=RunCode
          }
      }
      template CodeBlock {
          Row spacing=6 {
              CodeLines
              Button copy valign=top, text="Copy", on:activate=CopyCode
          }
      }
  }
  ```

  - **`CodeLines`** is where the code's lines go. Its width is the room that
    the boxes beside it leave, where longer lines fold, and its height is that
    of its lines. The Document still draws, selects and finds them as all of
    its words. Written once in a template, with the placement words of any box
    and `padding=`. A template with no `CodeLines` shows its boxes in place of
    the code: a chart of its numbers.
  - **`for_type=`** is the word after the three backticks. Every word of a
    language counts: `for_type=sh` serves `bash` and `zsh` too. A template
    with no `for_type=` serves each block the others leave, and one with no
    word. A block with no template shows its lines.
  - **A handler gets the block**: `Handler::RunCode(code)`, a
    `gogo_ui::CodeBlock` with `code.language` (`sh`, as the text has it),
    `code.info` (the words after the language on that line), `code.text` (its
    lines, with no line end after the last) and `code.row` (its boxes). Two
    templates may name one handler, as `CopyCode` here.
  - **Code reaches the boxes of that block by `code.row`**: the build names
    each template in `NAMES` by its Document and its word, `talk_sh_code` and
    `talk_code` here, and `NAMES.talk_sh_code.at(code.row).copy` is the Copy
    button of the block that was pressed. Code finds a box by its place in the
    template, so a saved file that puts another box before one with a name, or
    takes that one out, needs a rebuild.
  - **`on:change=`** on the template's line says that a block came into view
    for the first time, or has another text than before, as in a reply that
    grows: `template CodeBlock for_type=chart, on:change=ChartChanged { … }`.
    The handler gets the block, and what it writes shows in the same frame.
  - **The boxes have the plate less its padding** (`code_block padding=` of the
    text theme), and the block is as tall as they are. A box that opens under
    the lines makes that block taller.
  - **A block keeps its copy** while the text has it: what code or the reader
    did to its boxes is there when the block comes into view again.
  - **A block that is a link has no template**: a press anywhere on it is the
    link's.
  - The mistakes are build error `G9023`. A test finds a block's boxes with
    `Runtime::code_block_row(&page, talk, 0)`.
- **Boxes in place of an item's bullet**: a `template Bullet` holds what an
  item of a list in a Markdown text shows where its `•` would be, such as a
  dot in a color, a picture that plays, or a button:

  ```gogo
  Document talk width=fill, height=fill, text=rich"""
          - [worked] Build it
          - [running] Run the tests
      """ {
      template Bullet for_type=running {
          Image 12x12, source="res://ring.svg", is_playing=true, halign=right, valign=center
      }
      template Bullet for_type=worked {
          Circle 8x8, color=#3FB950, halign=right, valign=center
      }
  }
  ```

  - **The text names it**: an item that starts with the name in square
    brackets, `- [worked] Build it`, shows those boxes, and its words
    without the name. Only a name that a template of this Document has
    counts. In any other place, and on GitHub, `[worked]` shows as words.
  - **`for_type=`** is the name: small letters, digits and `_`. Not `x`:
    `- [x]` is a task that is done. A template with no `for_type=` is every
    other bullet of the text. Tasks keep their Check, and items of a
    numbered list their number.
  - **The boxes have the room of a bullet**: as wide as the list's words
    move in (`list indent=` of the text theme), less the gap before the
    words, and one line high. With `halign=right, valign=center` they stand
    where a bullet does. Larger ones cover what lies beside them.
  - **A wide bullet** says how wide it is on the template's line, in epx:
    `template Bullet for_type=running, width=72 { … }`. The words of its item
    start right of it. Those of other items stay, and so does what is under
    the item in the list. A box higher than the line reaches over it and
    under it, and moves nothing.
  - **Code writes the name by its type**: the build writes `enum Bullet {
    Running, Worked }` beside the page's `NAMES`, and
    `format!("- {} Build it", Bullet::Worked)` gives `- [worked] Build it`.
    A name that no template has does not build. In the code of a widget,
    the widget's name comes first: `ChatBullet`.
  - **A handler gets the item**: a `gogo_ui::BulletItem` with `item.bullet`
    (`worked`; empty for one that names none), `item.text`, and `item.row`, by
    which code reaches the boxes of that item:
    `NAMES.talk_failed_bullet.at(item.row).again`.
  - **Code that draws in a bullet as time goes on** finds those in view with
    `host.ui.rows_in_view(NAMES.talk_running_bullet)`: the row of each, from
    the top down. It is the same for a `template CodeBlock`.
  - gogo makes a copy for each item in view. An item keeps its copy while it
    is in view, so a ring turns on as the text around it grows, and out of
    view it asks for no frame.
  - The mistakes are build error `G9023`. A test finds an item's boxes with
    `Runtime::bullet_row(&page, talk, 0)`.
- **The reader selects its words with the mouse**: a press and a drag.
  A double click selects a word, a triple click its block (in a table,
  its cell), a shift click moves the selection's end there. Two quick
  clicks on two places are two clicks (`DeadZone::SecondPress`). A drag
  past an edge of the text scrolls it, and the selection
  follows. The mouse's drag selects; the wheel and the bar scroll.
- **With a finger, a drag scrolls.** A finger held still on a word for
  half a second selects it, shows a handle under each end of the
  selection, and raises the edit bar with Copy and All. Drag a handle to
  move its end. A tap on the text drops the selection.
- **A pressed Document has the keyboard**: Ctrl+A selects its whole
  text, Ctrl+C copies it, and Escape (the back key on a phone) drops the
  selection before it goes back. A copy gives the words as they show: no
  stars and no bullets, a line break between two items of a list, two
  lines of plain text or two rows of a table, a tab between a row's
  cells (a spreadsheet takes a table pasted as one), an empty line
  between other blocks. Up and Down scroll it a little, Page Up and Page
  Down a view, Home and End to its ends; one that shows whole leaves the
  arrows to go to the next box. A text that is typed in has them for its
  caret.
- **`selection_color=`** paints the highlight; unwritten, the text's
  color at a quarter, which shows on a light page and on a dark one.
- **A long line of plain text or code goes on past the right edge**, and the
  text scrolls sideways: with the bar at the bottom, the wheel with Shift, a
  finger, Left and Right. The lines' numbers and the statics stay in place.
  **`wrap=true`** folds such a line at the Document's width. Code can turn it
  while the text shows, and what is at the top stays there
  (`host.ui.runtime.set_prop(NAMES.file, prop::WRAP, true)`). Markdown always
  folds, whatever the word says.
- **A line of more than 6,000 letters** (a file made small, a picture written as
  letters) is shown in rows of about 4,000, so it opens and is typed in as fast
  as any other. Only the first row has the line's number. The text and a copy
  have no line end there.
- **`line_numbers=true`** shows each line of a plain text (`set_text`,
  `TextReader::read_plain`) with its number at its left, dimmed, on the
  line's first row, in a margin as wide as the largest number: the words
  move right by it, and a press, a selection and its highlight follow
  them. A Markdown text has no lines to number and shows none.
- **`caret_line_color=`** marks the line the caret is on, in a text that is
  typed in (`editable=true`): this color behind it, from its words to the
  box's right edge, and its number in the text's own color. With many
  carets, each one's line, and with words selected the line where the
  selection ends. Unwritten, none is.
- **`scroll_past_end=true`** lets the text scroll on past its end, as a
  code editor's does, until its last line is at the top of the view (of a
  Markdown text its last block): the line a person works in can be in the
  middle of the screen. For a Document with a height of its own
  (`height=fill`). Without it the last words stop at the bottom, as a
  chat's should.
- **Code highlights places of the text** with
  `Runtime::highlight_places(node, &places)`, each place a range of the
  text it wrote, as `select_places` takes one: every place a search
  found, at once. Their words show over `highlight_color=`; unwritten,
  the selection's color at half its strength, so a place both
  highlighted and selected shows stronger than the others. They stay
  until the next call (an empty list takes them away) or a new text.
- **The colors a text of code says, shown in it**:
  `Runtime::show_colors(node, Some(colors))`. Each color has a thick bar of
  it under its letters, its opacity with it, and one written out (`#5B8CFF`,
  `red`) has its letters in that color too, where it reads well on the
  Document's background; a dark gray on a dark page keeps the look of a
  number. A `$name` keeps its own look and gets the bar. The letters stay in
  their places, so a list lined up by hand stays lined up. `colors` is
  yours: the trait `ColorsInLine` is asked which colors a line holds, so
  this works for any language. `Compiled::written_names` has one for `.gogo`
  (`colors()`). Call it again when a name stands for another color; only the
  lines that say it are drawn again.
- **A link for a while.** `Runtime::letter_at(..)` says which letter of the
  text shows at a point, and `Runtime::link_place(node, Some((places, link)))`
  makes letters a link: a line under them, the hand over them, and a press
  sends `on:run_activate=` and moves no caret. `None`, or an edit of the text,
  takes it away. In TurboDot `host.letter_at(NAMES.code, at)` with
  `host.device.mouse_at()` and `host.device.mods()`, in `Page::frame`: so
  Storvald makes the name under the mouse a link while Ctrl is held.
- **A box at a word.** `Runtime::lone_caret(node)` says where the caret of a
  text that is typed in is, and `Runtime::place_box(..)` where a place of the
  text shows, as high as its row, `None` out of view. In TurboDot
  `host.ui.lone_caret(NAMES.code)` and `host.place_box(NAMES.code, place)`,
  in `Page::after_layout`: so Storvald puts the list of words that fit under
  the word typed.
- **A picture alone in its paragraph is a block**, as wide as the text at
  most, where its text theme's `picture halign=` puts it (left
  unwritten). Its height is guessed from its size once known. One that
  loads shows its words; when it lands its block is laid out again, and
  what you look at stays still. A picture among words sits in its line
  (see Pictures in Markdown).

Code reads the selection (in TurboDot, `host.ui.selected_source(NAMES.readme)`):

```rust
host.tap(readme, 1.0);
host.input.key(&mut host.page, &mut host.rt, host.kept.frame(), &FixedAdvance, Key::Char('a'), Mods::CTRL);
host.frame(0.0);
let places: std::ops::Range<SourceByte> = host.rt.selected_places(readme).expect("the whole text");
assert_eq!(places, SourceByte(0)..SourceByte(54));
assert_eq!(host.rt.selected_source(readme), Some("# Read me\n\nA long text, a block at a time. More words."));
assert_eq!(host.rt.selected_words(&host.page, readme).as_deref(), Some("Read me\n\nA long text, a block at a time. More words."));
```

- **`selected_places`** gives where the selection starts and ends in the
  text code wrote: each end a `SourceByte`, a byte of that text. A
  selected **bold** word starts after its stars and ends before them.
- **`selected_source`** gives that text as written, marks and all: what
  code quotes or hands on. **`selected_words`** gives the words as they
  show: what a copy puts on the clipboard. In TurboDot, code puts any
  text there with `host.platform.copy_text(&words)`.
- **A picture pasted into a field** (Ctrl+V with a screenshot on the
  clipboard) goes to the field's page: `Page::picture_pasted(host, picture)`.
  `picture.png()` makes a PNG file's bytes of it, on a thread.
- **Files dropped on a page**, or copied in Explorer and pasted into a
  field of it, come to `Page::files_given(host, &files)`, which returns
  whether the page takes them. On Windows a drop goes to the page under
  the mouse, elsewhere to the page with the keyboard. Read the files on a
  thread.
- **A new text keeps the view still** when the words at its top are in
  the new text too: lines that came or went above them move nothing you
  look at. That is a file another program saves while you read it.
- **The places stay while a reply grows** (`append_markdown`); a new
  text (`set_markdown`, `set_text`) drops the selection.
- **`on:select=`** hears each change of the selection, in the frame
  that made it: a click, a drag, a key, code. A click selects nothing,
  and **`selection_start`** still says where it put the selection: the
  line the reader clicked. Storvald outlines the boxes a line of a
  `.gogo` file makes with it.
- **`select_places(node, places)`** selects a part of the text from
  code and brings it into view: where it shows, when it shows whole,
  else a third down from the Document's top. Storvald shows the line
  that wrote a box picked in a page with it.
- **`find_words(&page, node, words)`** gives every place where the text
  shows `words`, big and small letters taken as the same: what a find bar
  hands to `highlight_places`, and one of them to `select_places`. In a
  Markdown text only what a reader sees is found, not a link's address.
  `None` for one written since the last frame: ask again in
  `Page::after_layout`. In TurboDot: `host.ui.find_words(NAMES.readme, words)`.
- **`keep_view_still(node)`**, called as code writes a new text, leaves what
  shows where it is. Without it a Document that is at its end stays at its
  end: a part that unfolds under a press would move up, out of view.
- **`place_at_top(&page, node)`** says which place in the text shows at the
  top of the view, and **`set_place_at_top(node, place)`** scrolls there at
  the next frame: the same part of a file as it reads and as it is written,
  where a program's last run left it, or where a reader who goes back to a
  page was (`set_scroll` is held to the length of the text before). In
  TurboDot:
  `host.ui.place_at_top(NAMES.readme)`.
- **Errors**: a `Run` is G2028 (its parts' looks are its text theme's);
  `text=` that names something of the page, in a `when` or in a row of a
  `repeat` is G2041; `on:hover=`, `on:wheel=` and `on:pointer=` are G0072, as
  on a Scroll.
- **Not built yet**: a file of gigabytes (docs/todo-richtext.md, RT7).

### A text to type in (`editable=true`)

A `Document` with `editable=true` is a code editor: a press puts a caret
in its text, and the keys are VS Code's on Windows.

```gogo
View filePage {
    Document file width=fill, height=fill, padding=12, line_numbers=true,
        editable=true, on:edit=edited, text="lives = 3\nspeed = 12"
}
```

- **It types in plain text and in code** (`set_text`,
  `TextReader::read_plain`, `TextReader::read_code`), and a Document
  nobody wrote a text on is an empty one. One that shows Markdown is
  read, whatever the word says: its stars do not show.
- **A key changes one line.** The line it was typed in is read, colored
  and laid out again, and no other: a letter takes 0.2 ms in a file of
  1 MB on a desktop PC, its frame with it, and 2.4 ms in one of 8 MB.
  Until the first press nothing is made for it: a file opens as fast as
  one to read.
- **Its keys**:

| What | Keys |
|---|---|
| move by letters, words, rows; to the row's ends, the text's ends | arrows, Ctrl+Left and Ctrl+Right, Home (the first letter, then the line's start), End, Ctrl+Home, Ctrl+End, Page Up, Page Down; with Shift each selects |
| delete a letter, a word, a line | Backspace, Delete; with Ctrl a word; Ctrl+Shift+K |
| a new line that keeps the indentation; one under, one over | Enter; Ctrl+Enter; Ctrl+Shift+Enter |
| indent, and back | Tab, Shift+Tab, Ctrl+], Ctrl+[: the file's own tabs or spaces |
| undo, redo; the carets where they were | Ctrl+Z; Ctrl+Y or Ctrl+Shift+Z; Ctrl+U |
| copy, cut, paste | Ctrl+C, Ctrl+X, Ctrl+V; with nothing selected the whole line |
| move lines, copy lines | Alt+Up, Alt+Down; Shift+Alt+Up, Shift+Alt+Down |
| more carets: where you click, above or below, at the next same word, at all of them | Alt and a click; Ctrl+Alt+Up, Ctrl+Alt+Down; Ctrl+D; Ctrl+Shift+L |
| a selection more in one row; dragged to another row, a box of carets from where you press | Alt and a drag |
| a selection more over many rows | Ctrl+Alt and a drag |
| a box of carets from the caret there is | Shift+Alt and a click or a drag |
| one caret again, then nothing selected | Esc |
| the whole line, the whole text | Ctrl+L, Ctrl+A |
| comment lines in and out; the matching bracket | Ctrl+/; Ctrl+Shift+\\ |

- **Brackets and quotes** of the text's language close by themselves, are
  typed over, go together, and go around what is selected. Plain text has
  none.
- **The bracket at the caret** and the one it belongs to have a frame around
  them, in plain text too.
- **Lines that move** (Alt+Up, Alt+Down) into a pair of brackets go a level
  deeper, and out of one a level back. Plain text and Markdown keep their
  spaces.
- **A key brings its caret into view** sideways too, with two letters or so
  beyond it. In a line of more than 6,000 letters, End goes to the end of the
  row, and a box of carets counts each row.
- **Tab stays in the text.** The keyboard leaves by the mouse or by code
  (`Input::focus_on`). A page's own shortcut comes first
  (`Page::shortcut` in TurboDot): Ctrl+F is the page's to take.
- **`on:edit=`** hears each change a person makes, at the key. The event
  holds no text, as an `Input`'s does: a file of megabytes would be copied
  at each letter. `source_of` has it, with the letter just typed in.
- **`on:change=`** says that the typing is over: the keyboard left the
  Document, by a press elsewhere, a key of a Tabs or code, and its text is
  another than when the keyboard came. A program saves the file there.
- **The carets** are drawn in the text's color while the Document has the
  keyboard, and do not blink: a still page draws no frame. A key brings
  the caret added last into view. One that moves it to another row keeps
  four rows in view beyond it, on the side it goes to (fewer in a low
  view): with Down the text scrolls while four lines still show under the
  caret. A letter typed in the view's last row moves nothing.
- **A finger** puts the caret with a tap and selects a word when it is held;
  the edit bar then has Cut and Paste too.
- **Letters that are composed** (Japanese, an accent typed before its
  letter) show at the caret with a line under them, and the system's list
  of choices shows beside it.

Code changes the text beside the person:

```rust
host.rt.mark_saved(readme);
host.rt.edit_text(&host.page, readme, [(SourceByte(5)..SourceByte(8), "1"), (SourceByte(14)..SourceByte(17), "2")]).expect("places of the text");
assert_eq!(host.rt.source_of(readme), Some("line 1\nline 2!"));
assert!(host.rt.is_changed(readme), "since it was saved");
host.rt.undo(readme);
assert!(!host.rt.is_changed(readme));
```

- **`edit_text`** changes places of the text, in any order, as one step of
  undo: the carets stay at their letters, what is in view stays still, and
  no `on:edit=` is raised. Two places that overlap are an `EditError`, and
  change nothing. In TurboDot: `host.ui.edit_text(NAMES.file, edits)`.
- **`undo` and `redo`** go through the person's changes and code's alike.
- **`is_changed`** says whether the text is another than when code wrote
  it or at the last **`mark_saved`**: typed and taken back, it is not.
- **`set_text` and `set_read_text` start over**: another text, one caret
  at its start, no undo.
- **Not built yet**: typing in Markdown as it reads, folding away a part of a
  file, and a phone's on-screen keyboard (a keyboard with keys types).

The tour's text page (`examples/tour/ui/text_page.gogo`, opened from the
list of `cargo run --example tour`) shows all of this at work:
a sample with every part, a text theme with a dark look of its own, a
reply that arrives a word at a time, and a quote of the selection.
COOKBOOK.md has a recipe for each.

You can now show a Markdown file of megabytes, a log that grows, or an
AI's reply word by word, with the first lines on screen at the next
frame, and let the reader select and copy what they read.

## Host API (the `gogo-ui` crate)

gogo does the middle of a UI. The program around it — the **host** —
compiles the pages, feeds them touches and time, and paints the draw list.
The Rust examples here are cut from `docs/examples/host_tour.rs`, a
program the tests compile and run.

**Compile.** A shipping app compiles its pages at build time:
`gogo_ui::build_pages(dir, out, BuildOptions::new(res_root))`, called from
`build.rs`, turns every `.gogo` page in a folder into one Rust file. Per
page it holds a module with `PAGE`, `NAMES` (every named node, a Surface
with the type of its `draw=`), the enum
`Handler`, and the enums `Arrangement`, `Anim`, `Theme` and `TextStyle`
where the page declares arrangements, anims, theme values or styles that
give text a look; for the whole build,
`KEYS` with `enum Key`, the embedded `IMAGES` and `FONTS`, and the
atlases. `IMAGES` and `FONTS` are statics: a program holds each file's
bytes once, however many of its crates name the tables. A page with an
error fails the build. The file names each font and picture by its full
path on the PC that built it. A file that is checked in sets
`embed_paths: EmbedPaths::FromCrate`: each path then starts at the folder
of the crate that includes the file (`CARGO_MANIFEST_DIR`), so the file
reads the same on every PC. TurboDot's `turbodot::build::pages_to_check_in`
writes such a file for a crate with no build script. While a program runs
(tests, tools, hot reload) `compile` does the same from text:

```rust
pub fn compile_page(source: &str) -> Option<(Page, Keys)> {
    // The second argument reads the files that `uses "..."` lines name.
    // This page names none.
    let compiled: Compiled = compile(source, &|_| None);
    for d in &compiled.diags {
        // One line, the place first: `page.gogo:3: error G2001: ...`.
        // This text has no file, so the page is named here.
        eprintln!("{}", d.to_text("page.gogo"));
    }
    if has_errors(&compiled.diags) {
        return None;
    }
    Some((compiled.page, compiled.keys))
}
```

**Keep a page on screen.** These travel together:

```rust
pub struct Hosted {
    pub page: Page,
    /// Everything that changes while the page lives: states, scroll
    /// positions, running animations, what code wrote.
    pub rt: Runtime,
    /// The touch and key machine: it turns raw touches into events.
    pub input: Input,
    /// Where every node sat in the last frame, and how it looked.
    pub kept: KeptFrame,
    /// The last frame's draw commands, in paint order.
    pub draws: Vec<Draw>,
    /// The screen in epx.
    pub screen: RectEpx,
}
```

**A frame.** Time moves, then the page is laid out and its draw list
filled; only what changed is redone:

```rust
    pub fn frame(&mut self, dt: f32) -> bool {
        let mut moving: bool = self.rt.tick(&mut self.page, dt);
        if self.kept.is_laid_out() {
            moving |= self.input.tick(&self.page, &mut self.rt, self.kept.frame(), dt);
        }
        // Lays the page out and fills `draws`. `FixedAdvance` measures
        // text as if every letter had one width; a real host passes its
        // own `TextMeasure`.
        self.kept.frame_retained(&mut self.rt, &mut self.page, self.screen, &FixedAdvance, &mut self.draws, None);
        moving | self.rt.is_moving()
    }
```

It returns whether anything still moves. A host that stops its frame loop
when nothing can change (to save battery) asks this before it parks, or a
glide freezes mid-flight until the next input.

**A touch** goes in, events come out:

```rust
    pub fn touch(&mut self, phase: Phase, x: Epx, y: Epx, t: f64) -> EventList {
        self.input.touch(&self.page, &mut self.rt, self.kept.frame(), &FixedAdvance, Touch { phase, at: PointEpx { x, y }, t, id: 1, ..Touch::PLAIN })
    }
```

**The calls**, by what they are for (`rt` is the page's `Runtime`):

| Call | Purpose |
|------|---------|
| `rt.play` / `stop` / `is_playing` / `take_finished` (and the `_id` forms) | Animations (see Animations, Playing). |
| `rt.play_in` / `stop_in` / `is_playing_in`, `page.anim_in` | An anim of one widget instance (`<Widget>Anim`); each instance plays its own copy. |
| `rt.go` / `toggle` / `go_instant` / `arrangement_is` / `arrangement_settled` | Arrangements — flip the standing pose (`Arrangement::Base` = the declarations). |
| `rt.go_in` / `toggle_in` / `go_in_instant` / `arrangement_in` (and the `_id` forms) | The arrangement of one widget instance (`<Widget>Arrangement::Base` = none on). |
| `rt.take_settled_arrangements(&page)` | The flips that have landed since the last call, as the events `on:arrangement_settled=` lines hear. For a host with no `turbodot::Program` (a `Program` asks for its pages): once a frame, after the layout. |
| `rt.set_screen(&page, orientation, class)` | Names the screen's orientation and size class; every `when screen.*` re-poses at once. |
| `rt.safe = EdgesEpx::new(l, t, r, b)` (then `rt.dirty = true`) | Safe-area insets in epx; every `safe` padding and margin follows. |
| `rt.set_shows_ads(true)` | The program shows ads now: every `AdBanner` box takes its banner's room. False (what a page starts with): each is gone. |
| `rt.set_ad_loaded(&page, ad_banner, true)` | An ad is loaded in that `AdBanner` box: its `ad_loaded` state, which `when ad_loaded` in its block reads. |
| `rt.set_theme_variant(&page, name)`, `rt.theme_color`, `rt.theme_number` | Switch the theme variant; read a theme value from code. |
| `rt.set_accent(&mut page, color)` | Shows all that says `accent`, and gogo's own controls and marks, in `color`; `None`: in the file's. In TurboDot `host.nav.set_accent(color)` for every page, `host.ui.set_accent(color)` for one that differs. |
| `rt.set_locale`, `rt.translate`, `rt.set_key`, `rt.set_text`, `rt.text_of` | Languages and texts (see Translations). |
| `rt.set_rich` / `append_rich` / `rich_of` | A Label's rich text: letters in runs of formats (see "Rich text from code"). |
| `rt.style_format` | The format a style of the page gives text, as it is now: a copy. A rich text that follows the theme names its style, `TextFormat::of_style` (see "Rich text from code"). |
| `rt.set_theme_text(&mut page, Theme::name, "…")` | Writes a page value's text: every sentence's `{$name}` and every `text=$name` shows it from the next frame (see "Rich text in a `.gogo` file"). |
| `rt.set_prop` / `set_prop_instant` / `clear_prop` | Write a property from code through its typed key (`prop::WIDTH`): sliding by its `transition`, at once, and taking the write back. See "Properties from code". |
| `rt.set_prop_raw` / `set_prop_raw_instant` | The same two writes for a property with no typed key, given as gogo stores it (`PropKey`, `Value`). |
| `rt.set_font(page, node, &key)` / `clear_font(node)` | Write a node's font from code, and take the write back. `key` is a `FontKey`: a text engine hands one out for a face it holds (`gogo-text`'s `add_face`, `add_system_face`, `face_key`), so a text no face is under cannot be written this way. `key.styled(is_bold, is_italic)` is the same face in bold or italic: a variable font file's own where it has them, else drawn (the regular letters thickened, or skewed). |
| `rt.set_visibility` | Write one of the three `visibility=` words: `Visibility::Visible`, `SpaceOnly` (the room kept, nothing drawn), `Gone`. |
| `rt.set_visible`, `rt.show` | Show or hide a node. Both play its `on:show`/`on:hide` anims: `show` at once, `set_visible` on the next frame. |
| `rt.set_state(node, DISABLED, on)`, `rt.has(node, SELECTED)` | Flip or read a state bit. |
| `rt.force_states(node, HOVERED \| HELD)`, `rt.forced_states(node)` | Hold states on a box that the mouse, a finger or a key cannot take away (a tool that shows a box pressed with no mouse on it); `0` lets them go. |
| `rt.set_value(&mut page, root, v)`, `rt.set_custom` / `custom` | A widget's value (its `$value`); a widget's own declared states (`state`). |
| `rt.set_items` / `set_item` / `items` / `item_key` / `row_of`, `rt.set_selected` / `selected_keys` | A repeat's rows (all, or the one with an item's key), the row a node is in, and a List's selection (see Repeat, List). |
| `rt.set_scroll` / `scroll_of` / `scroll_into_view` | A Scroll's position. |
| `rt.save_layout(&page)` / `restore_layout(&page, &saved)` / `reset_layout(&page)` | What the person changed of the page's layout, as one value (`SavedLayout`): the size of each pane they dragged with a `Splitter`, by the pane's name, and the places, sizes and picked panes of each `Dock` they changed, by the Dock's. `restore_layout` before the first frame opens the page as it was left, with one layout; what the value does not name goes back to the file's size, and so does all of it with `reset_layout`. A pane the file has no more, or whose number the file made a `fill`, is left out. With the feature `serde` (TurboDot turns it on) it is written as plain words: `{"files":{"width":312.0}}`. |
| `rt.row_at_top(&page, list, rects)` / `set_row_at_top(&page, list, &at)` | Where a List or a Tree is scrolled to, as its first row in view (`RowAtTop`: the row's key, and how much of it is over the top edge). It shows the same rows after items above came, went or grew, and at a program's next start. On TurboDot: `host.ui.row_at_top(NAMES.files)`. |
| `rt.play_entrances(&page)` | Plays each visible node's `on:show` once, when the page first shows. |
| `rt.play_page_slot(&page, slot, pressed_at)`, `rt.is_page_slot_playing`, `rt.end_page_slots_now(&mut page)`, `rt.rest_page_slots()` | One slot of the page's `page_transition` (`PageSlot::ForwardEnter`, `ForwardExit`, `BackExit`, `BackEnter`): played, asked about and taken to its end by a host that opens and closes pages. `pressed_at` is where the person pressed, for `order=from_tap`. `rt.must_page_slot_complete_first` says whether the other page waits for an exit slot. `rt.set_page_transition(&mut page, turns::PageTransition::Feather)` picks another block the page sees: the build writes the enum once for a file of blocks, in a module named as the file, and a page's own blocks are in the page's module. One of gogo's own is `OwnPageTransition::Feather`, on any page: the page takes a copy of the block the first time. `rt.set_page_transition_tuning(PageTransitionTuning { stagger_scale, field_of_view_deg })` is for a tool's sliders, on top of every block's numbers. |
| `rt.is_on_show_playing(&page, node)`, `rt.is_on_hide_playing(&page, node)` | Whether the anim of the node's own `on:show=play(…)` or `on:hide=play(…)` plays now. A node that is hidden stays drawn while its `on:hide` plays. |
| `gogo_ui::drawn_shift(&page, frame, node)` | How far anims moved a node together with the nodes it sits under, and how see-through they are together. For what a host draws in a node's rectangle: a picture, another page. |
| `rt.is_root_posed_by_host = true`, `rt.root_pose()` | The host draws the root's `translate.x`, `translate.y` and `opacity` anim lanes itself: it reads them here and moves the page's finished picture. The page is then not laid out or drawn again while only they move (a page that slides in). While an anim has such a lane the look has it at rest, so the anim's value replaces what was written on the root, as on any node. A touch meanwhile lands where the page is laid out. |
| `input.touch` / `key` / `wheel` / `hover` | Feed input; `touch`, `key` and `wheel` answer with the events they caused, `hover` only sets `hovered`. |
| `input.zoom(&page, &mut rt, frame, at, by)` | The person zooms at a point (`ZoomBy::Notches(n)` of the wheel, `ZoomBy::Factor(f)` for two fingers on a touchpad, `ZoomBy::Reset`): the box there with an `on:zoom=` line hears it. No event: nothing there zooms, and a host scrolls. TurboDot does it all. |
| `rt.set_outer_zoom(zoom)` | The page is shown in a zoomed box of another page: all of it is as much larger. A host that shows pages in a `ChildPage` calls it. TurboDot does. |
| `rt.set_dock_strips(&page, dock, key, value)` / `set_dock_strips_instant` | Writes a property on every strip of tabs a `Dock` makes, later ones too. |
| `Event::on(&page, node, kind)` | An event made in code (a test's tap, a host handing one on), with the action the file wires to it, as the input gives it: a widget's routing reads that action, so an event made with none raises none of the widget's signals. |
| `input.register(behavior)`, `input.focused()`, `input.focus_on` | A host's own input behavior; who has keyboard focus; move it. |
| `gogo_ui::hit(&page, frame, at, any)` | The node under a point of the last frame. `gogo_ui::hit_under_splitters(&page, frame, at, any, reach)`: the same with no place beside a `Splitter` counted, for the wheel over a scroll bar that runs along one. |
| `input.set_double_click_time(time)` | How far apart two presses of the mouse may land and still be a double click: the person's own setting in the system. Half a second until said. A host says it before a press; TurboDot does (`DeviceFacts::double_click_time`). A finger's two taps keep gogo's own time. |
| `gogo_ui::boxes_at(&page, frame, at, &mut out)` | Every box drawn at a point of the last frame, the one on top first: those that take no input too, and none hidden or cut off there. A tool that picks boxes with the mouse goes from one to the next with it. |
| `gogo_ui::shows_itself(&page, frame, id)` | Whether a box shows something of its own: words, a picture, a control, a plate or a border. False for one that only places others (a `Layers` that covers the page to hold a button in its corner) and for one that is see-through. A tool that picks boxes with the mouse starts with the top one that does. In a page: `host.ui.shows_itself(id)`. |
| `gogo_ui::input_boxes(&page, frame, &mut out)` | Every box that a press or the wheel lands on, lowest first: a Button, a list, a Panel with `interactive=true`, a Label with a link. Not one that is hidden. In a page: `host.ui.input_boxes(&mut out)`. |
| `gogo_ui::drawn_box(&page, frame, id)` | Where a box is drawn, as an anim moves it, and what the lists it is in leave of it (`DrawnBox { rect, clip }`); `None` for one that is gone or cut off whole. For a tool that draws over a box. |
| `rt.set_picture(surface, key)` | Shows a picture of the host's picture table in a `Surface draw=picture`. `NO_IMAGE` shows nothing. |
| `rt.next_surface_to_draw()`, `page.write_surface(ask)` | After `frame_retained`, until the first returns `None`: takes a `Surface draw=commands` whose commands the code must write (it first shows, has a new size or zoom, or had `surface_changed`), and starts its commands anew to write: `out.width()`, `out.height()`, `out.zoom()`, `out.draw(..)`, `out.text(..)`. |
| `rt.surface_changed(&mut page, surface)` | Says what a `draw=commands` Surface shows is out of date: the next frame asks for its commands again. |
| `page.surface_commands(node)` | A Surface's commands as written last. A renderer reads them where it meets `Draw::Surface { rect, surface, alpha }` in a draw list, and draws each moved by the rect's corner and faded by `alpha` (`Draw::posed`). `gogo-wgpu` does. |
| `PictureSurface::find(&page, name)`, `CommandSurface::find`, `GpuSurface::find` | A Surface of a page compiled while the program runs, by its name and its `draw=`. A built page has its Surfaces in `NAMES`. |
| `Draw::GpuSurface { rect, surface, alpha, brightness }` | The place of a `Surface draw=gpu` in a draw list. A renderer makes the program's own draw calls there. `gogo-wgpu`: `UiRenderer::render_with(&mut pass, &mut \|place, target\| ..)` calls the host once for each, with the viewport and the scissor set on the pass `target.pass()` hands out (`SurfacePlace`: `rect_px`, `visible_px`, `epx`, `target_format`, `depth_format`, `has_depth`, `is_of(&page)`); plain `render` is for a host with no such Surface. A Surface that is turned, faded (`alpha`) or darkened (`brightness`) is shown by a texture the code draws into first: the host calls `UiRenderer::render_surface_pictures(&device, &mut encoder, &mut \|place, target\| ..)` after `prepare_pages` and before its pass; the texture is made at the first `target.pass()`. A host that repaints only what changed (`fill_frame_cells`, `render_parts`) first says what each Surface's code draws: `UiRenderer::ask_surface_contents(&mut \|place\| ..)`, the same `ContentId` as before for the same drawing. |
| `rt.drop_mark(&page)` | The mark of a tab that is dragged, as one draw command, or `None`. A host draws it last, over the page and over the pages it shows in this page's boxes. TurboDot does. |
| `input.cancel_drag(&mut rt)` | Puts back what a pointer drags: a tab, or the bar of a `Splitter`. A host asks it when Escape is pressed, before it goes back a page; it answers whether something was dragged. TurboDot does. |
| `input.note_dock_use(&page, &mut rt, node)` | Says that the person uses the pane of a `Dock` that `node` is in. A host calls it when the press went to a page shown in a box of this one, and hands the page the events it returns: the Dock's `change` when another pane is in use now. TurboDot does. |
| `input.hide_top_popup(&page, &mut rt)` | A back request, asked before the page's code: hides the topmost `Popup` that shows, by ending what shows it (a Check is unchecked, a write from code is written back). Returns the events of what it did (the Check's `on:change=`), or `None` when it hid nothing and the request is the page's. gogo has no back key: the HOST calls this. TurboDot does, in `Program::back`, and then calls `Page::back_closed_popup` in place of `Page::back`; a page closes a menu after a pick with `host.ui.set_checked(check, false)`. |
| `input.menu_key(&mut page, &mut rt, frame, key, mods)` | A key, offered to the page's `Menu`s alone: an open one takes every key, and with none open the `keys=` of an item do what it does, for the node that has the keyboard. `None`: no Menu took it. `input.key` asks here too; a host asks first that has uses of its own for some keys (Ctrl+C copies). `rt.is_menu_open()` says whether one shows, `rt.close_menu()` closes it: a window that loses the keyboard does. |
| `Input::opens_menu_at(&page, &rt, frame, at)` | Whether a right click there, or a finger held still, opens a `Menu`. For a host with several pages, which hands a press to the page that has a use for it. |
| `input.select_letters(&page, &mut rt, 0..4)` | Selects these letters of the `Input` that has the keyboard, for a field that opens with a name to type over. On TurboDot `host.ui.select_letters(0..4)`, after `host.focus(…)`. |
| `input.select_all(&page, &mut rt)` | Selects all text of the `Input` or the `Document` that has the keyboard, for a field that opens with old words in it. On TurboDot `host.ui.select_all()`, after `host.focus(…)`. |
| `rt.mouse_capture()`, `rt.set_capture_mouse(surface, bool)`, `input.captured_mouse(&page, &mut rt, frame, surface, at, what, buttons, t, mods)` | The Surface of a page whose `capture_mouse=` is true, as the last frame found it; the word written from code; and what a captured mouse did (`CapturedMouse::Move { dx, dy }`, `Press(phase)`, `Wheel { notches }`), handed to that Surface. gogo has no window: while `mouse_capture` names a Surface, its page is the top one and the window has the keyboard, the HOST hides the cursor and holds it, and hands the mouse's own moves on. TurboDot does: `Program::is_mouse_captured()`, `captured_mouse_moved(dx, dy, t, mods)` and `set_window_focused(bool)` for a host with its own window, and `start`'s window by itself; a page writes the word with `host.ui.set_capture_mouse(surface, bool)`. |
| `ui::HAS_DEPTH_SURFACE`, `page.has_depth_surface()`, `page.is_depth_surface(node)` | Whether a `Surface` of the build (of one page; this node) says `depth=true`. `gogo-wgpu`: a host hands `UiRenderer::new(&device, target_format, depth_format)` its depth buffer's format when the constant is true and `None` when it is false, and gives its pass a depth buffer of that format, cleared to 1.0 when the pass starts. TurboDot does both by itself (`turbodot::DEPTH_FORMAT`, 32-bit float). |
| `reload::Reloader` (`open`, `refresh`), `reload::Sources` | Hot reload (below). |

Options the compiler takes from the host (`CompileOptions`): `behaviors`
(its own input behaviors), `require_keys` (every displayed string needs
a translation key).

**Hot reload.** With the cargo feature `hot-reload` on, a page follows
its `.gogo` file while the program runs: save the file, and the page on
screen changes within a quarter of a second, its state kept. A host
makes one `Reloader` and calls it in three places:

```rust partial
// Cargo.toml, for development builds only:
//     gogo-ui = { version = "0.5", features = ["hot-reload"] }
use gogo_ui::reload::{Reloader, Sources};

// Once, at start. `ui::BUILD` is generated by `build_pages`.
let mut reload = Reloader::new(&ui::BUILD, Sources::dir("ui"));
reload.on_change(move || wake_the_event_loop());

// When a page opens: the page as its file says now.
let mut page: Page = reload.open(&ui::menu::PAGE);
let mut rt = Runtime::new(&page);

// Before the page's frame.
match reload.refresh(&mut page, &mut rt) {
    Ok(true) => { /* the page shows its file again: lay it out anew */ }
    Ok(false) => {}
    Err(why) => eprintln!("{why}"), // menu.gogo:12: error G2001: ...
}
```

(Nothing compiles this example: it needs the `ui` module a build script
generates.)

- **Off by default.** Without the feature every call above is empty:
  `open` hands the page as built, `refresh` returns at once, and the
  program never reaches the compiler, so the linker leaves it out. The
  host writes the same code for a development build and for the build it
  ships.
- **The promise.** While reload is on, a page shows its file: a page
  that is open, and a page opened after the edit. A save that cannot be
  shown changes nothing on screen; `refresh` returns why, with the file
  and the line, and does not repeat it until another file is saved.
- **Pages made elsewhere.** A host that makes its pages with
  `Page::from_static`, in many places, may leave them so: `refresh`
  takes such a page over the first time it sees it, and brings it in
  step with its file then.
- **`refresh` is cheap.** With nothing saved it compares one number, so
  a host may call it for every page on every frame. A saved file is
  compiled once, and only the pages that read it (the file itself, or a
  file it `uses`) change.
- **`Sources::dir(folder)`** reads the files from a folder and watches
  it on a thread of its own: on a PC the project's `ui` folder, on a
  phone a folder a script copies the files into. Empty that copy when
  you install a new build: a page shows its file, so an old copy would
  show in place of the new build's pages. `on_change` is called
  from that thread when a file was saved, for a host that sleeps while
  nothing moves. **`Sources::read_with(f)`** reads through a function
  (a socket, an editor); the host calls `reload.mark_changed()` when
  text arrived.
- **`reload.set_text("menu.gogo", Some(text))`** shows what is typed in
  a file before anybody saves it, whatever the sources say; `None` takes
  it back. A half-typed line is no page: the page stays, and
  `Refused::is_typed` says that the text is not saved yet, so a host need
  not report it.
- **Nodes added, removed and moved show.** Each node keeps the number
  your code knows it by: a node with a name by its name, one with none
  by its place among the children of its parent. A node the build never
  had gets a number after all others; one that is gone takes your
  code's calls and shows nothing, and comes back with what the code
  wrote when the file has it again. A handler name your code has no
  match for shows too: a press on it does nothing until you rebuild.
- **What a reload keeps:** every scroll position, state, the
  arrangement, the theme variant, what code wrote, and the rows of every
  repeat with a List's selection. Each row keeps its node, so a row
  node your code remembered is still that row. A keyed row is filled
  again from the item it held, through the file's new row, so an edit
  of a row's bindings shows on the rows already on screen. Motion in
  flight ends. A focused Input shows its caret again once the host calls
  `input.show_caret(&page, &mut rt)` after an `Ok(true)`; TurboDot does.
- **What a reload refuses** (nothing changes, and `refresh` says why):
  a file that does not compile; a node gone that your code holds more of
  than its number (a List, a `repeat`, a Slider, an Input, a Surface, a
  `ChildPage`, a Tabs …), and a named node that is of another kind or
  another widget now (a `Column` that turns into a `Row` is fine); a node
  added to or taken from a `repeat`'s row; a Tab or a Radio added to a
  Tabs or a `choice` your code knows, or moved in it, and other panes in
  a Dock (your code reads a pick as the enum it was built with); a
  translation key, a picture or an `atlas` line the program was not
  built with (G8004, G2021, G2022), and another English text for a key
  it was built with (G8001); a row binding the items on screen cannot
  fill (the message `set_items` gives); another `by` on a repeat; a
  signal wired another way than the build's, and a `code` line that is
  not the build's (G5011), since the routing to a widget's code is
  written at build. Rebuild once and the page reloads again.
- **A TurboDot program that runs live** (`rinko run`, or **Run live** in
  Storvald) shows those too: its code is made again with the page, and
  the two come in together. What was typed, the scroll places, the
  keyboard's field, a picked tab and the rows follow the nodes by their
  names; a node with none, by its place. In Storvald the page also
  changes as you type, before the save. New pictures, fonts and `atlas`
  lines come with the page. A font file that was replaced under its old
  name shows at the next start.

A program with no build step, which compiles its page when it starts and
finds its nodes by name (`page.find`), has no numbers fixed in its code.
It makes the reloader with `Reloader::files` and hands its page over
with `follow`; a reload may then change anything, and a page whose node
list changed starts fresh. A program that compiles its pages with
behaviors of its own makes the reloader with
`Reloader::files_with(sources, options)`, the options it compiles with,
so a reload knows them too. The key table, the picture table and the
asset reader of those options are lent for one compile and are not
kept, so a page with an `atlas` line is refused at its first edit:

```rust
    // Where the program reads its page files while it runs. A real host
    // names a folder (`Sources::dir("ui")`), which is watched for saves.
    let file: Arc<Mutex<String>> = Arc::new(Mutex::new(MENU.to_string()));
    let read: Arc<Mutex<String>> = file.clone();
    let sources = Sources::read_with(move |name: &str| (name == "menu.gogo").then(|| read.lock().unwrap().clone()));
    // This host compiled its page itself: the reloader takes it over.
    let mut reload = Reloader::files(sources);
    reload.follow(&mut host.page, "menu.gogo");

    // The file is saved with another spacing.
    *file.lock().unwrap() = MENU.replace("spacing=12", "spacing=20");
    reload.mark_changed(); // a watched folder marks its own saves

    // Before the page's next frame:
    match reload.refresh(&mut host.page, &mut host.rt) {
        // The page shows its file again: lay it out anew.
        Ok(true) => {
            host.frame(0.0);
        }
        // Nothing was saved, or the `hot-reload` feature is off.
        Ok(false) => {}
        // The save cannot be shown: the page on screen stays.
        Err(why) => eprintln!("{why}"),
    }
```

A host with a loop of its own can call the pieces the `Reloader` is made
of, which need no feature: `reload::recompile` (a file compiled against
a build's tables), `reload::same_shape`, `reload::swap` and
`rt.carried_to`. These take a page with the nodes it was built with
alone, and refuse a handler name the build does not have.

A TurboDot program says why a page file it follows (`Files::follow_page_files_in`)
cannot show: `host.files.page_file_not_shown()` gives the file and the
reason, `None` while every open page shows its file.
`Refused::needs_build()` on it tells a change that shows once the program is
built again from a mistake in the file.

A tool that shows a page the program was not built with, as a preview of
a `.gogo` file someone writes, compiles it alone: `compile_with(text,
&loader, CompileOptions { source_name, assets: Some(&read_res), .. })`,
where `read_res` reads a `res://` file for the page's `atlas` lines. Its
words show in English, as its file writes them: it numbers its
translation keys from 0, so under the program's language table they would
read the program's keys of the same numbers, and
`page.drop_translation_keys()` takes them off (TurboDot's
`PageWithFiles::read` does). `compiled.page.lengthen_texts()` shows them in a
made-up language instead, each text about 40% longer with marks over its
vowels (`Save` → `Sávésá`), to see what a box sized to its English does
with a longer translation (a path, a font, a link's address, a number and
a sentence's marks and names stay as written; a text code writes stays as
code writes it). It numbers its pictures in a table of its own and
names its fonts by their files, so the program gives it its own:
`page.map_pictures(&keys)` takes the program's key for each picture of
`compiled.images`, and `page.map_fonts(|file| …)` the program's face for
each font file (`page.font_files()`). In TurboDot,
`PageWithFiles::read(compiled, &crate_folder)` reads those files on a
thread, and `FileOnlyPage::with_files(page)` shows the page: each picture
joins the program's table (`ImageTable::add_file`), each font its text
engine. `.in_arrangement("open")` and `.with_theme_variant("dark")` on it
start the page in that arrangement and that variant, in its first frame
with no motion: a tool that makes the page again at each save keeps them.
`.keeping_state()` takes the state of the page it replaces in its box
when both have the same boxes, as a hot reload keeps it (a value, a typed
text, a switch, a scroll); `.without_entrances()` plays no `on:show`
entrance when it shows; `.with_sample_rows(3)` shows 3 made-up rows in
each `repeat` from its first frame (`Runtime::show_sample_rows`, Repeat);
`.with_marks(marks)` marks boxes from its first frame, as
`host.ui.set_marks` does once the page shows.

**Painting.** The draw list is plain data: quads, text runs, pictures,
gradients, clips, in paint order (`gogo_ui::Draw`). `gogo-ui` draws
nothing itself and measures no text: the host passes a `TextMeasure` and
paints the list with its own renderer. A renderer places what it paints
by the rules of `gogo_ui::draw`, as `gogo-wgpu` and TurboDot's CPU
first frame do: a box's edges snap to whole pixels (`area_px_box`), a
border's thickness is whole pixels (`stroke_px`), a `Draw::Line` goes
where `line_px_box` says, and a circle and an arc are drawn just where
layout put them (`curve_px_box`), so a disc in the middle of a ring is
there at every scale. A letter keeps its size's fraction. A `TextMeasure`
answers two
questions about a text: its size at a wrap width (`measure`), and the
narrowest it folds to, which is the width of its longest word
(`narrowest_wrap`; a wrapping `fill` label never gets less where its room
is no written number). The second
has a default that measures every word alone, so a measure of your own
needs only `measure`; `gogo-text`'s measure answers both from its line
breaker. `first_baseline` says where a text's first line of letters stands
(`valign=baseline`); its default is four fifths of a line. A measure also finds the pictures a text names
(`find_picture`, `pictures_serial`; see Pictures in Markdown): by
default it finds none, and each shows its words.

## Errors (reading a diagnostic)

```text
ui/menu.gogo:3: error G2001: `anim=` is not a gogo word — timing belongs on a `transition` line (`transition any -> held duration=0.1`); a `when` holds standing values
```

- Every problem is one line, its place first, as compilers print and
  editors turn into links: `ui/main.gogo:23: error G2028: <message>` —
  the file, the line, `error` or `warning`, the code, and the message,
  which usually names the fix. The build, the hot reload's overlay and
  Storvald's preview all print it this way. A page with an error fails
  the build; warnings do not.
- The file is the one the line is in: a problem in a file the page
  brings in with `uses` (a widget, a theme) is printed with that file's
  name and its own line, `ui/widgets/card.gogo:3: error ...`, in the
  build of every page that uses it.
- A widget's boxes are lines of the widget's file, its top box too: an
  error on the box a widget's body starts with names that file and line,
  wherever the widget is placed. A word that the line placing the widget
  writes (`Card first col_span=2`) names the placing line.
- A message that points at a second line names it the same way:
  `… the default slot at widgets/card.gogo:3`.
- In code a diagnostic is a `gogo_ui::Diagnostic` (`severity`, `code`,
  `line`, `message`, `file`). `file` is empty for a line of the file that
  was compiled, and the `uses` path for a line of a file it brought in.
  `to_text(page_file)` gives its line, naming the compiled file
  `page_file`: `page.gogo:3: error G2001: ...`, or `widgets/card.gogo:3:
  error G2001: ...`. A diagnostic has no `Display`: it does not know the
  name of the page it came from.
- The **code** is a stable search key: `docs/gogo-errors.md` holds one
  entry per code, saying what the message means and how to fix it. A code
  is never renumbered and never reused.
- For known sets (types, properties, styles, states, `$values`) the
  message carries a did-you-mean suggestion or lists the valid words; an
  unknown easing or anim target is only named.
- With hot reload, a file with an error is refused and the page on screen
  stays (`Reloader::refresh` hands back the errors).

## Reserved words

No widget can be named one of gogo's own words (G5001). The parser and
the compiler share one list of them:

- lines that are not nodes: `when`, `transition`, `anim`, `repeat`,
  `uses`, `widget`, `control` (refused, G5006: write `widget`), `style`,
  `theme`, `text_theme`, `atlas`, `slice`, `arrangement`, `allow`,
  `layout`, `choice`, `empty`, `key`, `page`, `backdrop`, `template`;
- lines of a widget body: `slot`, `seat`, `gap`, `row`, `skip`,
  `script`, `behavior`, `keys`, `signal`, `state`, `state_builtin`,
  `code`;
- clause and step words: `as`, `by`, `in`, `and`, `then`, `play`,
  `each`, `group`, `delay`;
- states, and the words that stand for one: `held`, `hovered`,
  `focused`, `focus_within`, `disabled`, `selected`, `opened`, `leaf`,
  `menu_opened`, `base`, `any`, `screen`;
- values and flags: `true`, `false`, `fill`, `hug`, `signals` (refused,
  G5010), `interactive`;
- actions: `go`, `toggle`, `emit`.

The retired state words `pressed`, `hover`, `focus`, `checked` are
refused after `when`, each naming its replacement (G0035; respelled in
D181). Node names stay free — except `base` and `any`, reserved
everywhere (they name state endpoints; a child called `base` next to
`transition base -> held` would read as two things — decided
2026-08-31), `true`/`false` (value words), and
`interactive`, which errors as a name (a bare `interactive` on a node line
is always the typo for `interactive=true`).

## Not in v1

String interpolation, expressions (the call forms gogo reads are `play()`,
`go()`, `toggle()`, `emit()` on `on:` lines, sizing `fill(n)` and `hug(n)`,
`round()` around a number, and a slot's `automatic=arc(...)` /
`angle(...)`), required parameters, block comments, general
arrays (the list kind exists but only Grid's `cols=`/`areas=`, Gradient's
`stops=`, `border_dash=`, an Arc's `dash=` and an Image's `window=` accept
one), a `%` unit for sizes (a `%` is read in two places
only: an anim's `translate.x`/`translate.y` ends, as a share of the node's
own width or height, and a behavior's `key_unit=`), `Slider orientation=`,
true ellipses (Circle draws from the short side).
Repeat's own fences: nested `repeat`s (addressability — the future form
sources its collection from the outer item), a declarative `items=` binding
(collections are code-set until a data layer exists), dictionary
iteration. `List`'s own: virtualization (it owns its viewport since D121 —
rows still render eagerly), declarative initial selection (keys come from
data code assigns anyway), a by-key `ensure_visible(key)` (code scrolls a
row into view by its node: `Runtime::scroll_into_view`).

### No WPF-style ControlTemplates (by design)

Gogo deliberately has no ControlTemplate feature, and there are **no plans
until further discussed, as and if needed**. WPF templates work because its
controls are lookless — behavior classes with zero intrinsic visuals; gogo's
built-in controls draw themselves, and a widget declares its own body,
so there is no hidden tree to replace. The useful parts of the
template idea already exist under other names:

| WPF | Gogo |
|-----|------|
| ControlTemplate visual tree | `widget` body |
| ContentPresenter | `slot` |
| VisualStateManager driving named parts | `when` responses + child-target props (`when held flash.visibility=visible`) |
| `PART_*` named-parts contract | per-instance widget names + the `signal` line |
| TemplateBinding | `$params` (build-time; mutate the named node from code for live changes) |
| Control chrome (Background/Border) | box props (`background`, `corner_radius`, ...) |
| Implicit styles (restyle a whole type) | theme type entries (`theme { Button .AppButton }`) |
| DataTemplate / ItemsControl | `repeat` (see Repeat) — `set_items` hands the collection whole |
| ListBox / ListBoxItem | `List` / `ListItem` (explicit — gogo never generates the item container) |

Known semantic traps when porting a template by hand: input surfaces must be
declared (see Input above) and WPF's top-left image alignment (see Image).

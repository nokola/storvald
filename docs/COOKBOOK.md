# Gogo Cookbook

Short answers to common questions. Each recipe is complete: copy it and rename
things. Every gogo example here is compiled by the tests, and every Rust
example is cut from a program the tests run: `examples/tour` for a
TurboDot program (its pages are in `examples/tour/ui`, its code and a
test for each recipe in `examples/tour/src/lib.rs`), and
`docs/examples/host_tour.rs` for gogo with a host of your own.

---

## How do I create a button?

```gogo
Button okButton text="OK"
```

The type is `Button`, `okButton` is its name. A completed tap on a named
button (or Enter/Space while it has focus) reaches your code as an `Activate`
event, and the handler that event names is the button's own name, `okButton`.
To name the handler yourself:

```gogo
Button okButton text="OK", on:activate=HandleOk
```

---

## How do I hear a button in my code?

Your program hands gogo each touch and gets back a list of events. An event
says what happened (`Activate`, `Change`, `Edit`, ...), on which node, and
which `on:` action the file wrote for it. `page.handler_name(&ev)` reads
the handler name off an event, as `Some("HandleOk")`, or `None` when the
event names no handler:

- `on:activate=HandleOk` names `HandleOk`.
- With no `on:` line for the event, the name is the node's own
  (`okButton`). A node inside a widget names nothing: the page hears a
  widget through the signals the line that places it wires
  (`on:saved=Save`, below).
- A tap on a Button with `toggle=true` or on a Radio raises a `Change`
  and then an `Activate`. With no `on:change=` line that `Change` names
  no handler: the button's own name hears its press, once a tap.
- `go(...)` and `play(...)` actions are carried out by gogo itself and name
  no handler.

A program that compiles its pages in `build.rs` (`gogo_ui::build_pages`)
also gets one `Handler` enum per page, with a variant for every handler
name in the file, so code that names a handler the file no longer has
stops compiling:

```rust
// Generated for menu.gogo, which holds `Button startButton` and
// `on:activate=QuitPressed`:
//     pub enum Handler { QuitPressed, StartButton }
use ui::menu::Handler;

for ev in events {
    let Some(handler) = page.handler_name(&ev).and_then(Handler::from_name) else { continue };
    match (handler, ev.kind) {
        (Handler::StartButton, EventKind::Activate) => start_game(),
        (Handler::QuitPressed, EventKind::Activate) => quit(),
        _ => {}
    }
}
```

A widget with buttons inside tells the page through its signals. Here
`Prompt ask` puts two buttons on the page, and each raises a signal of
the Prompt:

```gogo
widget Prompt {
    signal kept, dropped
    Column {
        Button keep text="Keep", on:activate=emit(kept)
        Button drop text="Drop", on:activate=emit(dropped)
    }
}

Prompt ask on:kept=KeepChanges, on:dropped=DropChanges
```

The line that places the Prompt names the page's handlers, and the build
writes `Handler::KeepChanges` and `Handler::DropChanges`:

```rust
(Handler::KeepChanges, EventKind::Activate) => keep_changes(),
(Handler::DropChanges, EventKind::Activate) => drop_changes(),
```

---

## How do I leave no dead room between buttons? (a menu that lights up as the mouse runs over it)

A menu's buttons have room between them. A mouse that runs down the menu
is over that room for a few frames, and no button is lit: the menu reads
as slow. A finger that lands in the room presses nothing.

`touch_margin=` grows the place a button takes the mouse and a finger,
past its rectangle. With half the room between two buttons, the buttons
meet:

```gogo
style MenuButton width=264, height=52, touch_margin=7 {
    when hovered background=#FFFFFF2B
    when held background=#5B8CFF
}

Column menu spacing=14 {
    Button newGame .MenuButton text="New Game"
    Button newApp .MenuButton text="New App"
    Button openExisting .MenuButton text="Open Existing"
}
```

The buttons are still 52 tall and 14 apart, and nothing moves. From 7
above the first button to 7 under the last, the mouse is always over
one of them: the upper half of each gap is the upper button's, the lower
half the lower one's. A press there presses that button.

- One side alone: `touch_margin_top=`, `touch_margin_bottom=`,
  `touch_margin_left=`, `touch_margin_right=`. A side's word wins over
  `touch_margin=`.
- Margins that overlap do no harm: the button whose rectangle is nearer
  takes the place. A margin never takes a place another button draws on.
- A small icon gets a finger's room the same way: `Button close 20x20,
  touch_margin=12` draws 20 wide and takes a finger 44 wide.
- The word goes on a box that takes input, and is 0 or more (G0090).

---

## How do I make a button repeat while it's held? (undo, a stepper, a scroll arrow)

Hold an undo button down and you expect it to keep undoing: one step at
once, then more, faster and faster. Without help, your code would keep a
clock of its own, ask every frame whether the button is still held, and
count the waits itself.

Write the pace on the Button instead, and hear each repeat with
`on:autorepeat=`:

```gogo
View page {
    Button undo text="Undo", on:press=Step, on:autorepeat=Step,
        autorepeat_after_sec=0.225, autorepeat_per_sec=[5, 30],
        autorepeat_speed_up_sec=0.9
}
```

Read it as a sentence: the finger lands, `Step` runs once (`press`);
0.225 seconds later the repeats start, 5 a second, speeding up to 30 a
second within 0.9 seconds, until the finger lifts.

- `autorepeat_after_sec=` is the wait before the first repeat.
- `autorepeat_per_sec=` is how many repeats come a second. One number keeps
  the pace even. Two, `[from, to]`, speed it up: each wait is shorter than
  the one before by the same step.
- `autorepeat_speed_up_sec=` says how long the speed-up takes. It goes with
  two numbers, and only with two.

A scroll arrow that repeats evenly needs two words:

```gogo
View page {
    Button down text="Down", on:press=ScrollDown, on:autorepeat=ScrollDown,
        autorepeat_after_sec=0.5, autorepeat_per_sec=10
}
```

The repeats are counted on the clock, not by frames: each wait starts when
the repeat before it was due. A frame that comes late sends every repeat it
missed, in order, so 30 a second is 30 a second at any frame rate. None
comes after the press's `release`, and the program keeps asking for frames
while a button repeats.

A half-written repeat does not build. With `autorepeat_per_sec=[10, 30]`
and no `autorepeat_speed_up_sec=`, the page above, saved as `page.gogo`,
says:

```text
page.gogo:2: error G2024: `autorepeat_per_sec=[from, to]` speeds up — say in how many seconds with `autorepeat_speed_up_sec=` (`autorepeat_speed_up_sec=0.9`)
```

You can now build an undo button that speeds up, a number stepper, or a
scroll arrow, with no clock in your code.

## How do I choose a parent (Column, Row, Layers, Panel)?

Four answers cover ~every layout:

| use | you want |
|---|---|
| `Column` | children in a line, top-to-bottom |
| `Row` | children in a line, left-to-right |
| `Layers` | children overlapping (stacked in depth, later = on top) |
| `Panel` | a styled box around one thing — background, corner radius, padding |

`Column` stacks on y, `Row` on x, `Layers` on z — a `Layers` sizes itself to
its biggest child and lets each child place itself (`halign`/`valign`,
`width`/`height`, `margin`). A child with no placement keys takes the whole
space its parent gives it, so a backdrop is just the first layer with a
color — `Rectangle bg color=surface` (the explicit `width=fill,
height=fill` spelling means the same). These four are the vocabulary the
rest of this cookbook speaks.
(A file's ROOT is `View` — see "How do I start a view file?".)

---

## How do I start a view file?

The root type is `View`: it is the screen, and it comes with the defaults
every view wants (no background, the whole space the host program gives it):

```gogo
View myPageRoot {
    Column menu halign=center, valign=center, spacing=12 {
        Button startButton text="Start"
    }
}
```

Anything you spell wins over the defaults (`View splash background=black`
paints black; `View bar valign=bottom` hugs the bottom instead of filling).
When the root itself IS a styled box — a toast banner, a progress track —
a `Panel` may be the root instead. Like `View` it takes the whole space and
paints nothing until you give it a `background=`.

---

## How do I style a button's held look? (pressed feedback)

States are answered with `when` inside a style. The state is `held` —
input is down on the control; put the pressed-down look in a
`when held` response:

```gogo
style ActionButton min_height=36, background=charcoal {
    when held background=accent
}

Button okButton .ActionButton text="OK"
```

Pressing the button applies the `when held` properties; releasing restores
the base style. With no `transition` rule, the change is instant.

To time the press and the release (press fast, release relaxed), add
`transition` rules — how a change *feels* is a separate line from what it
*is*:

```gogo
style ActionButton min_height=36, background=charcoal {
    transition any -> held duration=0.05, easing=cubic_out   // finger down
    transition held -> any duration=0.2,  easing=elastic_out // finger up
    when held background=accent
}

Button okButton .ActionButton text="OK"
```

With only the entering rule, leaving mirrors it. (A scale-down squish while
the press is held is just another standing value — `when held scale=0.95`,
next recipe.)

---

## How do I shrink (scale) a button while it's pressed?

Motion words are standing responses like any other — put the scale next to
the color:

```gogo
style MenuButton width=220, height=48 {
    transition duration=0.08
    when held background=#FFFFFF, scale=0.95
}

Button startButton .MenuButton text="Start"
```

The value holds while the state holds and hands back on release, timed
by the `transition` rules. The vocabulary: `scale=` (uniform — pops from the
center, the WP tilt feel), `scale.x=`/`scale.y=` per axis, `translate.x=`/
`translate.y=` (epx offsets), `rotate=` (degrees).

For choreographed press feedback (bounce, shake, multi-part) point a
transition's `anim=` at an anim instead — but one property gets one writer:
a `when` can't hold a property the transition's anim also drives (build
error G4003).

---

## How do I show keyboard/gamepad focus? (game menus)

You mostly don't have to: every gogo button shows a focus ring for
key-driven focus out of the box — and ONLY key-driven (D129): a tap moves
focus without showing it, so no ring is left standing after every
touch. To replace the ring with your own look, respond to `focused` — your
response takes the default's place:

```gogo
// controller main menu: the focused entry pops instead of wearing a ring
style MenuEntry min_height=44 {
    transition duration=0.1, easing=cubic_out
    when focused background=alpha(accent, 0.3), scale=1.05
}
Column spacing=8 {
    Button startButton .MenuEntry text="Start"
    Button optionsButton .MenuEntry text="Options"
}
```

When the focused control sits INSIDE the thing that should highlight —
the console settings-row pattern, where left/right drives a slider but
the whole row lights — that's `focus_within` on the container:

```gogo
style SettingsRow padding=8, corner_radius=4 {
    transition duration=0.08
    when focus_within background=#FFFFFF1E
}
Column spacing=2 {
    Panel musicRow .SettingsRow {
        Row spacing=12 {
            Label text="Music volume", width=fill
            Slider music value=40, min=0, max=100, width=160, valign=center
        }
    }
}
```

Both are visible-focus states: a text field (`Input`) is the exception
and indicates on any focus — the caret is coming.

---

## How do I make my UI accessible?

What gogo does today: buttons, checks, radios and toggles show a focus
ring when focus arrives by key, Tab walks the page and the links in its
texts, Enter presses the link it is on, the arrow keys step a focused Slider, and `when focused` / `when focus_within` restyle both
(previous recipe). On Windows and macOS a screen reader reads a TurboDot
program's pages and uses them.

A control is named by its words, or by the Label right before it: the slider
below is "Music volume". Write `accessibility_name=` where there are none, on
a button with a picture alone:

```gogo
style SettingsRow padding=8, corner_radius=4 {
    transition duration=0.08
    when focus_within background=#FFFFFF1E
}
Column spacing=2 {
    Panel musicRow .SettingsRow {
        Row spacing=12 {
            Label text="Music volume", width=fill
            Slider music value=40, min=0, max=100, width=160, valign=center
        }
    }
    Panel muteRow .SettingsRow {
        Row spacing=12 {
            Label text="Mute effects", width=fill
            Toggle muteToggle
        }
    }
    Button undo 44x44, text="↶", accessibility_name="Undo"
}
```

An Image whose SVG says what it shows, with `aria-label` on its
`<svg>`, is named by those words. `accessibility_name=""` on the Image
keeps an icon unsaid beside words that say the same.

Print `program.access_outline()` to see what a reader gets.

A reader says what the keyboard is on. For what comes elsewhere on the page,
such as an answer in a chat, have it said: `host.platform.announce(&words)`.
`gogo_ui::markdown::markdown_words` takes the marks out of a Markdown text.
Announce what is finished: a text that still arrives would be said again and
again.

Two more things are yours for now. Keep every control a finger must hit at
least 44 epx on a side. And when you replace the focus default (`when
focused ...`), keep the look clearly distinct from resting.

---

## How do I change a button's text color (foreground)?

Text color is `font_color=` — the text half of `background=`. It pairs with
`font_size`, works statically and in `when` responses, and round-trips with
the theme the same way `background` does:

```gogo
style MenuButton width=220, height=48 {
    when held background=#FFFFFF, font_color=#000000
}

Button startButton .MenuButton text="Start"
```

WPF's `Foreground` and CSS's `color` both land here. Gogo's `color=` is
only the color of nodes that own one (a `Rectangle`'s or `Circle`'s fill, an
`Arc`'s stroke, a `Slider`'s filled part) — on anything else it's an error
that points you to `font_color=`/`background=`/`opacity=`.

---

## How do I style a toggled (selected) button?

`held` is the momentary state while a finger is down; `selected` persists while a
`toggle=true` button is on. A selection look belongs in `selected`, so it doesn't
inherit the press choreography:

```gogo
style GalleryItem background=charcoal {
    transition any -> selected duration=0.1, easing=cubic_out
    when held background=#FFFFFF22         // momentary flash while the press is held
    when selected background=accent        // persists while toggled on
}

Button paintRow .GalleryItem toggle=true, text="paint"
```

---

## How do I make one button style differently on press?

`when` responses work directly on a node, same form as in a style:

```gogo
style GalleryItem background=charcoal {
    when held background=accent
}

Button shareRow .GalleryItem text="Share"
Button dangerRow .GalleryItem text="Delete" {
    when held background=danger
}
```

Merge order, the later one wins: style base → node properties → style when →
node when override. A `when` beats a plain property while its state holds, so
a property on the node never switches a style's response off.

---

## How do I style multiple buttons the same way?

Define a style once, apply it with `.StyleName`:

```gogo
$plate = #34495E

style ToolButton min_height=36, tap_pulse=true, background=$plate

Button paintButton  .ToolButton text="Paint"
Button smudgeButton .ToolButton text="Smudge"
Button undoButton   .ToolButton text="Undo"
```

`$plate` is a value with a name: give it another color at the top, and every
line that says `$plate` follows (see "How do I define theme colors and use
them?").

Local properties override the style, so exceptions stay one-liners:

```gogo
$plate = #34495E

style ToolButton min_height=36, tap_pulse=true, background=$plate

Button undoButton .ToolButton text="Undo"
Button bigButton  .ToolButton text="Huge", min_height=72
```

Styles usually live in a shared file, pulled in with `uses`:

```gogo
uses "styles/theme.gogo"
```

The path starts at the folder of the file that writes the line.

(If you guess `style=ToolButton` instead, the compiler refuses it: `style=`
is not a property (G2001). The spelling is `.ToolButton`.)

---

## How do I style a control I build in code?

In gogo, code does not create controls. The file declares every node and
styles it with `.StyleName` like any other; code decides how many there
are and what they show. For "one button per item my code has", that is a
`repeat` (see "How do I show a list of items"):

```gogo
style ToolButton min_height=36, tap_pulse=true, background=charcoal

Row tools spacing=8 {
    repeat toolButtons by $item.id {
        empty { }
        Button .ToolButton text=$item.title
    }
}
```

For a control that is only sometimes there, declare it with
`visibility=gone` and show it from code (`Runtime::set_visible`).

---

## How do I style multiple buttons the same way, with animation?

Put the responses and their timing in the shared style — every button using
the style gets the same behavior:

```gogo
// styles/theme.gogo
$plate = #34495E

style ToolButton min_height=36, background=$plate {
    transition any -> held duration=0.05, easing=cubic_out
    transition held -> any duration=0.2,  easing=elastic_out
    when held     background=accent
    when disabled opacity=0.4
}
```

```gogo
// toolbar.gogo
uses "styles/theme.gogo"

Row spacing=10 {
    Button paintButton  .ToolButton text="Paint"
    Button smudgeButton .ToolButton text="Smudge"
    Button undoButton   .ToolButton text="Undo"
}
```

Edit the style's timing, save, and every button updates live.

---

## How do I define theme colors and use them?

Give a value a name at the top of the file, `$name = value`, and write the
name wherever the value goes. A color can have one, and so can a size or a
text:

```gogo
$brand = #E51400        // #RRGGBB
$shade = #000000AA      // #RRGGBBAA: the last two digits say how solid it is
$gap = 12
$greeting = "Hello"

Column width=fill, spacing=$gap, padding=$gap, background=$shade {
    Label title text=$greeting, font_color=$brand, font_size=20
    Rectangle line width=fill, height=2, color=$brand
}
```

- **Change it once**: each line that says `$brand` follows.
- **A dark look**: `theme dark { $brand = #FF8A70 }` gives it another color
  while the page is dark.
- **For several pages**, write the values in a file of their own, and
  `uses "styles/theme.gogo"` at the top of each page.
- A typo like `$brnad` is a build error with a suggestion.

Code that draws with a theme color (a GPU outline, a chart) reads it by
name, following the dark/light variant:

```rust
let brand: Option<Color_Straight_Srgb_4xU8_RGBA> = rt.theme_color(&page, Theme::Brand); // the page's generated `enum Theme`
```

(You don't have to start from hex: named colors — `red`, `accent`,
`surface`, ... — are ready to use in any color position; next recipe.)

---

## How do I use named colors — and get dark mode for free?

Gogo ships a built-in palette: bare color names, legal in any color-typed
position (the way `fill`/`hug` work on `width=`).

```gogo
style DeleteButton {
    when held background=danger       // semantic token — reads as intent
}
Panel card background=surface {      // flips with dark mode
    Label hint text="3 items", font_color=text_muted
}
Rectangle stripe color=teal           // literal — same in every mode
Rectangle scrim  color=alpha(black, 0.5)      // any color goes in alpha(…): its final alpha
```

Three kinds of names:

- **Literals** — `red orange yellow green teal blue indigo purple pink
  brown` plus the neutral ramp `smoke silver gray charcoal` and
  `transparent`. Softened, readable defaults (not CSS's neon).
  `black`/`white` are exact `#000`/`#FFF`, reserved for testing — leave
  them alone.
- **Semantic tokens** — `accent on_accent danger warning success info`.
  Aliases into the literals, resolved at theme time: remap
  `theme { accent = purple }` once and every widget follows. Code can change
  `accent` while the app runs (`host.nav.set_accent(color)`).
- **Mode tokens** — `surface panel border text text_muted`. These carry
  light *and* dark values; `Runtime::set_theme_variant(&page, "dark")` flips
  them all (the well-known variant name), no theme file needed.

Overrides go inside theme blocks, no `$` prefix — and your values always
win. Override one literal and the semantic tokens pointing at it follow:

```gogo
theme {
    red = #E51400         // WP-red everywhere, danger included
}
theme dark {
    surface = #141414     // beats the built-in dark surface
}
```

---

## How do I make a reusable component?

Declare a `widget`. `$name=default` on the declaration line is a parameter;
reference it inside the body:

```gogo
widget LabeledSlider $label="", $min=0, $max=100, $value=0 {
    signal changed(f64)
    Column spacing=4 {
        Label text=$label
        Slider min=$min, max=$max, value=$value, on:change=emit(changed)
    }
}
```

Instantiate it like a built-in, and name the page's handler for its
signal:

```gogo partial
LabeledSlider sizeSlider     label="Size", min=1, max=300, value=80,
    on:changed=SizeChanged
LabeledSlider hardnessSlider label="Hardness", value=30,
    on:changed=HardnessChanged
```

`signal changed(f64)` is what the widget tells the page, and the Slider
inside raises it when the finger lifts (`on:change=emit(changed)`). A
drag on `sizeSlider` reaches the page once, as
`Handler::SizeChanged(80.0)`, carrying the value. To hear the value while
the finger moves too, raise a second signal from `edit`:
`signal changed(f64), changing(f64)` and `on:edit=emit(changing)`.

---

## How do I let a component accept children?

Put a `slot` where instance children should go:

```gogo
widget Card {
    Panel padding=12 {
        Column spacing=8 {
            slot
        }
    }
}

Card infoCard {
    Label text="Any children go into the slot"
    Button moreButton text="More"
}
```

---

## How do I add named slots to a widget?

Name a slot to give a widget several content regions; give the region props
to place and paint it. Instances fill by name with `slot <name> { ... }`;
bare children keep going to the bare (default) slot:

```gogo
widget StatCard {
    Panel corner_radius=6, padding=12 {
        Column spacing=8 {
            slot header height=24, width=fill { Label text="Untitled" }  // default content
            slot                                  // the default slot, as before
            slot footer background=#00000033, corner_radius=3, padding=4  // a region needs no content
        }
    }
}

StatCard runCard {
    slot header { Label text="Run stats", font_size=14 }   // replaces "Untitled"
    Label text="12 strokes"                                // -> default slot
    slot footer { Label text="updated now", font_size=11 }
}
```

- A named slot is a **region**: its line takes placement (`width`/`height`/
  `halign`/`valign`/margins/`WxH`) and the box family (`background`/
  `corner_radius`/`border_*`/`padding`). Content is clipped to it and fills
  it; `padding` pushes content in; the region takes its content's space in a
  stack, so it never collapses.
- Filling replaces that slot's **default content** entirely. Box props stay
  (they belong to the region). Slots declared *inside* another slot's content are
  structure — they survive a fill and draw above it.
- Restyling content is filling: a content word on the widget's own slot line
  (`slot label font_size=12`) errors — bring the node instead
  (`slot label { Label font_size=12 }`). On an instance's fill line a
  word is a build error too (G5004): that line takes the slot's name and
  nothing else.
- Typos are caught where they are written (G5004): a fill for a slot name
  the widget does not have (the message names the nearest slot), one slot
  filled twice, and bare children on a widget without a default slot.

---

## How do I show a list of items (repeat)?

Declare the shape in gogo; hand the data over from code. `repeat` renders
one template per item, and the `by` key is each item's identity.

```gogo partial
Column spacing=8 {
    Label text="Today"
    repeat tasks by $item.id {
        empty { Label text="Nothing due today" }
        TaskRow title=$item.title, done=$item.done
    }
}
```

An item is a record of named fields. Here `host.rt` is the page's
`Runtime` and `tasks` is the repeat's node (`page.find("tasks")`):

```rust
fn task(id: i64, title: &str, done: bool) -> Item {
    Item::Record(vec![("id".to_string(), ItemValue::Int(id)), ("title".to_string(), ItemValue::Str(title.to_string())), ("done".to_string(), ItemValue::Bool(done))])
}
```

```rust
    // The whole collection, every time it changes. Rows are matched by
    // key: a kept key keeps its row.
    host.rt.set_items(&mut host.page, tasks, &[task(1, "Buy milk", false), task(2, "Call mom", true)]).expect("two rows with different keys");
```

- Assignment IS the change event: re-assign and gogo reconciles by key —
  an item keeps its row as long as its key stays: unchanged data leaves
  the row untouched, changed data is written onto the same row, so focus
  and states stay with the item (nothing is rebuilt); a removed key's row
  goes back to the pool, order follows the array. Sort or filter app-side
  and just assign the result.
- `$item.field` reads the item's data; `as $task` renames the binding
  (`repeat tasks as $task by $task.id`). Primitive collections key on the
  item itself: `repeat names by $item`.
- `empty { ... }` is the zero-items screen: it shows before the first
  assignment, and `set_items` with no items clears back to it. In a plain
  `repeat` it sits in the repeat's body, and the compiler does not ask for
  one; a `List` must have exactly one, beside its repeat (G9016). Truly
  nothing to show? A literal `empty { }` says so explicitly.
- Buttons inside the template know their row: a handler written there
  carries the row's place first (`Handler::CellPicked(row)`), and for an
  event from inside a row `Runtime::item_key(&page, ev.node)` is the key
  of that row.
- Bad data — a duplicate `id` above all — refuses the WHOLE assignment:
  `set_items` returns an error that says why (G9101 to G9103), and the
  list keeps showing the last good items. Fix the data, assign again.
- Selection, keyboard navigation and activation belong to the `List`
  control (next recipe) — a plain `repeat` in a `Column`/`Scroll` is pure
  rendering.

---

## How do I make a selectable list (List)?

Put the repeat inside a `List` instead of a `Column`, and root each row in
a `ListItem` — the selectable/focusable/tappable unit (required, D121).
The chosen row's `ListItem` holds the universal `selected` (style it THERE),
the keyboard cursor is the `focused` state, `when held` gives WP press
feedback, and tapping a row reports `Activate` on that row. The List scrolls
itself — no `Scroll` wrapper, ever. A bare list already shows selection,
the cursor and press feedback (a selection fill and its echoes, D122);
styles like the ones below replace those defaults per state.

```gogo
style TaskLook padding=8 {
    when selected background=accent
    when held opacity=0.7
}
List picker select=many, spacing=2 {
    Label text="Today"
    empty { Label text="Nothing due today" }
    repeat tasks by $item.id {
        ListItem .TaskLook { Label text=$item.title }
    }
}
```

The data is handed over exactly as before (`set_items`). In a page of
TurboDot, `List picker on:activate=Open` gives `Handler::Open(key)`, the
key of the row's item. A host that reads gogo's events itself asks the
row for it:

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

- `select=one` (default) — the selection is one key or none; tapping selects,
  tapping the selected item again does NOT deselect (radio doctrine).
  `select=many` — taps toggle; a mouse picks one row with a plain click,
  flips one with Ctrl and picks a range with Shift. `select=off` — no selection at all, items
  just focus and activate (menus).
- Selecting keys whose items haven't loaded yet is fine — they sit
  **inert** and light up when the data arrives (select-then-load).
- The body is statics plus exactly ONE repeat, and each row template is
  ONE `ListItem` root — a drawn box like `Panel` (`background=`,
  `padding=`); multi-part rows lay out with a `Row`/`Column` inside it.
  A `when selected` on a node INSIDE the row never fires — the List drives
  the root (linted, G9014).
- The List's box is its VIEWPORT: unplaced, it expands to the space its
  parent offers and the rows scroll inside (statics scroll along, the
  cursor stays in view); `height=` pins it. Fixed content — statics and
  the `empty` text — counts into the minimum (D127), so a bare list shows
  its header and "none yet" line even in a HUG parent (a centered menu
  `Column`, a scrolling page) — but the ROWS starve there: provable cases
  warn at build time (G9015); the rest give no warning, and a host can ask
  `gogo_ui::layout::starved` which Lists got no room for a row. Fixes:
  `height=<epx>`,
  or `height=hug` to size to the items (a bare hug never scrolls —
  content past the screen overflows). `height=hug, max_height=400` is the
  full centered-menu arc: the block grows with the items until the cap,
  then the list scrolls.

---

## How do I show tabs?

Write a `Tabs`, with its tabs in a `layout` block: `Tab` lines for the
tabs that are always there, and a `repeat` for the ones that come from
data. One tab is always picked; a tap, the arrows with Enter, and
Ctrl+Tab pick another, and the strip pans when the tabs do not fit.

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

`template Tab` is the body of every `Tab` line that writes none: here
the notes' tabs, each with its title and a close button. "All notes"
writes its own body, with no button. `when selected` says how the
picked tab looks.

The build writes an enum of the tabs, named from the Tabs' name (`Tabs
tabs` gives `Tab`): `Tab::All` for the tab written out, and
`Tab::Note(key)` for a note's, with the key its `repeat` gives the row
(`by $item.id`). Every handler of the Tabs, and of a line inside a tab,
gets the tab first. `Handler::TabPicked(tab)`, from a tap or Ctrl+Tab, comes
with the tab picked already: the page shows what belongs to it (`show_tabs`,
below). The others:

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

No tab closes by itself. `TabClosed` is a request, from the tab's own
button, from Ctrl+W, or from the mouse's middle button; the page takes
the note out of its list and hands the strip its tabs again. The tab
before the closed one is picked then, with no event, so the page reads
the picked tab when it shows what belongs to it:

```rust
        pub fn show_tabs(&self, host: &mut Host<AppState>) {
            let items: Vec<Item> = self.open.iter().map(|(id, title)| Item::Record(vec![("id".to_string(), ItemValue::Int(*id)), ("title".to_string(), ItemValue::Str(title.clone()))])).collect();
            host.ui.set_items(NAMES.notes, &items).expect("an id and a title a note");
            let body: String = match host.ui.picked_tab(NAMES.tabs) {
                Some(Tab::Note(ItemKey::Int(id))) => self.open.iter().find(|(open, _)| *open == id).map_or(String::new(), |(_, title)| format!("Note: {title}")),
                _ => format!("{} notes are open.", self.open.len()),
            };
            host.ui.set_text(NAMES.body, &body);
            self.show_picked_tabs_page(host);
        }
```

- **Tabs down a side** are `layout Column`. The tour's page has both
  (`examples/tour/ui/tabs_page.gogo`); its side tabs are `Tabs side`,
  whose enum is `SideTab`.
- **What a tab shows under the strip** is the page's own: a `Label`
  here, and a whole page a tab in a box under it: the next recipe.
- **Pick a tab from code** with `host.ui.pick_tab(NAMES.tabs,
  &Tab::All)`. It raises no event.
- **Tabs that overlap**, as a browser's do: `layout Row spacing=-10`.
  The picked tab lies over its neighbours.
- **Tabs the user drags to another place** are `on:reorder=TabMoved`: the
  handler above gets the tab and its new place, and moves the note in its
  list. Without the line no tab drags.
- **A strip that turns into side tabs** on a wide window: a `when` that
  writes `tabs.layout = Column`, and a `template Tab for_layout=Column`
  for how a side tab looks (see "List", `template`, in the reference).

---

## How do I show a page a tab, and keep each as it was left?

A tab's content is often a page of its own: its own `.gogo` file, its
own struct, its own handlers. Set into one box with `set_child_page`,
each pick would free the page that showed and make the next from its
start: the note half typed in the tab the user just left is gone.

Write ONE `ChildPage` box beside the `Tabs`, with no `page=`, and show
the picked tab's page in it with `show_child_page`. The box keeps a
page a tab, each under a key, and shows one:

```gogo
Column width=fill, height=fill {
    Tabs tabs width=fill, height=hug, on:change=TabPicked, on:close=TabClosed {
        layout Row spacing=2 {
            Tab all padding=8 { Label text="All notes" }
            repeat notes by $item.id {
                Tab note padding=8 { Label text=$item.title }
            }
        }
    }
    // The picked tab's page.
    ChildPage content width=fill, height=fill
}
```

```rust
        fn show_picked_tabs_page(&self, host: &mut Host<AppState>) {
            match host.ui.picked_tab(NAMES.tabs) {
                Some(Tab::Note(key)) => {
                    let title: String = self.open.iter().find(|(id, _)| ItemKey::Int(*id) == key).map_or(String::new(), |(_, title)| title.clone());
                    // The closure runs only when the box keeps no page
                    // under this key yet.
                    host.nav.show_child_page(NAMES.content, key, move || NotePage::new(title));
                }
                _ => host.nav.show_child_page(NAMES.content, "all", || OverviewPage),
            }
        }
```

The key is the tab's own: a note's tab hands the key of its row, the
tab written out a word of the page's choice. `show_child_page` shows
the page the box keeps under that key. The closure makes the page, and
runs only when the box keeps none under the key yet.

The page of the tab that showed before stays kept, **asleep**:

- It is as it was left when its tab is picked again: what was typed
  in its field, where its `Scroll` was, its own child pages.
- It costs no frame: it is not laid out and not drawn, and gets no
  `frame`, no `needs_frames`, no `after_layout`, no touch and no key.
- It hears `covered` as it goes asleep, and `show` when it is picked
  again. `show` is where it writes what the program's state got while
  it slept. A field of it lets go of the caret first (the field keeps
  its text): no page out of sight is typed into.
- It still hears what every live page hears: `paused`, `quitting`,
  `focus_lost`, `memory_low`, `language_changed`.
- **Work that goes on while a tab is hidden** (a download, a session
  with a tool that answers later) belongs in the program's state
  (`App::frame`), not in the tab's page: the page asleep gets no call,
  and writes what the state holds when it shows again.

When a tab closes, its page goes with it (its `left`, then freed):
`host.nav.close_child_page(NAMES.content, id)`, in the handler of
`on:close=` above.

**When memory is short** (`Program::memory_low`, which a phone's OS
raises) TurboDot frees every page asleep, after its `left`. Its tab
stays, and the next pick makes the page again with the closure. A page
that should come back as it was writes `Restorable`, as a page that
comes back after the phone ended the program does, and the program
lists it once at its start (`program.restorable::<NotePage, _>()`).
TurboDot then saves the page before it frees it and makes it again
from that:

```rust
    impl Restorable<AppState> for NotePage {
        type Saved = NoteSaved;

        fn save(&self, host: &SaveHost<AppState>) -> NoteSaved {
            NoteSaved { title: self.title.clone(), draft: host.ui.text_of(NOTE.draft).unwrap_or("").to_string() }
        }

        fn restore(saved: NoteSaved, _app: &mut AppState) -> Option<NotePage> {
            Some(NotePage { title: saved.title, draft_at_restore: Some(saved.draft) })
        }
    }
```

`set_child_page` and `remove_child_page` still mean "one page in the
box": each frees every page the box keeps.

---

## How do I show a tree?

Write a `Tree`: a List whose rows sit at levels. Each row says how deep
it sits with `level=`, and a row that does not open says `leaf=true`.
A tap on a folder shows the rows that belong to it, and a second one
folds them away.

```gogo
Tree files width=fill, height=fill, indent=18, on:activate=FilePressed, on:open=FolderOpened {
    template TreeItem $title="" {
        Row spacing=6, padding=6 {
            Label arrow text=">", width=14
            Label title text=$title
        }
        when opened arrow.text="v"
        when leaf arrow.visibility=space_only
        when selected background=#2C2F38
    }
    empty { Label text="No files" }
    repeat rows by $item.path {
        TreeItem level=$item.level, leaf=$item.is_file, title=$item.title
    }
}
```

`template TreeItem` is the body of every row. A `when` in it answers the
row's state: a word with a name (`arrow.text`) is that part's, and a
word with none (`background=`) is the whole row's, from the Tree's left
edge to its right one. The arrow is a Label of
its own: `when opened` turns it for a row that is open, and `when leaf`
hides it for a row that does not open, keeping its room so a file's
title starts where a folder's does. `indent=18` moves a row's content
in 18 epx for each level; the row's own box stays as wide as the Tree.

The page hands the rows as ONE list, in the order they show with every
folder open: a folder, then what it holds. The Tree shows the ones
whose folders are open:

```rust
    fn row(path: &str, is_folder: bool) -> Item {
        let title: &str = path.rsplit('/').next().unwrap_or(path);
        Item::Record(vec![
            ("path".to_string(), ItemValue::Str(path.to_string())),
            ("title".to_string(), ItemValue::Str(title.to_string())),
            ("level".to_string(), ItemValue::Int(path.matches('/').count() as i64)),
            // A file is a leaf: it does not open, and shows no arrow.
            ("is_file".to_string(), ItemValue::Bool(!is_folder)),
        ])
    }
```

```rust
        fn show_files(&self, host: &mut Host<AppState>) {
            let mut items: Vec<Item> = Vec::new();
            for (path, is_folder) in FILES {
                items.push(row(path, *is_folder));
                if *path == "assets" && self.is_assets_read {
                    items.extend(ASSETS.iter().map(|file| row(file, false)));
                }
            }
            host.ui.set_items(NAMES.rows, &items).expect("a path, a title, a level and a leaf mark a row");
        }
```

Every handler of the Tree gets the row's key first, the value `by`
names (here the file's path), so the page never asks which row a
number is:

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

- **The last two** are what a right click on a row offers: see "How do I
  open a menu with a right click?".
- **A folder read when it is first opened** is a row with no rows after
  it yet. Opening it raises `on:open=` with `true`; the page reads the
  folder and hands the rows again. The folder is open already, and the
  rows that were open stay open: the Tree keeps them by key.
- **Open a row from code** with `host.ui.set_opened(NAMES.files,
  &ItemKey::from("src"), true)`. It raises no event.
- **Keep the open folders for the next start**: save
  `host.ui.opened_keys(NAMES.files).to_vec()`, and hand it back with
  `host.ui.set_opened_keys(NAMES.files, &keys)`.
- **The keyboard**: Up and Down walk the rows that show, Right opens a
  folder and then goes inside, Left closes it and then goes to the
  folder it is in, Enter presses.
- **A tree the file knows** (a settings tree) needs no code: write its
  rows out as `TreeItem` lines in the Tree's body, each with a name
  and its `level=` (`TreeItem fonts level=1, leaf=true,
  title="Fonts"`). A row's name is its key.
- The tour's page is `examples/tour/ui/tree_page.gogo`, its code the
  module `tree` of `examples/tour/src/lib.rs`.

---

## How do I show thousands of rows?

Say how tall a row is with `row_height=`, on the List or the Tree. It
then makes rows only for the items in view, some thirty for a screen,
however many items the code hands it:

```gogo
List log width=fill, height=fill, row_height=24, on:activate=LinePressed {
    template ListItem $text="" { Label text=$text }
    empty { Label text="Nothing yet" }
    repeat lines by $item.id {
        ListItem text=$item.text
    }
}
```

Nothing changes in the code: `set_items` takes all the items, and the
handler gets the pressed one's key.

When some rows are taller, give each kind of row a name and a template
of its own. Here an item whose `type` is `markdown` has a second line
under its title, and every other item is a plain row:

```gogo
Tree files width=fill, height=fill, row_height=24, on:activate=FilePressed {
    template TreeItem for_type=markdown, row_height=44, $title="", $about="" {
        Column padding_left=6 {
            Label text=$title
            Label text=$about, font_size=12
        }
    }
    template TreeItem $title="" {
        Label text=$title, padding_left=6
    }
    empty { Label text="No files" }
    repeat rows by $item.path {
        TreeItem type=$item.type, level=$item.level, leaf=$item.is_file, title=$item.title, about=$item.about
    }
}
```

- **Bring an item into view** with `host.ui.scroll_to_key(NAMES.files,
  &ItemKey::from("docs/spec.md"))`.
- **Keep the same rows in view while items change.** A file deleted above
  them, or a row that grows, moves every row under it. Ask for the first
  row in view before the change, `host.ui.row_at_top(NAMES.files)`, and
  hand it back after it with `host.ui.set_row_at_top(NAMES.files, &at)`.
  Saved with your settings, it puts the list back at the next start: it
  names an item, where `scroll_of` is a distance.
- **Keep what a person changes in the item.** A row that leaves the view
  is used for another item, so a `Check` takes its side from a field
  (`selected=$item.is_done`), and the handler of its `on:change=` writes
  the field and hands that item again (`set_item`, in the next recipe). A control with no such field is a
  build warning.
- **Some hundred rows need none of this.** A List with no `row_height=`
  makes them all, takes rows of any height, and keeps what is typed into
  them.

---

## How do I show a progress bar in each row?

Give gogo's own `ProgressBar` the item's number:

```gogo
View downloadsPage {
    List downloads width=fill, height=fill, select=off {
        empty { Label none text="No downloads" }
        repeat rows by $item.file {
            ListItem {
                Column padding=6, spacing=6 {
                    Label title text=$item.file
                    ProgressBar bar value=$item.percent, width=fill
                }
            }
        }
    }
}
```

The page hands the rows once. When one download moves on, it hands that
ONE item again:

```rust
                Handler::More => {
                    self.song_percent = (self.song_percent + 25).min(100);
                    host.ui.set_item(NAMES.rows, &download("song.mp3", self.song_percent)).expect("a file and a percent");
                }
```

- **`set_item` finds the row by the item's key**, the field `by` names
  (`file` here), and writes that row alone. It returns `Ok(false)` when
  no item has that key: new items and deleted ones take `set_items`.
- **The bar glides to a new value of its own item**, as its `transition`
  says. A row that is used for another item shows that item's bar at
  once.
- The tour's page is `examples/tour/ui/downloads_page.gogo`, its code
  the module `downloads` of `examples/tour/src/lib.rs`.

---

## How do I build a slider or a knob of my own?

When input must become a VALUE, give a widget a `behavior` line: the
behavior turns the finger into `$value`, and slots the value drives show
it. For a slider shape the stock behavior does it all:

```gogo
widget Fader $value=0, $min=0, $max=100, $step=0 {
    behavior slider by $value in $min..$max, step=$step   // the stock slider behavior
    // `held` IS the drag state — the runtime's gesture tracking maintains
    // it (D181); a behavior never writes a state
    state_builtin hovered, focused, disabled, held
    signal value_changed(f64), drag_started, drag_ended
    transition duration=0.12, easing=cubic_out  // an unstyled Fader still glides

    // The behavior's events are the root's: they raise the signals.
    Layers on:change=emit(value_changed), on:press=emit(drag_started),
        on:release=emit(drag_ended) {
        slot track width=fill, height=24, background=charcoal {
            slot progress automatic=length by $value in $min..$max { Rectangle color=accent }
        }
        slot label { Label text=$value }  // updates as it drags
        slot thumb automatic=position by $value in $min..$max { Circle width=20, height=fill, color=white }
    }
}

Column width=fill, spacing=10 {
    Fader gain value=25, width=fill, on:value_changed=GainChanged,
        on:drag_started=GainGrabbed, on:drag_ended=GainLetGo
    Fader vol  value=50, width=fill, on:value_changed=VolumeChanged {
        when held opacity=0.85
    }
}
```

The page hears a Fader through the signals its line wires:
`Handler::GainChanged(f64)` once per release that changed the value,
`GainGrabbed` as a drag begins, and `GainLetGo` after it ends, a
cancelled drag included. A signal no line wires (the second Fader's drag
ends) goes nowhere.

Every automatic coupling is fully spelled — the kind (config in its
parens for the radial kinds), the driver after `by`, the range after
`in`. The forms at a glance:

```gogo
slot fill  automatic=length by $value in $min..$max
slot thumb automatic=position by $value in $min..$max
slot mark  automatic=presence by selected
slot wedge automatic=arc(from=-135, sweep=270) by $value in $min..$max
slot dot   automatic=angle(from=-135, sweep=270) by $value in $min..$max
```

A switch is the other stock behavior — `behavior toggle by $value in
$min..$max` over a `slot track` holding a `slot thumb`: a tap glides to
the other end, a drag settles nearest, Enter/Space flip. Its thumb stands
at the right when it is on; with `automatic=position by $value in
$max..$min` at the left, as in gogo's own `OnOffSwitch`.

A shape neither fits (a knob, a vertical fader) is a behavior of your own:
a Rust type implementing `gogo_ui::Behavior` that only ever sees values —
the value triad and the slots as widget-local rects — and writes only
the value. The runtime keeps everything else (`held`, `press`/`release`,
`edit`/`change`, restore on cancel, the glide):

```rust
/// A vertical fader: the value follows y over the track, bottom = min.
#[derive(Default)]
struct VFader;

static VFADER: BehaviorSpec = BehaviorSpec { name: "vfader", slots: &["track"], keys: KEYS_ARROWS, payload: Payload::Number };

impl VFader {
    fn apply(cx: &mut Cx, y: Epx) {
        let track = cx.slot(0); // the spec's slot order
        cx.set_fraction((track.y + track.h - y) / track.h); // snaps to step=, clamps
    }
}

impl Behavior for VFader {
    fn spec(&self) -> &'static BehaviorSpec {
        &VFADER
    }
    fn began(&mut self, cx: &mut Cx, at: PointEpx) -> Claim {
        Self::apply(cx, at.y);
        Claim::Take
    }
    fn moved(&mut self, cx: &mut Cx, at: PointEpx) {
        Self::apply(cx, at.y);
    }
    fn key(&mut self, cx: &mut Cx, action: KeyAction) -> bool {
        match action {
            KeyAction::Increment => cx.set_value(cx.value() + cx.key_step()),
            KeyAction::Decrement => cx.set_value(cx.value() - cx.key_step()),
            _ => return false, // Home/End: not ours
        }
        true
    }
}
```

Two registrations, then the file names it:

```rust
    // The compiler checks the `.gogo` text against the spec (slots, keys).
    let options = CompileOptions { behaviors: &[VFADER], ..CompileOptions::default() };
    let compiled: Compiled = compile_with(VOLUME, &|_| None, options);
    assert!(!has_errors(&compiled.diags), "{:?}", compiled.diags);
    let mut host: Hosted = Hosted::new(compiled.page, 360.0, 640.0);
    // While the program runs, the page's Input finds the behavior by name.
    host.input.register(Box::new(VFader));
```

```gogo partial
widget Vol $value=5, $min=0, $max=10, $step=0 {
    behavior vfader by $value in $min..$max, key_unit=10%
    state_builtin focused, held
    keys home_end                     // the behavior leaves Home/End: yours to claim
    Layers width=40, height=200 { slot track width=fill, height=fill { Rectangle color=charcoal } }
}
```

`began` returns `Claim::Pass` to let a press go on as if there were no
behavior (a knob that turns only from its handle). Dragging writes the
value directly; a tap's settle, a key step or a code write glides through
the `transition` rule. The arrows, Home/End AND the mouse wheel all reach
the behavior as logical actions — a vertical wheel tick is
`Increment`/`Decrement` on the instance under the pointer, no focus
needed. `text=$value` keeps the label current: any property in the body
that reads `$value` follows a drag, a key step and a code write. A shown
number rounds to 0.1 by default; `round($value, 1)` picks another step. The
position thumb takes its width from its content — give the Circle a real
width (`width=20`), not `width=fill`.

---

## How do I restyle a widget's parts (slots)?

Point a style at the widget with `for=` (always the first property) — slot
paths and state names are then checked as you type:

```gogo partial
style ThinFader for=Fader, slot.track.height=4, slot.thumb.size=8 {
    when held    slot.thumb.scale=1.2
    when focused slot.track.background=accent
}

Fader vol .ThinFader value=50
Fader gain slot.track.corner_radius=3, value=25   // one-off: no style needed
```

- Typos die at the declaration: `slot.thmb` lists the real slots,
  `when hovred` lists the real states, and a driven property
  (`slot.thumb.halign`) errors — the value moves it, you style its look.
- Slot responses in `when` take the motion words (`scale`, `translate.x`,
  `rotate`), `opacity`, `background` and `border_color`. The rest of the box
  family (`corner_radius`, `border_thickness`) is the region's base look: it
  goes on the style line, and in a `when` it is an error (G3002).
- A plain style (no `for=`) may respond to `held` too — it's checked
  where you apply it, and works on any press surface (buttons, `ListItem`
  rows, sliders, widgets declaring `state_builtin held`).

---

## How do I restyle the built-in Slider?

The built-in `Slider` draws its own parts: a `track`, the `fill` that
grows with the value, and a `thumb`. A `for=Slider` style (or a slot path
on the instance line) can restyle three things today: the track's color,
the track's corners, and the fill's color.

```gogo
$track = #34495E

style ThinSlider for=Slider, slot.track.corner_radius=0, slot.track.background=$track,
    slot.fill.background=accent

Slider volume .ThinSlider value=50, min=0, max=100, step=5
Slider gain slot.track.background=$track, value=25   // one-off: no style needed
```

Any other slot word on a built-in Slider is a build error that lists those
three (G3002). To give every slider in the app the look, name the style in
a theme entry:

```gogo
style ThinSlider for=Slider, slot.track.corner_radius=0
theme {
    Slider .ThinSlider    // every Slider: this look
}
Slider plain value=1
```

A slider that needs more (its own thumb, a label that follows the value,
another shape) is a widget with `behavior slider`: see "How do I build a
slider or a knob of my own?". Its slots are yours to draw and to restyle.

---

## How do I animate a panel entrance (choreography)?

For anything beyond A→B state changes, declare a named `anim`. An anim is a
chain of steps — every line says when it runs: `and` joins the previous
step (they run together), `then` starts after it. Each line targets
`nodeName.property.path`; `duration_each=` on the header is every step's
default (per-step by NAME — it is never the anim's total):

```gogo partial
anim appear duration_each=0.5, easing=cubic_out {
    listBrush.translate.x from=-60, to=0
    and panelMiddle.opacity from=0, to=1, duration=0.3   // its own wins
    and imgArrow.translate.x {
        key t=0,   v=14, jump=true
        key t=0.8, v=0,  easing=cubic_out
        key t=0.8, v=4,  jump=true        // same t twice = discontinuity
        key t=1.0, v=0                    // easing defaults to linear
    }
    then imgArrow.scale to=1.05, duration=0.08, autoreverse=true
}
```

Motion words (`translate`/`scale`/`rotate`/`opacity`) use a visual-only
channel — layout never moves, containers can't stomp it, and it works on any
node (no restructuring a tree to animate it). An anim line on a size, a
margin or a padding (`card.width to=200`) moves the box itself, and the
box and what is around it are laid out again on every frame of the play;
where only the picture has to move, a motion word does it with no new
layout.

- `from`/`to` is shorthand for two keys. `to=` alone starts from the LIVE
  value when the step begins (interruptible fades); `from=` pins the start,
  and on the first step that moves a property it holds from play start.
- Key `t` is in seconds; a keyframed line's duration **is** its last key's `t`.
- `jump=true` sets the value instantly (no interpolation into that key).
- `then` waits for the whole `and`-cluster before it (longest member,
  autoreverse's way back included); a pause in the chain is its own step
  (`then delay=0.3`), and a signed `offset=` shifts any step but a pause
  (negative overlaps the previous step's tail).
- Crossing dependencies graduate to named `group`s + `after=` (next
  recipe); staggering wearers to `each` blocks ("How do I stagger buttons
  into a menu?").

Play it from code. On a page compiled while the program runs, an anim is
found by its name:

```rust
    // An anim's id on a page compiled while the program runs.
    let appear: StrId = host.page.intern_lookup("appear");
    host.rt.play_id(&host.page, appear, Finish::Nothing); // restarts if already running
```

A build generates an `enum Anim` per page, and the call is then
`rt.play(&page, Anim::Appear, Finish::Nothing)`: a misspelled anim does
not compile.

---

## How do I sequence animations across nodes? (dim, then drop)

`then` already sequences across nodes — lines keep their dotted targets, so
a chain choreographs several controls. `group` blocks come in when steps
SHARE timing words, or when a step must be referenced by name (`after=` —
the escape hatch for dependencies that cross the `and`/`then` flow):

```gogo partial
anim openMenu {
    group dim { backdrop.opacity to=0.6, duration=0.15 }
    then group drop duration_each=0.25 {          // starts when dim ends
        menu.translate.y from=-40, to=0, easing=back_out
        and menu.opacity from=0, to=1
    }
    group flash after=dim { backdrop.scale to=1.02, duration=0.1 }
}
```

- `then` waits for the previous step's whole cluster; `after=dim` starts
  when THAT group's chain completes, no matter what else runs — a
  referenced step stands alone (no connective; the reference places it).
  To overlap an anchor's tail, shift with `offset=` (`after=dim,
  offset=-0.05`). Unknown names and cycles are build errors — retiming
  `dim` never breaks what follows it.
- `group duration_each=` is each inner step's default (a line's own
  `duration=` wins) — never the group's total; names are opt-in, only
  referenced groups need one.
- `self` works as a target too (`self.scale to=1.05`) — handy for anims
  attached to a style's `transition ... anim=`.
- Inside an `each` block, lines drop the target prefix — the `each` names
  it once for every line (next recipe). `play <anim>` runs a whole other
  anim as one step of the chain.

---

## How do I stagger buttons into a menu? (slide, settle, pop)

`each` names the wearers (every wearer of a style, in file order), its body is
a step chain every wearer copies, and `stagger_by` shifts each successive
copy:

```gogo
style MenuButton width=220, height=48 {
    transition duration=0.08                  // press in/out feel
    when held background=#FFFFFF22
}

Column menu halign=center, valign=center, spacing=12, on:show=play(appear) {
    Button newGame  .MenuButton text="New Game"
    Button settings .MenuButton text="Settings"
    Button quit     .MenuButton text="Quit"
}

anim appear duration_each=0.2 {
    each .MenuButton stagger_by=0.1 {
        translate.y from=40, to=0, easing=back_out   // settle = overshoot
        and opacity from=0,  to=1
        then scale.x to=1.05, duration=0.08, autoreverse=true   // a little pop
    }
}
```

- `from=` values are asserted and HELD from play start, so the later buttons
  never flash at their final spot while waiting out the stagger.
- `then` means "when the slide-and-fade cluster ends" — retime the slide
  and the pop follows.
- `autoreverse=true` plays the pop out and back (WPF AutoReverse).
- With `stagger_by` > 0 the each's length depends on how many wearers play
  it, so nothing may sequence AFTER the each — keep it the tail of its
  chain.
- More wiggle than `back_out`'s single overshoot? `easing=elastic_out,
  oscillations=2`. Springy words map to the WPF easings: overshoot/settle →
  `back`, a landing with weight → `spring`, wiggle → `elastic`, bouncing → `bounce` (see REFERENCE
  "Easing" for the parameters).

---

## How do I play an animation on a state change?

A value that simply holds while the state holds needs no anim — write it
in the `when` (`when held scale=0.95`, see the shrink recipe). Reach for
`anim=` when the flip deserves *choreography* — keyframes, overshoot, several
properties on their own clocks. Point a `transition` rule's `anim=` at a
named anim:

```gogo partial
anim pressBounce {
    self.scale {
        key t=0,    v=1.0
        key t=0.1,  v=0.92, easing=cubic_out
        key t=0.25, v=1.0,  easing=back_out
    }
}

style ToolButton background=charcoal {
    transition any -> held duration=0.1,  easing=cubic_out, anim=pressBounce
    transition held -> any duration=0.15, easing=cubic_out
    when held background=accent
}
```

`self` inside a style's anim targets whichever node the style is applied to.

`anim=` runs the choreography; `duration`/`easing` on the same rule time the
state's *plain* responses (`background` here). Without them the plain
responses change **instantly** — predictable, but an instant color pop next
to a smooth scale reads as a bug, so time them whenever a rule carries an
anim. Leaving the state cancels the anim: what the anim moved goes back at
once, and the plain responses tween back with the leaving rule's timing.

---

## How do I animate parts of a button differently on press?

A button with named internals is a widget — and a widget can carry its own scoped
`anim` and `style`, targeting its internal nodes by name. Here the icon "pops" and
the caption "shakes" on press:

```gogo
widget FxButton $icon="", $text="" {
    signal pressed

    anim pressFx {
        icon.scale {
            key t=0,   v=1.0
            key t=0.1, v=1.25, easing=cubic_out   // pop out fast
            key t=0.3, v=1.0,  easing=back_out    // settle with overshoot
        }
        and caption.translate.x {
            key t=0,    v=0
            key t=0.05, v=-3
            key t=0.10, v=3
            key t=0.15, v=-2
            key t=0.20, v=1
            key t=0.25, v=0                       // shake = decaying jitter keys
        }
    }

    style Root background=charcoal {
        transition any -> held anim=pressFx
        transition held -> any duration=0.15, easing=cubic_out
        when held background=accent
    }

    Button .Root on:activate=emit(pressed) {
        Row spacing=6 {
            Image icon source=$icon
            Label caption text=$text
        }
    }
}
```

Every instance gets the behavior:

```gogo partial
FxButton paintButton icon="res://icons/brush.png", text="Paint", on:pressed=Paint
FxButton undoButton  icon="res://icons/undo.png",  text="Undo",  on:pressed=Undo
```

Notes:
- One `anim` holds both effects — tracks run in parallel.
- Widget-scoped anims and styles see the widget's internal names (`icon`,
  `caption`) and are invisible outside it.
- Leaving the state puts what the anim moved back to base at once (the
  leaving rule times only the plain responses); tracks that end at their
  base value (the shake ends at 0) need no undo.
- Rapid press/release is safe: entering a state cancels its exit tween
  (and vice versa), always starting from current values.
- Scaling pops from the center: `scale` and `rotate` turn about the box's
  center unless `pivot=` says otherwise (the WP tilt feel).
- The `$icon=""` default is safe: an empty string on a picture property
  means no picture. A *non-empty* `res://` path that names no file is still
  a build error.
- Names you invent share one convention: camelCase for nodes and anims
  (`caption`, `pressFx`), PascalCase for widgets and styles (`FxButton`, `Root`).

---

## How do I trigger an animation declaratively?

`on:show` and `on:hide` fire when the node is shown or hidden:

```gogo partial
Panel optionsPanel on:show=play(appear), on:hide=play(disappear) {
    ...
}
```

`on:hide` plays the animation first and hides the node when it finishes — the
deferred hide everyone otherwise hand-rolls wrong once. Showing during a running
hide cancels it and plays the show animation from current values (same
interruption rule as states). `play(name)` is a call value: an ident plus
parenthesized argument, naming an anim in scope.

Arrangements flip declaratively the same way — no host handler needed:

```gogo partial
Button settingsButton text="Settings", on:activate=go(settings)
Button backButton     text="Back",     on:activate=go(base)
```

---

## How do I slide a page in and out?

A page says in its own file how it comes and goes, with a
`page_transition` block and its name on the page's root. The block has
four slots, one for each way a page moves:

- `forward_enter`: the page opens.
- `forward_exit`: another page opens over it.
- `back_exit`: Back takes the page away.
- `back_enter`: the page over it left, and it shows again.

Each page plays the slots of its own block. When B opens over A, A
plays its `forward_exit` and B its `forward_enter`. At Back, B plays
its `back_exit` and A its `back_enter`.

```gogo
style SlidingPage page_transition=slide

page_transition slide {
    // In from the right, slowing down. Solid a little before it is in place.
    forward_enter {
        translate.x from=60, to=0, duration=0.3, easing=cubic_out
        and opacity from=0, to=1, duration=0.24
    }
    // Stays as it is under a page that opens over it.
    forward_exit { }
    // Out to the right, speeding up.
    back_exit {
        translate.x to=60, duration=0.2, easing=cubic_in
        and opacity to=0, duration=0.2
    }
    // Back in from the left, half as far.
    back_enter {
        translate.x from=-30, to=0, duration=0.2, easing=cubic_out
        and opacity from=0, to=1, duration=0.16
    }
}

View settingsPage .SlidingPage background=#17181C {
    Label title text="Settings"
}
```

- All four slots are written. One that does nothing is empty:
  `forward_exit { }`.
- A step in a slot names no node: `translate.x`, not
  `settingsPage.translate.x`. It moves the whole page.
- In a program the style and the block sit in a file of their own
  (`sliding_page.gogo`). A page that slides says
  `uses "sliding_page.gogo"` and puts `.SlidingPage` on its root.
- A page with no `page_transition=` is in place at once and gone at
  once, and the page under it does not move for it.
- `wait_for_completion=true` on `forward_exit` or `back_exit` holds the
  other page back until this one is gone:
  `back_exit wait_for_completion=true { … }`. Without it both pages move
  at the same time.
- A page that takes another's place (`Nav::replace`) opens as any page
  does. The page it replaces plays its `forward_exit` and stays under
  the new page until that one is in place.
- When the person goes on while a transition plays, the pages jump to
  where that transition ends, and the next one starts.
- A program's first page plays its `forward_enter` when the program
  starts. To have it in place at once and still come back from the
  left, give it a block of its own with three empty slots and a
  `back_enter`.
- TurboDot plays the slots. A host of your own plays one with
  `Runtime::play_page_slot`.
- `translate` and `opacity` move the picture only. The page is laid out
  once, however long the slide is. TurboDot goes one step further for
  a page's root: it moves and fades the page's finished picture, so no
  node is drawn again on any frame of the slide. A touch during the
  slide lands where the page is laid out.
- What the host draws in the page with its own code (a GPU picture, a
  child page) moves and fades with the page.
- On TurboDot the page under hears each step in its code: `covered` as
  a page opens over it, `show` as that page starts to leave, `arrived`
  once it is off screen. A main screen hides its bars in `covered`,
  shows them again in `show`, and shows its ad banner in `arrived`, when
  nothing slides over it any more.
- The page that leaves lets go of the caret as it starts to leave, as a
  tap beside its field would: a field whose text the user changed since
  tapping it commits, and the page hears that `change` before its
  `left`. A page that another page opens over does the same, before its
  `covered`: a field holds the caret only on the page on top. A layer
  (`add_layer`) that shows a node taking touches over the field, such
  as a dialog's dark sheet, takes the caret the same way; a toast that
  takes no touch there does not. A page that comes back, cached or
  uncovered, has no caret, so a phone's keyboard stays down until the
  user taps a field.

---

## How do I bring a page's boxes in one after another?

Mark each box that moves by itself with `page_item=true`, and move them
with `each page_item` in a slot of the page's `page_transition`:

```gogo
page_transition rows order=top_down, stagger_by=0.04, stagger_max_total=0.3 {
    forward_enter {
        each page_item {
            translate.y from=24, to=0, duration=0.3, easing=cubic_out
            and opacity from=0, to=1, duration=0.2
        }
    }
    forward_exit { }
    back_exit {
        opacity to=0, duration=0.15
    }
    back_enter { }
}

View listPage page_transition=rows, background=#17181C {
    Column spacing=8 {
        Label title page_item=true, text="Notes"
        Label first page_item=true, text="Milk"
        Label second page_item=true, text="Bread"
    }
}
```

- Only the items on screen take part, so a long list costs what the
  screen shows. A row of a `repeat` is an item when its box says
  `page_item=true`.
- A page with no `page_item` is one item: its `View`.
- `order=` says which item starts first: `file` (as written),
  `top_down`, `bottom_up`, `left_right`, `right_left`, `diagonal`,
  `from_tap` (the nearest to where the person pressed; `top_down`
  after a key), `random`. `order=reversed(diagonal)` is an order from
  its other end. An `each` line may write its own `order=` for its
  slot: with `order=reversed(top_down)` on the `each page_item` of
  `back_exit` and `back_enter`, Back plays from the bottom up.
- `stagger_by=` is how many seconds each item starts after the one
  before it. `stagger_max_total=` caps the wait of the last one: 40
  rows at 0.04 would take 1.6 seconds, and with
  `stagger_max_total=0.3` the gap shrinks so that the last row starts
  at 0.3.
- `pressed_item=last` on the block's line: the row the person pressed
  leaves after every other one, as on Windows Phone. It holds for the
  two exit slots, and does nothing after a key.
- A slot takes bare steps for the whole page and one `each page_item`,
  in any order. A `page_item` inside another does not build.

---

## How do I turn a page in and out, as on Windows Phone?

gogo has thirteen of its own:

| Name | What a person sees |
|---|---|
| `turnstile` | The whole page swings on its left edge, like a revolving door. |
| `feather` | The items peel away one at a time, all hinged on the page's left edge. |
| `continuum` | `feather`, and the item that was pressed flies to the next page: a box of each page says `page_shared_as=` with the same label, here a row of a list and the title of the page it opens. |
| `ripple` | `feather` as a wave from where the person pressed: an item starts later the further its middle is from the press, 0.0006 s for each epx. |
| `swivel` | Each item flips about its own middle line and lands with a little spring, like a departures board: `easing=spring` goes an eighth past its end, a little back under it, and rests. |
| `tiles` | Each item turns over about its own middle, in a wave from the top left corner, like live tiles. |
| `zipper` | `feather` from both sides: one item swings on the page's left edge, the next on its right edge, and so on down the page. |
| `domino` | Each item falls over backward on its own bottom edge, one after another, and stands up again with a spring. |
| `flap` | The items hinge on the page's top edge and swing back, like a garage door. |
| `burst` | The items blow outward and toward you from where you pressed, and the next page comes in from far away. |
| `revolve` | The two pages are faces of a cube that pulls back, turns and settles. |
| `blinds` | The page is cut into eight strips side by side, and each one turns over to show the next page on its back. |
| `louvers` | `blinds` in rows: six strips one under another tilt open from the top down, like a shutter. |

1. Write `page_transition=feather` on a page's `View`. No block, no
   `uses`.
2. Mark each box that moves by itself with `page_item=true`.

```gogo
View peoplePage page_transition=feather, background=#17181C {
    Column spacing=8 {
        Label title page_item=true, text="People"
        Label first page_item=true, text="Ada"
        Label second page_item=true, text="Grace"
    }
}
```

**To see one's block** in Storvald: hold Ctrl and click the name after
`page_transition=`, or press F12 with the caret on it. The docs under
the text show the block as gogo has it. Any other word of a `.gogo`
file shows its docs the same way.

**To change one**, press "Copy into my project" under that block.
Storvald writes it to `page_transitions/feather.gogo` beside your
pages, adds the `uses` line to the page and opens the copy. A block of
yours is used in place of gogo's of the same name.

In another editor, copy the block from
[gogo's own files](https://github.com/nokola/storvald/tree/main/crates/gogo-ui/src/own_page_transitions) into a
file the page `uses`. `feather`, as gogo has it:

```gogo
page_transition feather pivot_page=0x0.5, order=top_down, stagger_by=0.042, stagger_max_total=0.48, pressed_item=last {
    forward_enter {
        each page_item {
            rotate.y from=-48, to=0, duration=0.5, easing=expo_out
            and opacity from=0, to=1, duration=0.02
        }
    }
    forward_exit wait_for_completion=true {
        each page_item {
            rotate.y to=80, duration=0.28, easing=expo_in
            and opacity to=0, duration=0.021, offset=0.259
        }
    }
    back_exit wait_for_completion=true {
        each page_item {
            rotate.y to=-48, duration=0.28, easing=expo_in
            and opacity to=0, duration=0.021, offset=0.259
        }
    }
    back_enter {
        each page_item {
            rotate.y from=80, to=0, duration=0.5, easing=expo_out
            and opacity from=0, to=1, duration=0.02
        }
    }
}

View peoplePage page_transition=feather, background=#17181C {
    Column spacing=8 {
        Label title page_item=true, text="People"
        Label first page_item=true, text="Ada"
        Label second page_item=true, text="Grace"
    }
}
```

- The two curves are what makes it a Windows Phone turn.
  `expo_in` leaves: slow for most of its time, then away at once.
  `expo_out` arrives: there almost at once, then settling. A box that
  leaves stays solid until the last frames of its turn, and one that
  comes is solid from its first, so a person sees the turn and not a
  fade.
- `rotate.y` turns a box about the line that goes up and down, as a
  door turns; `rotate.x` about the line that goes across, as a flap
  does. The right side and the top go away for a positive angle.
- `pivot_page=0x0.5` hinges every item on the page's left edge,
  `0.5x0` on its top edge. Without it each item turns about its own
  `pivot=`, its middle when not written.
- `pivot_item=0.5x1` hinges each item on its own bottom edge, whatever
  the box's `pivot=` says: `domino`. A block takes `pivot_page=` or
  `pivot_item=`, not both.
- `every_other_item=mirrored` plays each slot as its mirror image,
  left to right, for the second item, the fourth and so on, counted in
  the block's `order=`: `rotate.y`, `rotate` and `translate.x` go the
  other way, and the block's hinge is on the other side. `zipper` is
  `feather` with that word: one item swings on the page's left edge,
  the next on its right edge.
- One camera, in front of the page's middle, sees every item, so the
  items turn as one page does.
- A row half under a list's edge stays cut along that edge while it
  turns.
- `field_of_view=90` on the block's line is how wide the camera sees
  the boxes the block turns, in degrees from 1 to 170: a wide one turns
  deep, a narrow one almost flat. 57 with no word, as on Windows Phone.
  It is measured on the page's longer side, so a wide window turns as
  deep as a high one.
- `translate.z to=260` brings a box toward you, in epx: nearer is
  larger, and further from the page's middle. Under zero it goes away.
- `pivot_depth=0.5` puts the point the items turn about behind the
  page, in widths of the page. With `pivot_page=0.5x0.5` two pages turn
  as two faces of one cube: `revolve`. `back_side=hidden` beside it
  draws no face that the camera would see from behind, mirrored.
- `brightness to=0.3` darkens a box and all in it as it turns away; it
  stays solid.
- `each page_item as $item { … }` names the item, and a step's number
  may then be a calculation that reads it:
  `translate.x to=150 * $item.direction_from_tap.x` moves each item
  away from where the person pressed, as `burst` does, and
  `offset=0.0006 * $item.distance_from_tap` starts each item later the
  further it is from the press, as a wave: `ripple`.
- `each page_strip columns=8 { … }` in the place of `each page_item`
  cuts a picture of the page into eight strips side by side, and its
  steps move each strip: `blinds`. `rows=6` cuts it into six, one under
  another: `louvers`. The picture is made once, when the slot starts.
  What changes on the page while the slot plays is not seen in it. A
  page in one of its boxes and what a `Surface draw=gpu` draws are in
  the picture, as they are when it is made.
- For a strip of the page that comes to start as its twin of the page
  that goes ends, no exit waits, and the enter's line starts later by
  the exit's time: `each page_strip columns=8, offset=0.28 { … }`.
- Code picks another block of your files:
  `host.ui.set_page_transition(ui::turns::PageTransition::Tiles)` in
  the page's `loaded` for how it comes in, and on the page that opens
  another before `host.nav.go(…)` for how that page goes. The build
  writes `enum PageTransition` once for a file of blocks, in a module
  named as the file (`ui/turns.gogo` is `ui::turns`): the same
  variant names the block on every page that uses the file. The blocks
  a page's own file writes are in the page's module
  (`people_page::PageTransition`).
- Code picks among gogo's own on any page: the next recipe.
- A tool with sliders turns two numbers of every block at once, on top
  of what the files write:
  `host.nav.set_page_transition_tuning(PageTransitionTuning { stagger_scale: 2.0, field_of_view_deg: Some(90.0) })`.
  `stagger_scale` stretches `stagger_by=`, `stagger_max_total=` and
  the starts a calculated `offset=` gives the items, and
  `field_of_view_deg` takes the place of each block's `field_of_view=`.
  The tour's "Transitions" page has a slider for each. A program's own
  look belongs in its file.
- A page that opens in a box (`open_pages_inside=true`) comes and goes
  the same way: the page under it in the box plays its `forward_exit`,
  and the new one waits for it where that slot says
  `wait_for_completion=true`.
- A box that turns may be drawn past the sides of its page. The window
  cuts a page that covers it. For pages in a box, write
  `clip_contents=true` on the `ChildPage` line: the box cuts its pages
  at its own sides, and no letter lands on the bar beside it. The
  tour's `transitions_page.gogo` does.
- A `Surface` with `draw=gpu` turns with its page or its item, and a
  page in a box (`ChildPage`) turns with the box: nothing to write.
  The tour's shop page comes in by `turnstile` with its model.
- The first transition of a program that turns a row under a list's
  edge compiles a shader: that frame takes longer.

---

## How do I let a person pick how pages turn?

Give the page one of gogo's own page transitions from code, by
`OwnPageTransition`. It works on any page: the page's file writes
nothing for it.

The tour's "Transitions" page picks by the list in its bar
(`examples/tour/src/transitions.rs`):

```rust
fn block_of(effect: Effect) -> OwnPageTransition {
    match effect {
        Effect::Turnstile => OwnPageTransition::Turnstile,
        Effect::Feather => OwnPageTransition::Feather,
```

```rust
fn play_picked(host: &mut Host<AppState>) {
    host.ui.set_page_transition(block_of(host.app.lab.effect));
```

- Call `set_page_transition` in the page's `loaded` for how the page
  comes in, and on the page that opens another before `host.nav.go(…)`
  for how that page goes.
- Until code picks, the page plays what its `View` names.
- A block of yours with the name of one of gogo's own, in a file the
  page uses, is picked in its place.
- The first pick of a block compiles it, once for the program. A page
  holds only the blocks it was given.

---

## How do I make the pressed item fly to the next page?

A row's photo grows into the photo of the page it opens; a name in a
list becomes that page's title. Both boxes say `page_shared_as=` with
the same label, and the page that comes says that such boxes fly:

```gogo
page_transition person {
    forward_enter {
        each page_shared_item { fly duration=0.5, easing=expo_out }
    }
    forward_exit { }
    back_exit { }
    back_enter { }
}

// The person's page: its large photo carries the label.
View personPage page_transition=person {
    Panel portrait 240x240, background=#5B8CFF, page_shared_as=person_photo
}
```

```gogo
page_transition people {
    forward_enter { }
    forward_exit { }
    back_exit { }
    // At Back the photo flies down into the row it came from.
    back_enter {
        each page_shared_item { fly duration=0.5, easing=expo_out }
    }
}

// The list: each row's small photo carries the same label.
View peoplePage page_transition=people {
    Column {
        Panel anna page_item=true, width=fill, height=64 {
            Panel annaPhoto 48x48, background=#5B8CFF, page_shared_as=person_photo
        }
        Panel boris page_item=true, width=fill, height=64 {
            Panel borisPhoto 48x48, background=#5B8CFF, page_shared_as=person_photo
        }
    }
}
```

- The box that comes starts where the other one is, as large as fits
  inside it, and fades in as it grows into its own place. The other one
  flies the same way and fades out. Two same pictures read as one that
  grows.
- **Which row's box flies:** the one in the item that was pressed. A
  page opened with no press (by code, by a key) names it before
  `host.nav.go(…)`: `host.ui.set_page_shared_item(NAMES.boris_photo)`.
  With neither, a label that several boxes on screen carry flies none.
- While its page leaves, the pressed row's box stays lit where it is,
  above both pages; its row may turn away under it.
- A slot may hold both lines: `each page_shared_item { … }`, then
  `and each page_item { … }` for the boxes that come one after
  another. gogo's own `continuum` does.
- **The animation box is determined by what the node draws.** A
  `Label` flies by the box of its text and an `Image` by the box of
  its picture, whatever room the node takes: a title that fills its
  row starts with its letters exactly on the letters of the name it
  flies from. A `Button` with `text=` and no body of its own flies by
  its text too, and its plate goes along: a row of a list is often a
  Button as wide as the page. Any other box flies by its own rectangle.
  The same holds for a text with `text_fit=stretch` and a picture with
  `fit=cover` or `fit=distort`, which fill their boxes.
- **A label is on two pages.** A program in which one page alone
  carries a label does not build: its box would never fly.
- Nothing flies with page transitions off, or when the page that
  leaves shows no box of the label.

---

## How do I let a person turn motion off?

Some people get sick from motion on a screen. The program has two
settings, one for page transitions and one for every other anim. Your
Settings page writes them. The tour's "Transitions" page has a switch
that turns page transitions off and on, at the speed its "Speed"
slider says:

```rust
// For the whole program: while off no page moves as it
// comes and goes, and one fades only where its transition
// writes `opacity`. Other anims are left as they are.
Handler::Motion(is_played) => {
    let was: MotionSettings = host.nav.motion_settings();
    let speed: f32 = host.app.lab.speed;
    host.nav.set_motion_settings(MotionSettings { page_transitions: if is_played { MotionSetting::AtSpeed(speed) } else { MotionSetting::Off }, ..was });
```

- Each setting is `On`, `Off`, `OsPreferred` or `AtSpeed(…)`.
  `OsPreferred` plays unless the person asked their device for less
  motion (Windows' "Animation effects", Android's "Remove animations").
  Both start as `On`: a program that wants to follow the device says so
  at start, `program.set_motion_settings(…)`. macOS, Linux and iOS are
  not read yet: there `OsPreferred` plays.
- `AtSpeed(0.5)` plays at half the speed its file writes, so in twice
  the time, and `AtSpeed(2.0)` in half the time: for a look at a motion
  while you tune it, or a "faster animations" setting. It plays whatever
  the device says, and a speed of 0 is `Off`.
- **Page transitions off**: a slot plays its `opacity` lines and
  nothing else. Each line keeps its `duration=` and `easing=` and
  starts with the slot, for every item at once, whatever `offset=` and
  `stagger_by=` say. Nothing slides, turns or flies, and no page waits
  for another (`wait_for_completion=true`), so two pages that fade do
  it together. A transition that writes no `opacity` has its page there
  at once: write `opacity from=0, to=1, duration=0.15` in
  `forward_enter` for a page that should still fade in.
- **Other anims off**: an `anim` shows its end at once, and what follows
  its end runs. A state's `transition` timing and `tap_pulse` play
  nothing. An anim with `repeat=forever`, or a picture that loops,
  stands where it is and goes on when anims play again.
- A spinner made with `repeat=forever` is then a still wheel. Show how
  far the work is with a `ProgressBar`, or turn the wheel from code.
- Not covered: scrolling, the caret's blink, what your code moves frame
  by frame.
- The engine saves neither setting: keep them with your app's settings
  and hand them over at start.
---

## How do I stop an animation and put things back?

`Runtime::stop` ends the anim without playing it out and, called with
`restore` true, returns every property it animated to what the file says
without the anim — the declared value, the `when` value holding at the
time, or a finished anim's end pose the play started from. Called with
`false`, the values stay where the anim left them. A stopped anim is not in
the list `Runtime::take_finished` hands out.

```gogo
anim pulse repeat=forever {
    dot.scale from=1, to=1.2, duration=0.4, autoreverse=true
}
style DotLook {
    when held dot.scale=0.9
}
Button dotButton .DotLook width=40, height=40 {
    Circle dot width=24, height=24, color=accent, halign=center, valign=center
}
```

With `pulse` in place of `appear` (the dot breathes 1 -> 1.2 -> 1 until
the stop puts `dot.scale` back to 1, the declared value):

```rust
    host.rt.play_id(&host.page, appear, Finish::Nothing);
    host.rt.stop_id(appear, true); // true: every property goes back to what stands without the anim
```

Three answers to "back to what?":

- Nothing else writes the property → the **declared** value (`scale` 1).
- A `when` is holding it (the button is held: `when held dot.scale=0.9`) →
  the **when's** value, 0.9. The anim was the top writer while it played;
  stopping hands the property back to the `when`.
- The play started from a **finished** anim's end pose (`vanish` faded the
  dot to `opacity` 0 and ended) → that pose stays: a finished anim's end
  is a standing value the author chose, not something `stop` undoes.

One property, one writer: a `when` and a `transition … anim=` may not both
drive the same property in one scope (build error G4003 — "two writers
would fight on every flip"); an anim started from code simply outranks the
`when` while it plays.

---

## How do I animate a color (a glow, a flash)?

An anim can drive the look words a `transition` rule can move — colors,
`corner_radius`, `border_thickness`, `font_size` — with everything an anim
already has (chains, `autoreverse`, `repeat=forever` on the header, easings):

```gogo partial
anim warn repeat=forever {
    saveButton.background to=#E51400FF, duration=0.2, autoreverse=true
}

anim fadeHint {
    hint.font_color.a to=0.3, duration=0.6      // alpha alone — the hue
}                                               // keeps following its ladder
```

While the anim plays it OWNS the lane: a `when held background=` on the
same node waits its turn, and `stop(warn, restore)` puts the pre-play
color back. Colors mix in premultiplied Oklab (one law with gradients and
transitions), so a red→green flash passes through a real midtone, not
brown, and a fade to transparent never darkens.

---

## How do I scale or rotate from a corner (pivot)?

`pivot=` places the fixed point `scale`
and `rotate` transform about — a 0..1 box point, the Gradient `from=`
spelling; unset = the center:

```gogo
Panel card width=220, height=120, background=surface, pivot=0x0 {
    // scale=1.1 grows RIGHT and DOWN — the top-left corner holds still
    transition any -> held duration=0.1
    when held scale=1.05
}

Image door source="res://door.png", pivot=0x0.5      // rotate swings on the left
                                            // edge like a hinge
```

Taps follow the picture — a scaled or rotated box takes input where it is
drawn, pivot and all.

---

## How do I do something when a flip has landed?

A drawer closes over 0.2 s. Its note stays in it while it closes and
goes once it is closed. Code that hides the note at the tap hides it too
early. Code that waits 0.2 s repeats the file's timing and drifts from
it at the next edit.

Write `on:arrangement_settled=` on the root line of the widget's body.
gogo raises it in the frame the last box of the flip comes to rest:

```gogo
widget Drawer {
    code crate::drawer::Drawer
    signal closed
    arrangement open
    transition duration=0.2
    when open { strip.height = 80 }

    Column drawerRoot spacing=4, on:arrangement_settled=PoseSettled {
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

The handler carries the arrangement the flip landed in, as the widget's
own enum:

```rust
fn handle(&mut self, cx: &mut WidgetCx<'_, DrawerSignal>, event: WidgetEvent<DrawerHandler>) {
    match event.handler {
        DrawerHandler::FlipTapped => {
            if cx.rt.arrangement_in(&self.names) == DrawerArrangement::Base {
                cx.rt.set_visible(cx.page, self.names.note, true);
            }
            cx.rt.toggle_in(&self.names, DrawerArrangement::Open);
        }
        DrawerHandler::PoseSettled(DrawerArrangement::Base) => {
            cx.rt.set_visible(cx.page, self.names.note, false);
            cx.emit(DrawerSignal::Closed);
        }
        DrawerHandler::PoseSettled(DrawerArrangement::Open) => {}
    }
}
```

- What the code writes there is laid out in the same frame: no frame
  shows the closed drawer with its note still in it.
- The page hears the widget's signal (`on:closed=`), not the widget's
  arrangement. `on:arrangement_settled=` on the line that places a
  widget is an error (G5005).
- A widget with no code raises a signal straight out:
  `on:arrangement_settled=emit(landed)`. It carries no value.
- Another widget or the page still moving does not hold the event back.
- On a page's root line the event is for the page's own arrangement,
  and the handler carries the page's `Arrangement`.
- `examples/widgets` has a drawer like this one, with its code and a
  test.

## How do I give my widget arrow keys?

Declare the claim on the widget — a list line like `state_builtin`:

```gogo
widget Stepper $value=0, $min=0, $max=10 {
    code crate::stepper::Stepper
    state_builtin focused, disabled
    keys arrows, home_end          // claimable: arrows, home_end, enter, space
    Row on:key=Stepped { Label text=$value }
}
```

With focus on a `Stepper`, arrows and Home/End arrive at the widget's
root as `key` events, and `on:key=Stepped` hands them to its code
(`StepperHandler::Stepped`, the key in `event.kind`): step `$value` there
(`Runtime::set_value`). They never move focus. Unclaimed keys traverse as
always, and Tab ALWAYS leaves (the way off a widget, never claimable).
The file says which keys the widget takes.

---

## How do I disable a control (and style it)?

Write `disabled=true` in the file, or flip it from code with
`rt.set_state(node, DISABLED, true)`
(`rt.set_prop(node, prop::DISABLED, true)` sets the same state); style
the look in the shared style:

```gogo
style ToolButton background=charcoal {
    when disabled opacity=0.4
}

Button undoButton .ToolButton text="Undo", disabled=true
```

Built-in states: `held`, `hovered`, `focused`, `focus_within`, `disabled`,
`selected`.
`hovered`, `focused`, and `disabled` may be written on **any** node.
`disabled` stops input on the node and on everything inside it (a disabled
`Panel` switches off every control in it), and `when disabled` answers on
each of them; on a node that takes no input it is a styling flag (the greyed
Label beside its greyed Slider). `focused` holds only on a node the keyboard
can reach (the Button family, a `ListItem` row, a Slider, an `Input`, a
widget declaring `state_builtin focused`), `hovered` on the input-taking
node under the mouse and on every node that contains it. `held` needs a
press surface (a
button, a `ListItem` row, a slider); `selected` needs a provider (a
toggle-mode button, a Radio, a `List`).
`hovered` answers a real mouse only — a finger isn't a pointer, so touch
screens never show hover styles (the host feeds hover from a mouse,
`Input::hover`, never from a finger, so no look is left where a finger
lifted) — and a mouse press holds hover through
a mid-drag slip off the control until release. A misspelled state is a
build error that names the states (G0036).

---

## How do I size things?

Bare numbers are effective pixels (density-independent). `width`/`height`
answer "how big?" three ways — exact, natural, or flexible:

```gogo
Button save width=200, text="Save"   // exactly 200 epx wide
Button ok   width=hug,  text="OK"    // natural size — shrink to content
Slider vol  width=fill               // take the leftover space
Panel body width=fill(2)            // a double share of the leftover
Label name min_width=220         // at least 220 — still stretches
```

There is no device-pixel unit: every length is epx (a `px` suffix is build
error G0038), and the renderer snaps each box's corner to a whole device
pixel (its size keeps its fraction).

`size=WxH` (or a bare `50x90`) is the exact-size shorthand for both axes;
omit a component to leave that axis alone (`size=x72`). `min_*` is the
"at least" spelling — the control keeps stretching with its container.
Heads-up on the default: children stretch across a `Column`'s width unless
you say `hug` (or give an exact size).

An exact size is a hard edge: the box is exactly that size, and content
that needs more hangs out and is cut at the edge. Wrap the content in a
`Scroll` and put the exact size there (the next recipe), let the axis
`hug`, or shrink the content. To hug *up to a limit* — a box that follows its text until a cap,
then wraps — see "How do I make a box hug text that can wrap (a toast)?".

---

## How do I make a box hug text that can wrap (a toast)?

`width=hug` on a box holding a wrapping `Label` stops short: the text wraps
at the room the parent offers and the box is only as wide as its longest
wrapped line (in a `Row` the text stays on one line). The cap is the fix:
`max_width=`
pairs with `hug` and means "size to the text, wrap only past this". With
`max_width=fill` the limit is the space a `width=fill` box would get — the
parent frame minus the margins — tracked live across resizes:

```gogo
Layers {
    Panel toast width=hug, max_width=fill, halign=center, valign=top,
            margin_left=12, margin_right=12, padding=12, background=#000000FF {
        Label tipText text="Saved!", wrap=true,
            horizontal_alignment=center
    }
}
```

Short text: the plate is exactly as wide as the text, centered. Long text:
the plate stops at the screen minus 24 and the text wraps. Swapping
`tipText.text` from code re-fits the plate. On a fill-capped axis the
margins bind the measuring frame (the plate is centered in the room they
leave); a number (`max_width=336`) is the fixed-limit form. A cap
is a hard edge: content that can't shrink is cut at it, and only a
`min_width` floor beats it.

Add `min_width=` for a floor and the box hugs inside a band (D135):
`width=hug, min_width=100, max_width=336` never drops below 100 however
short the text runs, and the floor beats the cap (WPF clamp order).

---

## How do I make a box my code sizes (an ad strip, a seated card)?

Some boxes get their size from code: a card the code drags, a strip as
wide as a number the code worked out. There are two ways, by what the
box is. (An ad banner's box needs neither: see "How do I show an ad
banner?".)

**The box is a node on a page.** Write its size from code. A code write
wins over the file until the code takes it back:

```rust
    // Any property the file could write, code can write. A code write
    // wins over the file until `clear_prop` takes it back.
    host.rt.set_prop(title, prop::WIDTH, Epx(200.0));
```

The file declares the floors and the content fills whatever box it gets:

```gogo
Panel adPlate min_width=320, min_height=50 {
    Row width=fill, height=fill {
        Label textInfo width=fill, wrap=true,
                text="Free version. Everything works, but with ads."
        Button buy text="buy ad-free", min_height=44
    }
}
```

**The box is a whole page** (a component file the host program places
itself). The host lays that page out in the rectangle it chose: the
`viewport` it passes for the page's frame (`KeptFrame::frame_retained`).

`width=host` / `height=host` from the Godot version are gone (build error
G0055). They existed because content could push a code-sized box bigger
there; in the Rust crate layout is one pass that writes nothing back, so
there is nothing to guard.

---

## How do I show an ad banner?

Write an `AdBanner` box where the banner goes, with what you show while
no ad is loaded inside it:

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

The box is as wide as you say and as tall as the ad service's banner for
that width, from the first frame. With ads off it takes no room, so the
title is at the top and no code moves anything.

In the program, turn on TurboDot's cargo feature `ads`, write the five
functions of `AdService` over your ad SDK, and hand the service over
once:

```rust partial
struct MyAds { /* your ad SDK */ }

impl turbodot::AdService for MyAds {
    fn standard_banner_width_px(&self) -> u32 { /* 320 dp in px */ }
    fn banner_height_px(&self, width_px: u32) -> u32 { /* ask the SDK */ }
    fn show_banner(&mut self, place: turbodot::AdBannerPlace) { /* move and show its view */ }
    fn hide_banner(&mut self) { /* hide its view */ }
    fn is_banner_loaded(&self) -> bool { /* an ad is in the view */ }
}

program.set_ad_service(MyAds::new());
```

What TurboDot does with it:

- It asks for a banner's height when a page with an `AdBanner` box is
  laid out, once per width.
- After each frame's layout it tells the service where the box is
  (`show_banner`), or that none shows (`hide_banner`). It calls when the
  place changes, not every frame.
- The banner is a view over the window: it does not slide or fade. So it
  is hidden while a page is on its way in or out, and while another page
  is open above the box's page. It is back in the frame the box's page
  is at rest on top.
- `host.nav.set_ads_enabled(false)` from a page (the purchase went
  through), or `program.set_ads_enabled(false)`, ends the ads: every
  box gives its room back.
- A page that shows no ad for a while hides its own box
  (`visibility=space_only` keeps the room, `gone` gives it back).

Consent, loading an ad and full-screen ads are your SDK's and stay in
your code. Without the feature `ads` the same pages build, and every
`AdBanner` box takes no room. `examples/ads` is a small program with a
pretend ad service and tests.

---

## How do I give a page a shortcut that works while a text has the keyboard?

Someone reads a long file in your program. They click in its text to
select a line, then press Ctrl+F to look for a word. The click gave the
text the keyboard, so a key goes to the text, and the text does nothing
with Ctrl+F.

In TurboDot a page answers such a key in `Page::shortcut(host, key,
mods)`: return `true` for a key it takes. A key held with Ctrl or Alt,
and a function key (`Key::F(12)`), is offered there before the control
that has the keyboard hears it: first to the page that has the keyboard,
then to each page that holds it in a `ChildPage` box, out to the first
page. So a file's page takes Ctrl+F
over its own text, and the page that holds the files takes Ctrl+P from
any of them. With the keyboard on no page, the topmost page drawn is
asked first.

The page then shows its field (`host.ui.set_visible(...)`), and gives
it the keyboard after the layout that shows it, in `Page::after_layout`,
with `host.focus(NAMES.find.text)`: a box that was hidden at the last
layout takes no keyboard. `host.focus` makes every other page let go of
the keyboard too, so the keys typed reach the field and not the text a
page below it still held.

A key with nothing held is the text's: Enter is a new line there. A page
that shows a list beside the text asks for such keys as long as the list
is open: after `host.ui.hear_first(&[Key::Up, Key::Down, Key::Enter])`
each of them comes to `Page::shortcut` first, and goes on to the text
when that returns `false`. `hear_first(&[])` gives them back. Storvald's
list of words that fit at the caret does so
(`src/file_page/completing.rs`).

A page that shows something until the next key, whichever that is, asks
for every key: `host.ui.hear_every_key_first(true)`. Each one, also with
Ctrl, Alt or Shift held, comes to `Page::shortcut` first and does what it
does when that returns `false`; `hear_every_key_first(false)` ends it.
Esc is not among them: it is the back request. Storvald's chat does so
after the first Esc: "Press Esc again to stop, any other key to dismiss"
(`src/chat_page.rs`).

Back (Esc on a PC) closes the field: a page under the page on top is
asked `Page::back` while it, or a page it holds, has the keyboard, before
the page on top and before a selection is dropped. Return `Back::Stay`
when it closed something.

For Ctrl+F itself, gogo has a bar: the next recipe. Storvald's project page
does all of this for Ctrl+P (`src/project_page.rs`, and
`src/go_to_page.rs` for the box).

---

## How does a person find words in a text?

They press Ctrl+F, and gogo's own `FindBar` opens over your `Document`:

```gogo
Column width=fill, height=fill {
    FindBar find visibility=gone, on:asked=Find
    Document notes width=fill, height=fill, padding=16, text=rich"""
            # The moon
            The moon is 384,400 km away. By car, that takes five months.
        """
}
```

Keep a `turbodot::FindBar` in your page, and hand it what the page hears:

```rust
Handler::Find => _ = self.find.handle(host, NAMES.notes, &event),
```

```rust
fn shortcut(&mut self, host: &mut Host<AppState>, key: Key, mods: Mods) -> bool {
    self.find.shortcut(host, NAMES.notes, key, mods)
}
```

```rust
fn back(&mut self, host: &mut Host<AppState>) -> Back {
    self.find.back(host, NAMES.notes)
}
```

```rust
fn after_layout(&mut self, host: &mut Host<AppState>, _layout: &Layout<'_>) {
    self.find.after_layout(host, NAMES.notes);
}
```

It is made with `FindBar::new(NAMES.find)`.

- **When the text changes** under an open bar, say `self.find.text_changed()`:
  its places are found again, and the selection stays.
- **In another language**, `FindBar::new(NAMES.find).saying(count_in_french)`
  writes "2 of 5", from a `FindCount`. The buttons' words are the keys
  `findUp`, `findDown` and `findClose`.
- **Words that are elsewhere too**: `find.say_more(host, "3 other pages")` shows
  a button, and `handle` returns `FindBarEvent::MorePressed`.
- **Ctrl+F again looks further**: in `shortcut`, ask `self.find.has_keyboard(host)`
  before you hand the bar the key. When it says yes, the person pressed Ctrl+F in
  the bar: go to your wider search with `self.find.words_in_use(host, NAMES.notes)`.
- **A bar of your own** asks `host.ui.find_words(NAMES.notes, words)` for the
  places, hands them to `highlight_places`, and one of them to
  `select_places`, which scrolls to it. In a Markdown text it finds only what
  the reader sees, not the address of a link.

---

## How do I let a search field pick in the list it sorts out?

Someone types "pln" in your program's search field, and the list under
it shows three files. They want the second. Down moves the keyboard out
of the field and into the list, so the next letter they type goes
nowhere, and they reach for the mouse.

Write `unused_keys_to=` on the field, naming the list:

```gogo
View page {
    Column {
        Input search width=300, unused_keys_to=results, on:edit=Typed, on:key=Opened
        List results width=300, height=200, select=one {
            empty { }
            repeat rows by $item.name {
                ListItem { Label text=$item.name }
            }
        }
    }
}
```

That one word does two things for you. Up, Down, Page Up and Page Down,
which a one-line field does not use, now pick a row of `results` and
scroll it into view. And the field keeps the keyboard: typing, Left,
Right, Home, End and Enter stay its own.

Your code does the rest. At each `Typed` it fills the list and picks
the first row (`set_selected`), so Enter alone takes the best match. At
`Opened` it reads the row picked (`selected_keys`) and opens it.
Storvald's Ctrl+P box does both (`src/go_to_page.rs`).

`on:key=` hears every Enter. `on:change=` would hear Enter only when
the text is new since the last Enter: someone who picks a row with
Down and presses Enter, with nothing typed, would open nothing. With
`unused_keys_to=` on the field, Enter is the only key `on:key=` hears.

A field without `unused_keys_to=` hears Up, Down, Page Up and Page
Down at `on:key=` too, and keeps the keyboard. A `FindBar` steps through
the places it found that way: Enter and Down go to the next, Shift+Enter
and Up to the one before.

A name that is no List or Tree does not build. With `results` a Label
in the page above, saved as `page.gogo`:

```text
page.gogo:3: error G2039: `unused_keys_to=results` names a Label — the keys a field does not use go to a List or a Tree, which picks its rows by them
```

---

## How do I bring the user back to the pages they left, after the phone ended the program?

Someone is writing a note in your program. They switch to their
messages for an hour. The phone needs memory and ends your program in
the background: on Android that is normal, and it happens without a
call to your code. They come back, and see your first page. The note
is gone.

Android expects the program to come back as the user left it. In
TurboDot a page that should come back writes `Restorable`: what it
keeps, and how it is made again from that.

```rust
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize)]
pub struct EditSaved {
    index: usize,
    typed: String,
}

impl Restorable<AppState> for EditPage {
    type Saved = EditSaved;

    fn save(&self, host: &SaveHost<AppState>) -> EditSaved {
        EditSaved { index: self.index, typed: host.ui.text_of(NAMES.note_text).unwrap_or("").to_string() }
    }

    fn restore(saved: EditSaved, app: &mut AppState) -> Option<EditPage> {
        // `None`: the page cannot come back, and the pages over it neither.
        (saved.index == app.notes.len()).then(|| EditPage::restored(saved))
    }
}
```

`save` gets one read-only `host`. `host.ui` is the page's nodes, for
what the user typed or moved there, `host.app` is the program's state,
and `host.device.screen()` is the screen, for a size the page keeps in
device pixels.
`restore` makes the struct, as `new` does; the page's `loaded` and
`show` follow as at an open, and write the kept text back into its
nodes. `Saved` is small: what the page shows and where. A photo or a
picture the user drew stays in a file, and `Saved` names the file. A
page with nothing to keep says `type Saved = ();`.

The program lists those pages once, at its start:

```rust
program.restorable::<EditPage, _>();
```

That is all. TurboDot's loop (`start`, `start_on_android`, `Loop`)
writes the pages to `saved_pages.json` in the device's data folder each
time the phone sends the program away, and makes them again at a start
after the phone ended the program, once the program's state heard that
the GPU is there (`App::gpu_ready`, in the next recipe) and before the
first frame.

A host with a loop of its own makes the same two calls itself:
`program.save_pages()` when the phone sends the program away, whose
answer it writes to a file (`SavedPages::write`), and
`program.restore_pages(&saved)` at a start after the phone ended the
program, before the first frame, with what `SavedPages::read` got from
that file.

What you get:

- The pages are on screen at the first frame, in place, with no slide.
  The first page is made as at every start; the pages over it come back
  bottom first.
- The saved file is JSON. `cat` it to see what the user will come back
  to.
- A page that is not listed does not come back, and the pages over it
  stay away too (a debug build names it in its log). The same holds for
  a page whose `restore` returns `None`.
- Saving costs a few KB at a pause, never a frame. A start reads the
  file only after the phone ended the program: Android says so, and
  after a swipe from the recent apps, or an update, the program starts
  fresh.

---

## How does my window open where the user left it?

Say so where the program starts:

```rust
pub fn window_options() -> StartOptions {
    StartOptions { remembers_window: true, ..StartOptions::window("TurboDot tour", SizeEpx::new(960.0, 640.0)) }
}
```

`turbodot::start(window_options(), program)` then opens the window at the
size and the place it had when it closed, and maximized if it was. The
size in the line is a first start's.

- **A screen that was unplugged**: the window opens on one that is there,
  and no bigger than it.
- **Where it is kept**: `window.json`, in the folder your program's files
  are in (`%LOCALAPPDATA%\<title>` on Windows). It is written when the
  window loses the keyboard and when it closes.
- **What it costs a start**: one small file is read.
- **Linux with Wayland** places every window itself, so only the size
  comes back.

What your pages show is yours to keep: write it in `App::focus_lost` and
`App::quitting` ("Where does work go that is the whole program's, and no
page's?").

---

## How do I keep settings for the next start?

Put them in a struct in your program's state, and write that as JSON:

```rust
#[derive(Default, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Settings {
    pub is_music_on: bool,
    pub zoom: ZoomLevels,
}

impl Settings {
    pub fn read(file: &Path) -> Settings {
        std::fs::read(file).ok().and_then(|json| serde_json::from_slice(&json).ok()).unwrap_or_default()
    }

    pub fn write(&self, file: &Path) -> std::io::Result<()> {
        turbodot::write_whole(file, serde_json::to_vec_pretty(self)?)
    }
}
```

- **Write with `turbodot::write_whole`, not `std::fs::write`.** A program
  that ends in the middle of `std::fs::write` leaves half a file, and
  starts as new the next time. `write_whole` leaves the old file or the new
  one, and makes the folder.
- **Where**: `turbodot::app_data_dir("My game").join("settings.json")`, with
  the title your window has.
- **`#[serde(default)]`** reads the file of an older version of your program,
  with no line for what is new.

---

## How does my program update itself?

It downloads a new version while the person works, offers it, and starts again
as the new one. For a program on a web server or on GitHub; a store updates its
own.

Turn on TurboDot's feature, and say where the new versions are:

```toml
turbodot = { version = "0.7", features = ["updates"] }
```

```rust
/// `cargo turbodot release-key` made it, and its other half.
const PUBLIC_KEY: [u8; 32] = [0x3d, 0x40, 0x17, 0xc3, 0xe8, 0x43, 0x89, 0x5a, 0x92, 0xb7, 0x0a, 0xa7, 0x4d, 0x1b, 0x7e, 0xbc, 0x9c, 0x98, 0x2c, 0xcf, 0x2e, 0xc4, 0x96, 0x8c, 0xc0, 0xcd, 0x55, 0xf1, 0x2a, 0xf4, 0x66, 0x0c];
Release::of_build(option_env!("MOON_LANDER_BUILD"), "https://example.com/moon-lander", PUBLIC_KEY)
```

That goes into `StartOptions::updates_from`. A build with no number, such as
your own `cargo run`, looks nowhere.

A page offers what came:

```rust
fn frame(&mut self, host: &mut Host<AppState>, _dt_sec: f32) {
    let new_version = host.updates.ready();
    host.ui.set_visible(NAMES.update, new_version.is_some());
    host.ui.set_visible(NAMES.what_changed, new_version.is_some_and(|new| new.changes.is_some()));
    host.ui.set_text(NAMES.problem, host.updates.problem().unwrap_or_default());
}
```

```rust
Handler::Update => host.updates.install(),
Handler::WhatChanged(is_open) => {
    let changes = host.updates.ready().and_then(|new| new.changes.as_deref()).unwrap_or_default();
    host.ui.set_markdown(NAMES.changes, changes);
    host.ui.set_visible(NAMES.changes, is_open);
}
```

- **`install` closes the window and opens it again**, with no page asked: save
  in `quitting`. `StartOptions::remembers_window` brings it back where it was.
- **When it looks**: once the window shows, and every six hours. While nothing
  is new that is one file of 30 bytes. `host.updates.look_now()` looks at once.
  A version the person did not take is offered again at the next start.
- **"Stable" or "Beta" in your settings**: a release is a folder, so each has
  its own, and `host.updates.look_in(Some(address))` changes to it. `None` turns
  updates off.
- **What cannot happen**: a download that somebody changed is thrown away, by
  its signature. A new version that does not start never takes the place of
  yours: it is started once, with no window, before it is offered.
- **`moon-lander self-check`** is that start, and TurboDot answers it. A program
  that reads its own command line lets it through to `turbodot::start`.
- **The program's folder** must be one the person can write in: not `Program
  Files`.

### How do I make a release?

Your program is `moon-lander` here. One made with **New Game** or **New App** in
Storvald has its files already (`src/updates.rs`,
`.github/workflows/release.yml`): fill in what steps 2 and 3 give you.

**Once**

1. `cargo install cargo-turbodot`.
2. Make the key your releases are signed with:

   ```sh
   cargo turbodot release-key moon-lander-key.pem
   ```

   Paste what it prints into your program. Keep the file out of the repository,
   in a folder that survives reinstalling your PC: another drive, a USB stick, a
   synced folder. In Storvald, **Settings**, **Signing keys** keeps that folder
   for all your programs. Nobody needs to read the file, and what is in it goes
   into no chat and no log.
3. Write the address in your program:
   `https://github.com/<you>/moon-lander/releases/download/stable`. The
   repository must be public, or nobody can download from it.
4. Give GitHub the key: in the repository, **Settings**, **Secrets and
   variables**, **Actions**, **New repository secret**, named
   `TURBODOT_RELEASE_KEY`, with all of the file's text. Or, with GitHub's `gh`:

   ```sh
   gh secret set TURBODOT_RELEASE_KEY < moon-lander-key.pem
   ```

   GitHub signs with it from then on, even if you lose the file, but never shows
   it again. With both gone, no program out there takes your next version.
5. Put
   [release.yml](https://github.com/nokola/storvald/blob/main/templates/turbodot-app/.github/workflows/release.yml) into
   `.github/workflows`, with your program's name in place of `my-project`. It
   builds for Windows, Linux and macOS.

**Each time**

1. Raise `version` in `Cargo.toml`.
2. Say in `CHANGELOG.md`, under `## <version>`, what changed: **What changed**
   shows that.
3. Push, then on GitHub: **Actions**, **release**, **Run workflow**.

**With no GitHub**: build with the next number, make the folder, and upload what
is in `dist` to the address in your program.

```sh
MOON_LANDER_BUILD=12 cargo build --release
cargo turbodot release --key moon-lander-key.pem --build 12 --out dist target/release/moon-lander
```

Built on each system, name each program with its own:
`windows-x64=moon-lander.exe linux-x64=moon-lander macos-arm64=moon-lander-mac`.

**Try it on your PC** before the first release, with `http://127.0.0.1:8000` as
the address in your program:

```sh
MOON_LANDER_BUILD=1 cargo build --release
mkdir -p try && cp target/release/moon-lander* try/
MOON_LANDER_BUILD=2 cargo build --release
cargo turbodot release --key moon-lander-key.pem --build 2 --out dist target/release/moon-lander
python -m http.server --directory dist 8000
```

Start the one in `try`: it offers build 2 within seconds.

---

## What does my program leave when it crashes?

On a PC two files in your program's folder (`%LOCALAPPDATA%\<title>` on
Windows), with nothing to turn on:

- `crash.txt`: when, the message, its place in the code and the way there.
- `log.txt`: the warnings and errors of the last run that had any
  (`log::warn!`, `log::error!`), yours and TurboDot's. Those of the run
  before are in `log.before.txt`.

To say so at the next start:

```rust
turbodot::take_crash_note(&turbodot::app_data_dir("TurboDot tour"))
```

- **The name** is your window's title.
- **You get the note once**, `None` after that. It is kept as
  `crash.before.txt`.
- **A thread of yours that panics** ends alone. Your program goes on, and once
  it is closed as usual that is no crash: its note is in `crash.before.txt`.
- **A logger of your own** set before `turbodot::start` gets the lines, and
  there is no `log.txt`.
- **On Android** both go to the phone's log, and a crash into the store's
  report.

---

## Where does work go that is the whole program's, and no page's?

Someone draws in your program and presses the home key. An hour later
the phone ends the program. Their drawing must be in a file by then.
Which page saves it? The page on screen may be the settings page, which
knows nothing of drawings. The drawing page may be three pages down the
back stack.

That work belongs to the program's state: the struct every page reaches
as `host.app`. In TurboDot the state hears what happens to the whole
program itself. It writes `App`:

```rust
impl turbodot::App for AppState {
    // The program goes to the background. The phone may end it after
    // this call, with no other.
    fn paused(host: &mut AppHost<'_, AppState>) {
        host.app.save_drawing();
    }

    // Once a frame, before every page's `frame`.
    fn frame(host: &mut AppHost<'_, AppState>, _dt_sec: f32) {
        host.app.step_autosave(host.device.now_secs());
    }

    // At a frame's end, after every page's `frame`. True: frames keep
    // coming with nobody touching the screen. Work a page started for
    // the state in that frame is in the answer too.
    fn needs_frames(host: &AppHost<'_, AppState>) -> bool {
        host.app.is_save_owed() || host.app.is_exporting
    }
}
```

A state with no such work says so in one line:
`impl turbodot::App for AppState {}`.

The functions take no `self`. The state is `host.app`, as in a page, and
the same `host` reaches the pages: `host.with_page::<ToastPage>(..)`
calls into a live page, `host.nav.go(..)` opens one, `host.platform`
shares a picture or opens a link, `host.device` reads the date and the
language, `host.device.screen()` is the screen, `host.device.now_secs()`
is the program's clock.

The calls, each with a default that does nothing:

- `gpu_ready(host, gpu)`: the GPU is there, once, before the first
  frame. *For:* state that lives on the GPU (a painting's texture).
- `frame(host, dt_sec)`: once a frame, before the pages.
  *For:* a model that takes another thread's answers, a timer.
- `needs_frames(host) -> bool`: asked at a frame's end, after the
  pages, when nothing else keeps frames coming. True keeps frames
  coming with nobody touching the screen. *For:* work that goes on
  over many frames, whoever started it: the state in its `frame`, or a
  page later in that same frame. It reads the state and does no work.
- `screen_changed(host)`: the window's size, a turn of the phone, the
  safe edges. *For:* what the state sized by the screen.
- `paused(host)` and `resumed(host)`: the program goes to the
  background and comes back. *For:* saving what the user would lose.
  `paused` comes after every page's `paused`.
- `quitting(host)`: a PC's window closes. *For:* the same save. It
  comes after every page's `quitting`.
- `focus_lost(host)`: a PC's window lost the keyboard. It comes after
  every page's `focus_lost`.
- `memory_low(host)`: the phone is short of memory. *For:* freeing
  what can be made again. The engine frees the cached pages itself.
- `image_shared_in(host, image)`: another app shared a photo into this
  one. *For:* opening it; no page asked for it.
- `idle_work(host) -> bool`: one short piece of work for when nothing
  moves and the user does nothing. *For:* work that would make a stroke
  stutter, such as compressing an undo history.

A page can keep a PC's window open to ask first: `Page::may_close(host)`
is asked when the person closes the window, before `quitting`. A page with
work that would be lost shows its question and returns false; its "yes"
calls `host.platform.close_window()`, which closes the window and asks
nobody again.

Every live page hears the six in the middle too (`screen_changed`,
`paused`, `resumed`, `quitting`, `focus_lost`, `memory_low`), also a
cached page that is not drawn. Three of them say something came back
or changed (`screen_changed`, `resumed`, `memory_low`): they reach the
state first and the pages right after. The other three say the user
left (`paused`, `quitting`, `focus_lost`) and go the other way: the
pages first, the state last. The state saves in those, and by then
each page has ended what a finger was doing on it (a line half drawn is
in the drawing the state saves). Each page does its own part there, so
the state never names a page for it. A collage page, in its
`impl Page`:

```rust
// No lift comes for a finger that is down when the program is sent
// away: one still counted turns the next finger's drag into a pinch.
fn paused(&mut self, _host: &mut Host<AppState>) {
    self.fingers.clear();
}
```

A test, or a host with a loop of its own, makes the same calls on the
program: `program.paused()`, `program.memory_low()`,
`program.gpu_ready(&gpu)`. `program.frame(..)` runs the state's frame,
then the pages'.

### When does the program stop drawing frames?

A still screen drawn 60 times a second drains a phone's battery.
TurboDot's loop draws no frame while nothing on screen can change, with
no code in your program. It keeps drawing while:

- a finger or a mouse button is down, and for a moment after any input;
- a page moves, or a lazy picture is still being decoded;
- the state's `needs_frames`, a page's or a widget's returns true;
- a second after the screen changed, and three after the program was
  sent away or came back.

Otherwise the loop first warms the pages marked `HINT_PRELOAD`
("How do I open a page with no slow first frame?"), then calls the
state's `idle_work`, a piece every few milliseconds until it returns
false, and waits for the user: a PC's loop for the system's next
event, a phone's for a touch. An input stops both until the loop waits
again.

A page that changes with time, and not with a touch, does its step in
`frame` and says in `needs_frames` whether it needs the next frame too.
A toast that hides its line after two seconds:

```rust
// Once a frame while the page is drawn: counts the line's time
// down, hides it at 0.
fn frame(&mut self, host: &mut Host<AppState>, dt_sec: f32) {
    if self.seconds_left <= 0.0 {
        return;
    }
    self.seconds_left -= dt_sec;
    if self.seconds_left <= 0.0 {
        host.ui.set_visible(NAMES.plate, false);
    }
}

// At a frame's end. True: frames keep coming with nobody
// touching the screen, here while a line shows.
fn needs_frames(&self, _app: &AppState) -> bool {
    self.seconds_left > 0.0
}
```

A page that waits for a thread of its own needs no frames meanwhile: the
thread wakes the window when it has something.

```rust
let (to_page, answer) = mpsc::channel();
let waker = host.waker();
std::thread::spawn(move || {
    let _ = to_page.send(best_move());
    waker.wake();
});
self.answer = Some(answer);
```

The page's next `frame` takes the answer:

```rust
if let Some(best) = self.answer.as_ref().and_then(|answer| answer.try_recv().ok()) {
    host.ui.set_text(NAMES.computers_move, best);
    self.answer = None;
}
```

Without the `wake` it would show at the next move of the mouse.

`needs_frames` is asked after every page's `frame` has run, so work
another page started for this one in that same frame is in the answer.
It reads the page and the state (`app`) and does no work. A widget
with code has the same pair: `frame(page, rt, dt_sec)` and
`needs_frames() -> bool`.

What you learned:

- Work of the whole program goes to the state's `App`, not to a page.
- The state reaches the pages through its `host`, as a page does.
- Each page hears a pause, a resume, a screen change and low memory
  itself, and does its own part.
- The loop stops drawing by itself; `needs_frames` returning true is
  how the state, a page or a widget says "not yet".
- A thread wakes it with `host.waker()`.

---

## How does a page get a photo from the gallery or the camera?

The page asks, and the same page hears the answer:

```rust
fn handle(&mut self, host: &mut Host<AppState>, event: PageEvent<Handler>) {
    match event.handler {
        Handler::AddPhoto => host.platform.select_image(), // or capture_camera()
        Handler::NoteText => {} // typing: the field keeps the text
    }
}

fn image_picked(&mut self, host: &mut Host<AppState>, image: Option<PickedImage>) {
    let Some(image) = image else { return }; // the user picked none
    host.ui.set_text(NAMES.photo_path, &image.path.display().to_string());
    self.photo = Some(image.path);
}
```

`PickedImage` is the program's own copy of the photo (`path`) and how
far it is turned in its file (`rotation_degrees`).

While the gallery is open, the phone may end your program. The page
that asked then comes back (previous recipe), still waiting, and hears
the answer in `image_picked` like any other time. There is no second
way to write for that case. That is why a debug build stops a page that
asks and would not come back: in a program that lists pages that come
back, list the asking page too.

The host carries the ask out and hands the answer back. A test does the
same with no phone:

```rust
program.tap(EDIT.add_photo, 2.0);
assert_eq!(program.take_platform_ask(), Some(PlatformAsk::SelectImage));
program.image_picked(Some(PickedImage { path: "pick.jpg".into(), rotation_degrees: 0 }));
```

You now know enough to make every page of a phone program come back
where the user left it, with the photo they were picking.

---

## How does a page ask for a folder or a file?

The page asks with a title for the dialog, and the same page hears the
answer:

```rust
fn handle(&mut self, host: &mut Host<AppState>, event: PageEvent<Handler>) {
    match event.handler {
        Handler::PickFolder => host.platform.pick_folder("Export the notes into"),
    }
}

fn folder_picked(&mut self, host: &mut Host<AppState>, folder: Option<PathBuf>) {
    let Some(folder) = folder else { return }; // the dialog was closed with no folder
    host.ui.set_text(NAMES.folder_path, &folder.display().to_string());
    self.folder = Some(folder);
}
```

On Windows, macOS and Linux the OS's own dialog opens over your window.
The user can make a new folder in it and pick that one. Your window
goes on drawing while the dialog is open: `handle` returns at once, and
`folder_picked` is called in a later frame.

A file works the same way: `host.platform.pick_file("Open a note",
&["md", "txt"])` shows the files with those extensions (an empty list
shows every file), and the page hears the answer in `file_picked`.

The dialogs come with TurboDot's cargo feature `dialogs`, which is on by
default. A build without it answers `None` at once, and so does Android,
which has no such dialog yet.

A test answers the ask itself, with no dialog:

```rust
program.tap(EXPORT.pick_folder, 2.0);
assert_eq!(program.take_platform_ask(), Some(PlatformAsk::PickFolder { title: "Export the notes into".to_string() }));
program.folder_picked(Some("exports".into()));
assert_eq!(program.ui().text_of(EXPORT.folder_path), Some("exports"));
```

---

## How does a page hear that a file changed?

Your page shows a file, and the user saves that file in an editor. Ask
for the folder it is in, and the page is told:

```rust
        fn loaded(&mut self, host: &mut Host<AppState>) {
            host.files.watch(&self.folder);
            self.show_plan(host);
        }

        fn files_changed(&mut self, host: &mut Host<AppState>, changed: &[PathBuf]) {
            // The folder itself in the list: look at everything again.
            if changed.contains(&self.folder.join("plan.md")) || changed.contains(&self.folder) {
                self.show_plan(host);
            }
        }
```

- **What it tells**: every file and folder in `folder`, and in the
  folders under it, that was written, made, renamed (both names) or
  deleted. The list says what to look at again, not what was done to it:
  a file in it may be gone by now.
- **When**: 50 milliseconds after the last write, and at most a quarter
  of a second after the first. A file saved in three pieces is in the
  list once, and a build that writes a thousand files makes a few calls.
- **The folder itself in the list** means: look at everything again. It
  comes that first time, and when Windows, macOS or Linux lost count,
  which it may when thousands of files change at once.
- **The first call comes when the watch has begun**, a few milliseconds
  after the ask, with the folder itself in the list. So a file saved
  while your page was opening is not missed.
- **It ends with the page.** A page that stays and wants no more calls
  `host.files.stop_watching(&folder)`.
- **No frame waits for the disk.** TurboDot watches on a thread of its
  own, started at the first ask: not even a network drive that is gone
  holds your window up. A window that draws nothing wakes for a change.

Watching comes with TurboDot's cargo feature `file_watch`, which is on
by default (the `notify` crate). A build without it, and Android, hear
of no change: the same code runs.

A test says what changed itself:

```rust
        program.files_changed(&[folder.join("plan.md")]);
        assert_eq!(program.ui().text_of(PLAN.plan), Some("Build a ship"));
```

---

## How do I delete a file so the person can get it back?

Put it into the PC's recycle bin. Ask first, and say so where there is none:

```rust
// Where there is no bin, it is gone for good.
let words = if recycle_bin::keeps(&self.level) { "Delete it?" } else { "Delete it for good?" };
```

Once the person said yes:

```rust
// A large folder takes seconds, so a thread does it.
let (to_page, put) = mpsc::channel();
let (level, waker) = (self.level.clone(), host.waker());
std::thread::spawn(move || {
    let _ = to_page.send(recycle_bin::put(&level));
    waker.wake();
});
self.put = Some(put);
```

And in `frame`, what came of it:

```rust
if let Some(put) = self.put.as_ref().and_then(|put| put.try_recv().ok()) {
    // `SaidNo`: to Windows' own question, for a file too large for the bin.
    let problem = if let Err(NotPut::Refused(why)) = put { why } else { String::new() };
    host.ui.set_text(NAMES.problem, &problem);
    self.put = None;
}
```

`use turbodot::recycle_bin;`: it is a feature of TurboDot, on by default.
Android has no bin.

---

## How do I play music?

Put the music's file into the program, give it a name, and ask for it
from a page:

```rust
pub static MENU_MUSIC: Music = Music::new("Menu", include_bytes!("../sounds/menu.wav"));
```

```rust
fn handle(&mut self, host: &mut Host<AppState>, event: PageEvent<Handler>) {
    match event.handler {
        Handler::Music(true) => host.sound.play_music(MENU_MUSIC),
        Handler::Music(false) => host.sound.stop_music(),
    }
}
```

Here the page's file has a `Toggle music`, so its handler carries the
switch's new side.

- **The file is inside the program**: `include_bytes!` reads it when
  the program is built, so a program that is one file needs nothing
  beside it. mp3, ogg (Vorbis) and wav play.
- **Write it as a `static`**, which is in the program once.
- **Music plays again and again** until `stop_music`, on every page.
  It fades in and out over half a second. Asking for another music
  fades from one to the other.
- **Asking again for the music that plays does nothing**, so a page may
  ask each time it shows.
- **How loud**: `MENU_MUSIC.with_volume(0.5)` is half the file's
  amplitude.
- **No frame waits for sound.** TurboDot opens the sound output on a
  thread of its own at the first ask, and reads the file a piece at a
  time.

Sound comes with TurboDot's cargo feature `sound`, which is on by
default (the `kira` crate). A build without it, and Android today,
plays nothing: the same code runs and nothing is heard. On Linux,
building with `sound` needs ALSA's headers (`libasound2-dev` on Debian
and Ubuntu).

A test needs no sound output: it reads what plays.

```rust
program.tap(MUSIC.music, 2.0);
assert_eq!(program.music(), Some(MENU_MUSIC));
program.tap(MUSIC.music, 3.0);
assert_eq!(program.music(), None);
```

`MENU_MUSIC.check_playable()` says in a test whether the file is one
this build plays.

---

## How do I show an SVG?

Name it in an Image, as a PNG:

```gogo
Image star source="res://assets/icons/star.svg", width=48, height=48
```

- **Sharp at any size.** The build turns the SVG into outlines, and the
  program draws them at the size the box shows them, on every screen.
  Many icons cost about what as many letters do.
- **Its own size** is the SVG's `width` and `height` (or its `viewBox`),
  for `size=hug` and `aspect=natural`.
- **The build needs TurboDot's `import` feature** on the build script's
  line: `turbodot = { …, default-features = false, features = ["import"] }`.
- **What outlines don't draw is refused** with a code that names the
  element and its line: a blur or any other filter, text, a picture
  inside. Flatten it in your editor, or keep that SVG as pixels with
  `svg = "picture"` in an `assets.toml`.

More: [SVGs are drawn as outlines](assets.md#svgs-are-drawn-as-outlines).

---

## How do I play an SVG that moves (a spinner)?

Say so on the Image's line:

```gogo
View page {
    Image spark 48x48, source="res://assets/spark.svg", color=#D97757, is_playing=true
}
```

- **The motion is the SVG's**: CSS `@keyframes` in its `<style>`, or
  SVG's own animation elements such as `<animateTransform>`. A picture
  that ends starts again.
- **Hidden, it costs nothing**: the clock stands and no frame is drawn.
- **On and off** as any value: `is_playing=$item.is_busy` in a row,
  `when busy { spark.is_playing = true }`, or from code
  `rt.set_prop(NAMES.spark, prop::IS_PLAYING, true)`. Off, the picture is
  at rest.
- **Once, or at another speed**: an anim plays the picture instead.
  `anim think for=spark, speed=2`, and `on:show=play(think)` on the
  Image, or from code `rt.play(&page, Anim::Think, Finish::Nothing)`.
- **Keep it small.** A picture that plays is drawn again each frame, at
  the size shown: a 48 epx spinner is cheap, a full-screen one is not.

More: [An SVG that moves](assets.md#an-svg-that-moves).

---

## How do I move one part of an SVG from my page?

Give the element an `id` in the SVG, and name it after `part.`:

```svg
<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 48 48" width="48" height="48">
  <circle id="core" cx="24" cy="24" r="8" fill="currentColor"/>
  <path id="rays" d="M24 4v8M24 36v8M4 24h8M36 24h8" stroke="currentColor" stroke-width="3"/>
</svg>
```

```gogo
anim wave {
    spark.part.rays.rotate from=0, to=90, duration=0.6, easing=cubic_out
}
View page {
    Button turn on:activate=play(wave) {
        Image spark 48x48, source="res://assets/spark.svg", part.core.opacity=0.5
    }
}
```

- **The words** are `opacity`, `rotate`, `scale`, `scale.x`, `scale.y`,
  `translate.x` and `translate.y`: on the Image's line, in a `when`, or
  in an anim after the Image's name.
- **A part turns about its own middle.** Write `transform-origin` on the
  element in the SVG for another point.
- **Your page wins.** Where the SVG's own animation moves the same
  part, your `rotate`, `scale` and `translate` take the place of that
  move.
- **An `id` such as `left-eye`** goes in quotes:
  `part."left-eye".opacity=0.5`.
- **A misspelled `id` is a warning of the build** (G4008), which lists
  the ids the file has.

---

## How do I show one icon in many colors?

Draw it in `currentColor`, and give the Image a `color=`:

```svg
<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" width="24" height="24">
  <path d="M12 3l9 18H3z" fill="none" stroke="currentColor" stroke-width="2"/>
</svg>
```

```gogo
Row tools spacing=8 {
    Image warn 24x24, source="res://assets/icons/warn.svg", color=#E51400
    Image note 24x24, source="res://assets/icons/warn.svg", color=accent
}
```

A shape with a color of its own keeps it. With no `color=`, the
`currentColor` shapes are black.

---

## How do I name a picture or a sound in Rust?

Put a file named `assets.toml` at the top of the crate's `assets/`
folder. It can be empty. Every picture and sound in `assets/` then goes
into the program with a Rust name: `assets/icons/star.svg` is
`ui::assets::icons::STAR`, an `ImageKey`.

```rust
fn loaded(&mut self, host: &mut Host<AppState>) {
    host.ui.runtime.set_prop(ui::forest_page::NAMES.badge, prop::SOURCE, ui::assets::icons::STAR);
}
```

- **A renamed or deleted file stops the build** where code names it,
  instead of an empty place on the screen.
- **A sound's name is its bytes** (`&'static [u8]`), for
  `Music::new("Theme", ui::assets::music::MAIN_THEME)`.
- **Each folder is a module, each file a constant in capitals**; spaces
  and dashes become `_` (`Main Theme.mp3` is `MAIN_THEME`).

More: [Every asset has a Rust name](assets.md#every-asset-has-a-rust-name).

---

## How do I change how a file is imported?

Write the setting in an `assets.toml`: at its top for a whole folder, in
a `[[rule]]` for the files a pattern matches, or in one file's own
entry.

```toml
# assets/assets.toml
loading = "lazy"

[[rule]]
files = "icons/*.svg"
loading = "eager"

[file."icons/sky.svg"]
svg = "picture"
```

- **The settings**: `svg` (`"outlines"` or `"picture"`),
  `picture_scales`, `loading` (`"eager"` or `"lazy"`, as an Image's
  `loading=`), `load_group`.
- **The nearest place wins, one setting at a time**: the file's own
  entry, then the last rule that matches it, then the top of that
  `assets.toml`, then the folders up, then TurboDot's default.
- **See where each one came from**: `cargo turbodot assets why
  assets/icons/sky.svg` prints each setting with its `file:line`.
  Storvald shows the same lines above a file you open, each one TOML
  you can copy into an `assets.toml`.

More: [The settings](assets.md#the-settings) and [Which setting
wins](assets.md#which-setting-wins).

---

## How do I load a level's art behind a loading screen?

Put the level's pictures in a load group, in an `assets.toml` of their
folder:

```toml
# assets/levels/forest/assets.toml
load_group = "forest"
```

The build names the group `ui::load_groups::FOREST`. A loading page asks
for it, shows how far it is, and opens the level once it is loaded:

```rust
#[derive(Default)]
pub struct ForestLoadingPage {
    shown: Option<GroupProgress>,
}

impl Page<AppState> for ForestLoadingPage {
    const PAGE: &'static BuiltPage = &ui::forest_loading_page::PAGE;
    type Handler = ui::forest_loading_page::Handler;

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

    fn handle(&mut self, _host: &mut Host<AppState>, _event: PageEvent<Self::Handler>) {}
}
```

- **No frame holds.** The pictures are decoded on a thread, and each
  frame puts them on the GPU for a few milliseconds, one at least.
- **`group_loaded` comes once**, to the page that asked, at the start
  of the frame after the last picture is on the GPU.
- **`host.assets.unload_group(FOREST)`** frees the forest's pictures
  when the level ends, each once no page shows it.
- **A picture shown before its group was asked for still shows**, as
  its `loading` says, and the log names the group.

More: [Load groups](assets.md#load-groups-load-a-levels-art-together).

---

## How does a page read today's date, or the device's language?

From its host, where it uses the fact:

```rust
fn show(&mut self, host: &mut Host<AppState>) {
    let today: LocalDate = host.device.local_date();
    let name: String = format!("note-{}-{:02}-{:02}", today.year, today.month, today.day);
    host.ui.set_text(NAMES.name, &name);
}
```

`host.device` answers six facts: today's date (`local_date`), the
device's language (`system_language`), its memory (`system_memory_mb`),
its OS (`os`), whether its screen takes fingers (`is_touch_device`) and
how far apart the two presses of a double click may be
(`double_click_time`; gogo's own double clicks follow it by themselves).
Each call asks the device, so a page keeps no copy: a program left open
past midnight names tomorrow's note with tomorrow's date.

A test fixes the facts, so a name made from the date is the same every
run:

```rust
program.set_device(Arc::new(FixedDeviceFacts {
    local_date: LocalDate { year: 2031, month: 1, day: 2 },
    ..FixedDeviceFacts::default()
}));
```

A program no test handed a device reads 1970-01-01, English and no
fingers. In a window (`start`, `Loop`), pages read the real device.

The screen and the clock are read through `host.device` too, each as
one call:

- `host.device.screen()` is the screen every page is laid out against:
  its size in device pixels (`size_px`), device pixels per epx
  (`px_per_epx`), the view's size in epx (`view_epx`) and which way a
  phone is held (`orientation`). A page that makes a texture as big as
  the window reads its size here.
- `host.device.safe()` is the safe edges in epx, the same numbers
  `padding=safe` uses: a cutout's insets, with the bottom raised over
  the system bars and a risen keyboard.
  `host.device.screen().safe_epx` is the cutout alone.
- `host.device.now_secs()` is the program's clock, and
  `host.device.last_input_secs()` the clock at the user's last touch,
  key or wheel turn.
- `host.device.rest_secs()` is how long the user has rested: the
  seconds since that last input, and 0 while a finger is on the screen
  or a mouse button is held. Work that must not run under a finger
  waits on it: a finger held still sends no input.
- `host.device.mods()` says which of Shift, Ctrl and Alt are held now,
  and `host.device.mouse_at()` where the mouse is in the window (`None`
  while it is outside). A page reads both in its `frame`, for a look that
  lasts while a key is held: no event says that Ctrl alone went down, and
  none comes while the mouse is at rest. A frame comes when one of the
  keys goes down or up. In a test: `program.set_mods(Mods::CTRL)`.

`host.device` is a field of the host, like `host.ui` and `host.app`, so
a page reads the screen while it holds its nodes for writing:

```rust
fn show_size(&mut self, host: &mut Host<AppState>) {
    let PageUi { page, runtime, .. } = &mut *host.ui;
    // `host.device` is a field apart from `host.ui`: read with
    // the page's nodes held.
    let size_px: WholeSizePx = host.device.screen().size_px;
    self.text.clear();
    let _ = write!(self.text, "{} x {} px", size_px.w, size_px.h);
    runtime.set_text(page, NAMES.size, &self.text);
}
```

A page that keeps something sized for the screen writes
`Page::screen_changed`, which runs when a fact of the screen changed,
with the new screen already in `host.device.screen()`. The program's
state has the same four calls on its own host. With no window (a test)
the screen is made of the frame's size, and a test sets a measured one
with `Program::set_screen`.

What a page asks the device to do (a photo, a save, a link) is
`host.platform`, in the recipe above.

---

## How does a page switch the app's language?

A settings page has a row per language. Its code says which one, and
the engine does the rest:

```rust
match event.handler {
    Handler::German => host.language.set(Some("de")),
    Handler::PhoneLanguage => host.language.set(None), // the device's language
}
```

For that, the app says once, at its start, where a language's texts come
from:

```rust
program.set_translations("en", |tag| match tag {
    "de" | "de-DE" | "de-AT" => Some(german_texts()),
    _ => None, // no texts for it: pages show their files' own
});
program.set_language(saved_pick.as_deref());
```

The function gets a language's tag as a device says its own (`de`,
`pt-BR`) and returns that language's table (`Locale::build`, in "How do
I translate my UI" below), or `None`. Which table serves a tag is the
function's own rule. `"en"` is the language the pages' files are written
in. `set_language` hands over the pick the app saved with its settings:
the engine keeps none between runs. With no pick, pages follow the
device's language.

At a switch the engine does three things, in this order:

1. It loads the font the language's script needs (Arabic, Japanese,
   Thai). A language the page fonts cover loads none.
2. It hands every page the texts: each `text=/key` shows the new
   language in this frame.
3. It calls `language_changed` of every live page, also one that is not
   drawn. That is where a page writes again the texts its code put
   together:

```rust
fn language_changed(&mut self, host: &mut Host<AppState>) {
    let count: String = self.count_text(host); // "2 notes", in the new language
    host.ui.set_text(NAMES.count, &count);
}
```

Without step 3 a text from code stays in the old language until the
page is opened again. Without step 1 before step 2, the first frame in
Japanese draws boxes.

- `host.language.picked()` is the language last asked for (`None`: the
  device's); `host.language.shown()` the one pages show (`None`: the
  files' own texts).
- A page that writes another language than the one shown (a list that
  names each language in its own script) loads those fonts itself, in
  its `loaded`: `host.fonts.load_script_font("ja", false)`. `false`
  stops it from reading every font of the device when the script's known
  file is missing (hundreds of ms on a phone); that row then shows
  boxes.

---

## How do I make a column fill a phone but stop at a maximum on wide screens?

The web's centered-column shape (`width:100%; max-width:N; margin:auto`),
WPF's `MaxWidth` on a stretched panel. In gogo the cap goes on a `fill`
axis, and the side is written out (D245):

```gogo
Layers {
    Column page width=fill, max_width=380, halign=center {
        Label title text="Settings"
        Button done text="Done"
    }
}
```

On a phone narrower than 380 the column fills edge to edge, exactly like
plain `fill`. On anything wider it stops at 380 and centers — by pure
width math, no per-screen-class poses. The side (`halign=center`, or
left/right) says where the leftover space goes when the cap binds. It is not
required: with no side written the column centers, as WPF does.

On a stack's own stacking axis (a width cap in a `Row`, a height cap in a
`Column`) a cap on a `fill` axis is refused (G1002: the slot is the frame
there) — cap the stack itself. Margins
inset the measuring space, and rigid content wider than the cap is cut at
it (the cap is a hard edge, the same as the hug cap).

---

## How do I show a file's path with a button right after it?

Give the path's Label `clip_text=path` and no width:

```gogo
View v {
    Row width=fill, spacing=4 {
        Label path text="FanRust/crates/app/ui/effect_select.gogo", clip_text=path
        Button copy text="Copy"
        gap fill
        Label done text="78%"
    }
}
```

The path is as wide as its words, and "Copy" sits right after it. In a narrow window the path is the first to give way: it loses folders from its middle (`FanRust/…/ui/effect_select.gogo`), so its file name and the button stay in view. `clip_text=end` cuts any other text the same way, at its end.

A cut Label is as wide as its words only in a `Row`. In a `Column` or a tile it asks for no width and is cut to the room it gets, so a long caption never widens its tile.

---

## How do I make a box scroll when its content is too tall (a menu)?

Give the exact size to a `Scroll` — a Scroll axis is allowed to be smaller
than its content (that's its whole job); any other exact-size box cuts off
what does not fit. A Scroll pans down only unless `allow=` says
otherwise, and its width is a box's width like any other, so a menu hugs
its width and pans down:

```gogo
Scroll halign=center, valign=center, height=100, width=hug {
    Column menu spacing=12 {
        Button text="Ok"
        Button text="hello"
        Button text="hello1"
        Button text="hello2"
        Button text="hello3"
    }
}
```

The centering moved to the Scroll — it is the 100-tall box now; the Column
inside takes the viewport and scrolls past it (touch pan, fling, springy
edges — see "How do I let a list scroll under the notch?" for insets). A
height that hugs too leaves nothing to scroll, and the build warns (G1021). For selectable
rows use a `List` instead; it scrolls itself and must not sit in a `Scroll`.

Don't know how tall the menu should be? Cap the hug instead of picking a
number — the box grows with its content, then scrolls (D138):

```gogo
Scroll halign=center, valign=center, width=hug, height=hug, max_height=300 {
    Column menu spacing=12 {
        Button text="New Game"
        Button text="Continue"
        Button text="Settings"
    }
}
```

Two more words tune the axes: `allow=horizontal` (or `both`) names the
sides that pan outright (a strip of pictures that pans sideways; a Scroll
that pans down only, the default, holds its content to its width, so text
with `wrap=true` wraps on screen and one line too long to wrap is cut at
the edge on its own), and `bars=never`
hides the scroll bar while the axis keeps panning — the handheld look.
Without it the bar lies over the content while the mouse is there, so
nothing moves when it comes or goes; `bars=reserve` puts it beside the
content, in room of its own. `scrollbar_side=top` puts a strip's bar over it
in place of under it (a `Tabs` has it there with no word).

---

## How do I center a control?

`halign` and `valign` — and they work the same on a free layer
(`Layers`) and inside containers (`Column`, `Row`,
`Panel`, `Scroll`), with one exception: along a stack's own line (`valign`
in a `Column`, `halign` in a `Row`) they do nothing:

```gogo
Layers page {
    Panel dialog halign=center, valign=center, background=panel,
            corner_radius=8, padding=16 {
        Label text="Centered both ways", font_size=15, font_color=text
    }
}
```

```gogo
Column spacing=8 {
    Label title text="brush", font_size=15
    Button okButton halign=center, text="OK", min_width=120
}
```

`halign` takes `left/center/right`, `valign` takes `top/center/bottom` —
they only say *where*; *how big* is the `width`/`height` triad in the
previous recipe (`halign=center, width=fill` is an error — fill leaves
nothing to position). And these place the *control*; `horizontal_alignment`
in the next recipe places *text* inside its box.

---

## How do I line up a small text with a large one?

`valign=baseline` on each text of the Row: their letters stand on one line,
whatever the font sizes. A button, a field and a picture can say it too (a
picture stands with its bottom on the line).

```gogo
Row spacing=8 {
    Label title text="Boss fight", font_size=20, valign=baseline
    Label status text="busy", font_size=12, valign=baseline
}
```

`valign=center` puts the middles of the two boxes on one height, so the small
letters end over the large ones' line.

---

## How do I center or wrap text?

`horizontal_alignment` / `vertical_alignment` place the text inside the
Label's own box (WPF `TextAlignment`, plus the vertical centering WPF rows
give you for free):

```gogo
Label caption text="fullscreen", font_size=12, horizontal_alignment=center
Label rowLabel text="save + share", font_size=15, min_height=48, vertical_alignment=center
```

Wrapping is `wrap=true` (WPF `TextWrapping="Wrap"`). A wrapping
Label needs a width to wrap against — its own `width=` (a number or `fill`),
a container that stretches it, or `max_width=fill` on a hugging box (wrap at
the screen). A `min_width` is only a floor, the text does not wrap at it:

```gogo
Label blurb text="A longer description that wraps onto several lines",
    font_size=13, min_width=180, wrap=true
```

A Label that hugs its own width (`width=hug`, or `halign=` and no width),
or sits in a `Row` with no width word, renders its wrap-text single-line at
its full text width (hug = natural size, D254). `wrap=true` beside
`width=hug` with no `max_width` is linted (G1004).

A Button, a Check, a Radio and a Toggle fold the text on their line the
same way, and each grows as tall as its lines:

```gogo
Button saveCopy text="Save a copy to the gallery", wrap=true, width=140
```

---

## How do I add margins?

WPF `Margin` splits into three tools, by intent:

- **Space between siblings** — `spacing` on the panel: `Column spacing=8`.
- **Breathing room around content** — `padding` on a `Panel` (or a button).
  A `Panel` with `padding` and no `background` draws nothing — the
  transparent margin wrapper:

```gogo
Panel padding=12 {
    Label text="12 epx of air on every side", font_size=15
}
```

  A `Layers` (and the `View` root) takes `padding_*` directly — free
  placement is gogo's own math, so the air folds into every child's
  placement with no wrapper at all:

```gogo
Layers padding_left=10, padding_right=10 {
    slot track width=fill, height=20, valign=center { ... }
}
```

- **Air around a free child** (under `Layers`) —
  `margin=N`, or per-edge:

```gogo
Layers body {
    Column fileOps valign=bottom, margin_left=40, margin_bottom=90 {
        Button openButton text="Open"
        Button saveButton text="Save"
    }
}
```

Margins bind to the edges the alignment touches: both on a filled axis, the
near edge otherwise. On a centered axis a per-edge margin shifts the box by
half of itself (`margin=N` adds none there). A Column, a Row, a `choice`,
a Flow, a Grid, Tiles and a List place their children themselves and
refuse margins on them (G1014) — `spacing`/`padding`/`gap` own that job,
and the error will point you back here. The one body of a Scroll takes
margins.

---

## How do I put extra space between two stack children?

`spacing=` is uniform — the same air between EVERY pair. For a one-off
break (a bigger gap between groups, or "push the rest to the far edge"),
drop a `gap` in:

```gogo
Column spacing=8 {
    Label title text="Brushes"
    gap 12                       // fixed: 12 epx, on top of any spacing
    Row { ... }
}
Row {
    Label caption text="Size"
    gap fill                     // elastic: takes the leftover space
    Button close text="X"
}
```

`gap` is a structure word (lowercase, like `row`/`skip`): it takes one size
word and nothing else — no name, no props, no children. Space you need to
address (style, animate, collapse from a `when`) is a layout element — use
a real node instead. Row/Column only; in a `Flow` use `spacing=`, in a
`Grid` size the tracks, under `Layers` position with margins.

---

## How do I make a button size to its content?

You don't have to — gogo buttons do it (WPF behavior):

```gogo
Button settingsRow {
    Panel padding=6 {                       // measured air — WPF Padding
        Row spacing=6 {                     // passive content never steals the press
            Image source="res://icons/settings.png", min_width=32, min_height=32
            Label text="settings", font_size=12, vertical_alignment=center
        }
    }
}
```

The button's minimum becomes the content's (6+32+6 tall here, icon+text+air
wide) and follows it live. Rules of thumb: `min_width`/`min_height` merge via
max; an exact size (`width=50`, `50x90`) clamps its axis — content never
grows it. Air works both ways (D242): `Panel padding=N` and positive
placement margins both count into the derived minimum — the empty space you
declared is space the button reserves. Negative margins mean "stick out past
the edge on purpose": the part that hangs out comes off the derived
minimum, never below zero. See REFERENCE "Button content
sizing".

---

## How do I overlay controls (layers)?

Put them in a `Layers`: children stack in declaration order — later = on
top — and each child places itself with the usual `halign`/`valign`/`width`/
`margin` words:

```gogo
$shade = #000000B0      // black, and see-through by its last two digits

Layers screen {
    Image photo source="res://photo.png", width=fill, height=fill
    Rectangle scrim color=$shade, width=fill, height=fill   // darkens below
    Panel toast halign=center, valign=top, margin_top=20,
            background=panel, corner_radius=6, padding=10 {
        Label text="Saved!", font_size=15, font_color=text
    }
}
```

The layer host is a `Layers` (the `View` root and a `Panel` stack their
children the same way) — a `Column`/`Row`
would lay the children out in a line instead of letting them stack.

---

## How do I show one painting or world behind several pages (a backdrop)?

Make it a page of its own, the **backdrop page**, and tell TurboDot once
(`host.nav.set_backdrop(BoardPage)` in the first page's `loaded`). It is
outside the back stack and lives as long as the program.

A page that shows it says so in its own file, in a `page` block:
`backdrop` first, then the page's root.

```gogo
page {
    backdrop
    View penPage {
        Row halign=center, valign=bottom, padding=16, spacing=8 {
            Button help text="Help"
            Button done text="Done"
        }
    }
}
```

What TurboDot does with that line:

- It draws the backdrop page once, at the bottom, and never moves or
  fades it: a root that slides in moves only itself.
- The page is drawn straight on the backdrop. Pages under it on the back
  stack are not drawn from its first frame, and the page under it comes
  back (its `back_enter`) when it leaves. So a menu can open a page on
  the backdrop: the menu is hidden, the backdrop shows, and Back returns
  to the menu.
- While no drawn page says `backdrop`, the backdrop page is not drawn.
- A touch goes to the page first. A page that says `const
  TAKES_EVERY_TOUCH: bool = false;` lets a touch its nodes do not take go
  on to the backdrop page (a stroke on the painting, a drag in the
  world). A page that does not say so keeps every touch.

A page on the backdrop writes no `const KIND`: it is a fullscreen page.
A dialog over it stays `PageKind::Overlay` and shows the page that
opened it. Another page reaches the backdrop page with
`host.with_backdrop(|board: &mut BoardPage, host| …)`. `with_page`
reaches it too while no other live page is a `BoardPage`.

`examples/backdrop` in the repository is a whole program in this shape:
a board, a home page on it, a list that covers it, a page opened from
the list that is on the board again, a dialog, and the split page of
the next recipe.

---

## How do I show the backdrop in one box of a page, not the whole window?

Say a photo editor has a clone tool: the photo you copy from on the
left, the painting you copy onto on the right. The painting is the
backdrop page, and the pages around it say `backdrop`. On this page it
has to fit the right pane only. Laid out over the whole window, its
left part sits under the photo, and a finger on the photo lands on the
painting.

Name the pane on the `backdrop` line:

```gogo
page {
    backdrop in=paintingPane
    View clonePage {
        Row width=fill, height=fill {
            ChildPage photoPane page="photo.gogo", width=fill(2), height=fill
            Layers paintingPane width=fill(3), height=fill
        }
    }
}
```

That one word does three things for you:

- TurboDot lays the backdrop page out in `paintingPane`'s rectangle,
  on whole device pixels, so its picture is sharp. A box beside it (a
  child page here) meets it on the same pixel, with no gap.
- A finger outside `paintingPane` does not reach the backdrop page.
  Inside it, the backdrop page's box gets the place measured from its
  own corner (`at`) and from the window's (`window`, `window_px`).
- When the box moves, the backdrop moves in the same frame: a `when`
  that seats the box elsewhere as the screen turns, or code that writes
  its size in a handler or in `after_layout`.

While the box is gone or hidden, the backdrop page is not drawn and
takes no touch. It stays still while the page's root slides in: the
box at rest counts. A page with bare `backdrop` over this one has the
backdrop in the whole window again.

A name that is not a box of the page's own file is a build error. With
`backdrop in=painting` in the page above, saved as `page.gogo`:

```text
page.gogo:2: error G7025: `backdrop in=painting`: no box named `painting` in this page's file — `in=` names a box written in the page's own root (a part of a widget is written in the widget's file)
```

A page that shows the backdrop's type a second time, in a child page
(the left pane of the split page in `examples/backdrop`), has two live
pages of one type: `host.with_backdrop` reaches the backdrop page,
`host.with_child_page` the other.

---

## How does the page on top hear the backdrop page?

Say the backdrop page is a painting with an eyedropper. On the main
screen, a color picked from the painting is the brush's color. On an
effect page opened over the main screen, the same pick is the effect's
color, and the brush must not change. The painting does not know which
page shows it.

The backdrop page says what it tells, in its `page` block:

```gogo
page {
    signal marked
    View boardPage {
        Button mark text="Mark", halign=center, valign=center
    }
}
```

Its code raises the signal: `host.emit(Signal::Marked)`.

A page that wants to hear it says so on its `backdrop` line, with the
backdrop page's file and a handler:

```gogo
page {
    backdrop page="board_page.gogo", on:marked=BoardMarked
    View home {
        Button tools text="Tools"
    }
}
```

The page's `handle` gets `Handler::BoardMarked`, on the page's root.
A signal that carries a value (`signal picked(u32)`) brings it along,
typed (`Handler::BoardPicked(7)`).

Here is who gets it, with the pages of `examples/backdrop`:

- On the home page alone, the home page gets the board's signal.
- Open the pen page over it (its file says `backdrop` too): now only
  the pen page gets it. The home page under it gets nothing.
- Close the pen page: the home page gets it again at once, while the
  pen page is still sliding away.

The rule: the page on top gets it. A page on top whose `backdrop` line
wires no signal (the split page) hands it to nobody, not to the page
under it either.

`page=` is there because the program's code picks the backdrop page
(`host.nav.set_backdrop`), so the build could not tell otherwise which
signals it has. With the file named, a misspelled signal does not
build. With `on:markd=` in the page above, saved as `page.gogo`:

```text
page.gogo:2: error G7024: `on:markd`: the backdrop page has no signal `markd` — `board_page.gogo` declares `marked`
```

---

## Should a part be a page or a widget?

A part of a screen with its own file and its own code can be written
two ways: as a **widget** the page's file places, or as a **page** of
its own that sits in a box of another page (a child page, next recipe).

Write a widget unless one of these holds:

1. **The user goes to it and leaves it.** It slides in, the back key
   leaves it, it is on the back stack. That is a page.
2. **Making it is heavy, or nothing of it may stay in memory.** A dialog
   with pictures and GPU work made a moment after the program starts; a
   splash only the first run shows. A widget is made with its page, at
   every start. A page is made when the code says, and freed whole.
3. **Its code needs the program.** A widget's code reaches its own
   nodes. A page's code reaches the program's state, opens pages, hears
   the back key and draws with the GPU.

What each is:

| | Widget | Page |
|---|---|---|
| Written | `widget EditBar { … }`, placed by a line of a page's file | its own file and struct, set by code |
| Made | with its page | when code says; freed when it leaves |
| Nodes | in its page's tree: one layout, one draw list | its own tree, layout and draw list |
| Tells its parent | `signal`, wired on the line that places it | `signal`, wired on its `ChildPage` line |
| Its parent tells it | a call on its struct (`self.widgets.toolbar`) | `host.with_child_page(…)` |
| Its code reaches | its own nodes | the program (`Host`) |
| Size | takes part in its page's layout | fills its box |

A widget that is hidden costs little: with `visibility=gone` gogo lays
out and draws nothing of it. Its nodes are still made with the page. So
"it is not always shown" is no reason for a page; "making it is heavy"
is.

## How do I show a page inside another page (a child page)?

Some parts of a screen are pages in their own right: a tool strip two
screens share, a dialog the program makes a moment after it starts, a
splash only the first run shows. Each has its own `.gogo` file, its own
struct and its own handlers. Written as a widget, such a part is made
with its page at every start, whether it shows or not.

Make it a **child page**. The parent page's file has a `ChildPage` box
where the part goes. The box names the child page's file, and wires
what the parent wants to hear from it:

```gogo
View homePage {
    // Empty: the page's code sets the splash in it on a first run.
    ChildPage welcome page="welcome.gogo", width=fill, height=fill,
        on:start_pressed=StartPressed
    Row bar valign=bottom, padding=16, spacing=8 {
        Button paint text="Paint"
        Button open text="Open"
    }
}
```

The child page's file says what it tells its parent, in its `page`
block:

```gogo
page {
    signal start_pressed
    View welcomeRoot {
        Button start text="Start"
    }
}
```

The parent page's code sets the child page into the box when it wants
it (in `loaded`, in a handler, when a timer runs out):

```rust
host.nav.set_child_page(NAMES.welcome, WelcomePage);
```

It takes the child page out when it is done with it. Here that is in
`handle`, where the box's `on:start_pressed=` line sends the signal:

```rust
// The splash's signal: the home page takes it away.
Handler::StartPressed => host.nav.remove_child_page(NAMES.welcome),
```

The child page's code raises its signal. It names no page it sits in:

```rust
Handler::Start => host.emit(Signal::StartPressed),
```

What TurboDot does:

- It lays the child page out in the box's rectangle and draws it at the
  box's place in the file: over what the file writes before the box,
  under what it writes after. Here the bar's two buttons stay on top of
  the splash. A press on one of them is the button's; a press beside
  them is the child page's.
- The child page shows and hides with its box, and moves and fades with
  it. A box that is gone or hidden draws no child page, and that page
  takes no touch, gets no `frame` and is not asked `needs_frames`. It
  hears `covered` when its box stops being drawn and `show` when it is
  drawn again, and it stays laid out: a dialog made ahead in a hidden
  box shows at once.
- `remove_child_page` calls the child page's `left`, then frees it. A
  field of the child page commits first, as on a page that leaves. A
  page set in a box that holds one takes its place the same way. A child
  page nobody takes out lives as long as its parent page.
- A run that sets no child page makes nothing of it: no nodes, no
  struct, no picture.

The two pages talk these ways:

- **The child page tells its parent** with a signal (`host.emit`). The
  parent's `handle` gets the handler its `ChildPage` line wires, once
  the child page's function has returned and before pages are laid out.
  A signal carries a value when its line says so:
  `signal picked(i32)` reaches the parent as `Handler::Picked(7)`. A
  signal the line does not wire goes nowhere.
- **The parent calls its child page** at once:
  `host.with_child_page(NAMES.welcome, |page: &mut WelcomePage, host| page.greet(host, "Hello"))`.
  It allocates nothing: a parent may do it every frame.
- **A child page in a row of a `repeat`** (an open file in a pane, a page
  a tab) has a box that wires no signal. It calls its parent at once:
  `host.with_parent_page(|desk: &mut DeskPage, host| desk.open_note(host, "Trip"))`.
- **Any page calls any other** at once, by its struct:
  `host.with_page::<ToastPage>(|toast, host| toast.say(host, "Saved"))`.
  A page whose own function is running is not reached: the call returns
  false.

`page=` types the box by its file: code that sets the page of another
file into it does not build. A `ChildPage` with no `page=` takes any
page, and so does any other node (`Panel splashBox`); such a box wires
no signal.

A box that shows one of several pages, a page a tab, keeps the others
asleep: "How do I show a page a tab, and keep each as it was left?".

Two boxes with nothing drawn between them have one place in the paint
order: the child page set first is under the one set later.

In `examples/notes` the footer is a child page of two pages: the home
page wires its `sample_added` signal, the edit page wires none.

## How do I open a page with no slow first frame?

A page's first open is its slowest. Its nodes are made, its text is
shaped and its letters are drawn for the first time, its pictures are
decoded. On an old phone that is a frame several times as long as the
others, and the page's slide starts late.

Do that work before the user asks for the page. It takes two lines.

**Make the page ahead.** A cached page (`CachedPage`) can be made
before its first open. The first page's `loaded` does it:

```rust
// Made now, opened later: that open finds its nodes built.
host.nav.preload_if_cache_enabled(HelpPage);
```

**Mark the page.** One line in the page's `impl` tells TurboDot to warm
the page while it waits:

```rust
impl CachedPage<AppState> for HelpPage {
    const PAGE: &'static BuiltPage = &PAGE;
    type Handler = Handler;
    // While the page waits unseen and the user rests, the engine
    // shapes its text and loads its pictures.
    const HINT_PRELOAD: bool = true;
```

The page opens as any page does, `host.nav.go(HelpPage)`: TurboDot
shows the one made ahead.

What TurboDot does with a marked page that is alive and not drawn:

- It lays the page out for the screen, as it does every live page.
- While nothing moves and the user does nothing, it shapes the page's
  texts, draws their letters and sends them to the GPU. It works in
  pieces of 2 ms, a few milliseconds apart, and stops at an input: a
  touch waits for one piece at most.
- It decodes the page's pictures on the decode thread, also the ones
  no line marks `loading=lazy`, and uploads them in the same 2 ms
  pieces. No frame decodes or uploads a picture of a marked page that
  is not drawn.
- When the page is laid out again (the language changed, the phone was
  turned, the page's code wrote to it), it warms what is new.

The page's first frame then finds its text and its pictures ready.
What the page's own code does when it shows still runs in that frame:
a text that `show` writes is new at each open.

A dialog that is a child page is warmed the same way. Set it ahead
into a box that keeps its room and draws nothing, and mark its page:

```gogo partial
// Not drawn until code shows the box. The dialog is laid out in the
// box's rectangle all the while.
ChildPage picker page="picker.gogo", width=fill, height=fill,
    visibility=space_only
```

A box that is `gone` gives its child page no room: that page is laid
out when the box first shows, and nothing of it is warmed before.

When to mark a page:

- Mark the pages a user opens often and expects at once. A page opened
  once a month can pay for its first open.
- A marked page costs memory while nobody sees it: its pictures are on
  the GPU, and its letters take room in the letters' texture. When
  that texture is full, warming stops for the page; what is left is
  drawn at its open.
- On a phone with little memory, say
  `host.nav.set_page_cache_enabled(false)` at the start. Then
  `preload_if_cache_enabled` makes no page, and nothing is warmed for
  it.
- A page that is not marked is never warmed, made ahead or not.
- A host with a loop of its own calls `program.warm_piece(..)` between
  its waits, until it returns false.

---

## How do I build a full-screen dialog?

Root children place freely (`View` is the root keyword — no wrapper, ever),
and input surfaces are DECLARED: the plate that blocks what's behind it says
`interactive=true`, and any region that must swallow stray taps gets an
invisible catcher. Nothing blocks by accident — the root and all passive
structure are input-transparent:

```gogo
View settingsSheet visibility=gone {
    // swallow taps beside the card (nothing behind may react):
    Rectangle catcher interactive=true, color=#00000000
    Panel card interactive=true, margin_left=40, margin_right=40,
            valign=center, background=#1F1F1FFF, padding=12 {
        Column spacing=8 {
            Label text="Settings", font_size=24
            Button closeButton text="Close", min_height=44
        }
    }
}
```

Skip the catcher when what's underneath SHOULD stay live (a sidebar next to
a still-tappable list); size it with margins when only a region must be
covered. The card's `interactive=true` keeps taps on the plate itself from
falling through between its controls.

---

## How do I draw custom visuals from code (fills, meters, charts)?

First check whether gogo can say it. A bar that follows a value is
`reveal_x=` or an `automatic=length` slot; a ring is an `Arc`; a fade is a
`Gradient`. For what gogo cannot say (a chart, a color wheel, the pieces
of a board game), put a `Surface` where it goes: a box that the program's
code draws. Its line says how the code fills it, and there is no default:

- `draw=commands`: the code writes gogo draw commands (rectangles,
  circles, arcs, text), and gogo keeps them. This recipe.
- `draw=picture`: the code hands over one picture. The next recipe.
- `draw=gpu`: the code makes GPU draw calls of its own (3D, a shader of
  its own) in the pass that draws the pages. The recipe after that.

```gogo
View scorePage {
    Layers width=fill, height=fill {
        Surface photo draw=picture, fit=cover, width=fill, height=fill
        Surface score draw=commands, width=120, height=32, halign=right, valign=top
    }
}
```

One owner per thing: the file owns the box (where it is, how big, what is
over it), the code owns what shows inside. A `Surface` has no size of its
own and holds no child: what goes over it is a node after it in the same
`Layers`.

gogo asks for a Surface's commands when it shows for the first time and
when its size changed. After each frame the host writes what gogo asks
for, in the Surface's own space: (0, 0) is its top left corner.

```rust
fn write_surfaces(host: &mut Hosted, points: u32) {
    while let Some(ask) = host.rt.next_surface_to_draw() {
        let mut out: SurfaceCommands = host.page.write_surface(ask);
        let whole: RectEpx = RectEpx { x: Epx::ZERO, y: Epx::ZERO, w: out.width(), h: out.height() };
        out.draw(Draw::Quad { rect: whole, color: Color_Straight_Srgb_4xU8_RGBA([0, 0, 0, 0x80]), corner: Epx(6.0), border: Epx(0.0), border_color: Color_Straight_Srgb_4xU8_RGBA::TRANSPARENT });
        let text: StrId = out.text(&format!("{points} points"));
        out.draw(Draw::Text { rect: whole, text, key: NO_KEY, font_size: Epx(16.0), color: Color_Straight_Srgb_4xU8_RGBA::opaque(0xFFFFFF), halign: TextAlign::Center, valign: TextAlign::Center, wrap: false, font: NO_STR, clip: gogo_ui::ClipText::NoClip });
    }
}
```

In every other frame gogo draws the commands it kept, and the code does
nothing. When what they show is out of date (here the points changed),
the code says so, and the next frame asks again:

```rust
    host.rt.surface_changed(&mut host.page, score);
    host.frame(0.016);
    write_surfaces(&mut host, 4);
```

`out.text(..)` gives the id a `Draw::Text` names its text by. A text that
changes with every write goes into the string the write before used, so
it adds no string to the page.

A page of a TurboDot program writes the same commands in
`Page::draw_surface` and says `host.ui.surface_changed(NAMES.score)`. The
engine does the asking.

To hear touches on a Surface, give it `interactive=true` and
`on:pointer=<name>`: every sample of a press arrives as a `Pointer` event
with the place inside the box, which finger it is, its pressure and the
buttons down. `on:pointer=` takes one finger at a time; write
`on:pointer_multi=<name>` in its place to take every finger that lands on
the box (the next recipe). Add `on:hover=<name>`
for a mouse that moves over the box with no button down (a brush outline
follows it), and `on:wheel=<name>` for its wheel (a zoom at the mouse):

```gogo
Surface pad draw=commands, width=200, height=200, interactive=true,
    on:pointer=drawn, on:hover=aimed, on:wheel=zoomed
```

---

## How do I let people zoom a list or a text with Ctrl and the wheel?

Someone with a large screen far away wants the letters of a list larger.
Give the list an `on:zoom=` line:

```gogo
View filesPage {
    Row width=fill, height=fill {
        List files width=240, height=fill, row_height=24,
            on:zoom=FilesZoomed {
            repeat names as $name by $name {
                ListItem width=fill, padding_left=8 {
                    Label text=$name, font_size=13, valign=center
                }
            }
            empty { }
        }
        Label text="A list beside it stays as it is", halign=center,
            valign=center
    }
}
```

Name the part once. Its zoom is then the same on every page that shows files,
and at the next start:

```rust
/// A part of the program with a zoom of its own, on every page.
const FILES: ZoomPart = ZoomPart::new("files");
```

The levels are in your settings, as `zoom: ZoomLevels` ("How do I keep settings
for the next start?"). The page has a `zoom: PageZoom`, made with
`PageZoom::new(FILES)`. It takes the wheel into the levels, and writes them
on its list:

```rust
fn handle(&mut self, host: &mut Host<AppState>, event: PageEvent<Handler>) {
    match event.handler {
        Handler::FilesZoomed => host.app.settings.zoom.take(FILES, event.kind, WheelStep::default()),
    };
}

fn frame(&mut self, host: &mut Host<AppState>, _dt_sec: f32) {
    self.zoom.apply(host.ui, &host.app.settings.zoom, &[NAMES.files]);
}
```

In `show`, `apply_at_once` writes them with no glide:

```rust
self.zoom.apply_at_once(host.ui, &host.app.settings.zoom, &[NAMES.files]);
```

The rows get taller, the letters and the padding larger, and the row under
the mouse stays there. Ctrl+0 brings back the size the file writes.

- **A settings page** sets it with "+" and "−":
  `zoom.set(FILES, FILES.larger(zoom.of(FILES)))` goes up by ten percent.
- **How far a notch of the wheel goes**: `WheelStep::default()` is 4 %. Keep
  one in your settings to let the person pick it.
- **How far it zooms**: from half to three times, or
  `ZoomPart::new("picture").between(0.25, 8.0)`.
- `zoom=1.25` on a box's line makes it larger with no code.
- **With no levels to keep**, `EventKind::Zoom { to, .. }` says the zoom to
  write: `host.ui.runtime.set_prop(NAMES.files, prop::ZOOM, to)`.

---

## How do I take two fingers at once (a pinch, a zoom)?

A box with `on:pointer=` takes one finger at a time: a second finger on
it does nothing. Someone writes a crop page that way, pinches the
picture, and nothing zooms. (A debug build says so once, and names the
word below.)

Write `on:pointer_multi=` in its place. The box then takes every finger
that lands on it, and each finger has a press of its own, from its
landing to its lift:

```gogo
View page {
    Layers width=fill, height=fill {
        Panel ground width=fill, height=fill, background=panel, interactive=true,
            on:pointer_multi=ground_fingers
    }
}
```

Every sample of every finger arrives as a `Pointer` event under the one
handler name, `ground_fingers`. The sample's `finger` is the same number
from a finger's landing to its lift, so the code keeps the fingers that
are down by it. Two of them moving apart or together is the zoom:

```rust
impl Fingers {
    /// Takes one `Pointer` event of a box with `on:pointer_multi=`.
    pub fn sample(&mut self, phase: Phase, sample: PointerSample) {
        let spread_before: Option<Epx> = self.spread();
        match phase {
            Phase::Down => self.down.push((sample.finger, sample.at)),
            Phase::Move => {
                if let Some(finger) = self.down.iter_mut().find(|finger| finger.0 == sample.finger) {
                    *finger = (sample.finger, sample.at);
                }
            }
            Phase::Up | Phase::Cancel => self.down.retain(|finger| finger.0 != sample.finger),
        }
        // Two fingers that moved apart or together: a zoom.
        if let (Phase::Move, Some(before), Some(now)) = (phase, spread_before, self.spread()) {
            self.zoom *= now / before;
        }
    }

    /// Distance between the fingers, while exactly two are down.
    fn spread(&self) -> Option<Epx> {
        match self.down[..] {
            [(_, a), (_, b)] => Some(a.distance_to(b)),
            _ => None,
        }
    }
}
```

- One finger on a Button or Slider inside the box (a Button on the
  ground) is that node's. Once a second finger comes down on the box or
  inside it,
  both are the box's: the Button lets go with no tap, and the box gets a
  `Down` for its finger at the place it is now, with the sample's
  `started_on_descendant` true. A photo with handles drawn on it needs
  that: one finger on a handle turns it, two fingers zoom the photo. A
  node that must keep its finger while two others zoom (a slider in a
  panel) goes beside the box in the file, not inside it.
- A mouse is one pointer on either wire. The box hears its primary
  button alone; `mouse_buttons=any` lets the right and the middle button
  in too (a painting that pans with the middle one).
- A node writes `on:pointer=` or `on:pointer_multi=`, never both (G0086).
- A `Surface` follows the same rule: `on:pointer_multi=` for a painting
  that zooms with two fingers.

---

## How do I show a picture my code renders (a live preview, the canvas)?

Put a `Surface` with `draw=picture` where the picture goes. The file owns
the box (size, place, `fit=`), the code owns the picture:

```gogo
Panel previewStrip background=#000000FF {
    Surface preview 240x80, draw=picture, halign=center, fit=distort
}
```

A Surface's name has a type by its `draw=`: a built page has it in
`NAMES` as a `PictureSurface`, and a page compiled while the program runs
finds it by name. A picture cannot be handed to a box the file fills
another way: that does not compile.

```rust
    let photo: PictureSurface = PictureSurface::find(&host.page, "photo").expect("photo");
    let score: CommandSurface = CommandSurface::find(&host.page, "score").expect("score");
```

The code hands the Surface a key of the host's picture table:

```rust
    let picture: ImageKey = ImageKey::new(7);
    host.rt.set_picture(photo, picture);
```

and hands its renderer the texture under the same key:

```rust partial
// once: a handle on the renderer for that key
let on = ui.external_image(picture);
// whenever the picture is another texture, or you drew into it: say so
ui.set_external_image(&device, on, Tex_Image_Straight_Srgb_4xU8_RGBA::new(&texture), Pixels::Changed);
```

(`ui` here is the host's renderer, `gogo-wgpu`'s `UiRenderer`. It is not
part of `gogo-ui`, so the tests do not compile this example. `gogo-ui`
hands the renderer the picture's key in the draw list; showing the pixels
is the renderer's job.)

The Surface shows nothing until the code hands it a picture. It draws the
picture as an `Image` draws a file: `fit=`, `window=` and `sampling=`
mean the same. It has no size of its own, so its line writes one, or
`fill`. A canvas made of tiles is a `repeat` whose row is a Surface: each
row gets its own key.

A page of a TurboDot program keeps no key. It hands the Surface a texture
in `Page::before_draw`
(`host.ui.set_picture_texture(NAMES.preview, texture, Pixels::Changed)`),
or pixels from anywhere (`host.ui.set_picture(NAMES.preview, size, rgba)`).
`host.ui.clear_picture(NAMES.preview)` takes the picture off again: the
Surface shows nothing, and the page and the renderer let go of it. A
Surface holds its picture until then, or until its page is freed, so a
page with a big photo calls it when it starts to leave.

`Pixels::Changed` says that the page drew into the texture, `Pixels::Same`
that it did not. gogo repaints only the parts of the window that changed,
and cannot see into a texture. **Draw into it again, hand it over again**:
until then the window shows the old pixels.

Many small pictures can share one texture: a page draws ten thumbnails
into one texture in one pass, and hands each Surface its own rectangle
(`texture.slice([0, 64, 80, 45])`, left, top, width and height in the
texture's pixels). The rectangle is
the Surface's `window=`, so `aspect=natural` takes its shape. A smoothed
picture drawn bigger, or between two pixels, reads one pixel past its
rectangle: leave a gap between rectangles, or repeat each rectangle's
edge pixels into it.

An `Image` names a picture file and nothing else: `source="preview://brush"`
on an Image is an error (G2023) that names the Surface to write.

---

## How do I place something from where layout put a node?

A picture fitted into the room the file leaves it, a bar seated over a
node: the code needs the node's rectangle of THIS frame. In
`Page::frame` it reads the rectangle of the frame before, because
`frame` runs before layout. So after the phone is turned, the picture
would sit in the old place for one frame.

A page of a TurboDot program writes it in `Page::after_layout`, which
gets the layout of this frame as `layout`:

```rust
fn after_layout(&mut self, host: &mut Host<'_, AppState>, layout: &Layout<'_>) {
    let room: RectEpx = layout.rect(NAMES.room);
    if room != self.fitted_for {
        self.fitted_for = room;
        host.ui.runtime.set_prop(NAMES.picture, prop::WIDTH, room.w.min(room.h));
    }
}
```

- It is called after the page was laid out, and only in a frame that
  laid it out. A still page is not called.
- What the page writes there is laid out once more before the draw. No
  frame shows the old place.
- Write only what changed, as above. A page that writes at every call is
  laid out twice in every frame that lays it out.
- Anywhere else, a page asks `host.ui.layout()` for its last layout.
  The answer is `None` until the page was laid out once: in `loaded`,
  in `show`, in its first `frame`. So no code reads a rectangle that
  does not exist yet.

---

## How do I draw part of a page into a texture?

A text burned into a painting, a share card, a label a game puts on a
quad in its world: nodes of a page, kept as a picture.

A page of a TurboDot program draws one of its nodes, with everything
inside it, in `Page::before_draw`:

```rust
fn before_draw(&mut self, host: &mut Host<'_, AppState>, gpu: &mut PageGpu<'_>) {
    if !self.is_card_wanted {
        return;
    }
    let Some(layout) = host.ui.layout() else { return };
    self.is_card_wanted = false;
    let card: RectEpx = layout.rect(NAMES.card);
    let place = TexturePlacement {
        px_per_epx: PxPerEpx(3.0),
        origin_epx: card.origin(),
        size_px: (card.size() * PxPerEpx(3.0)).to_whole(),
        turn: None,
    };
    self.card = Some(host.ui.draw_to_texture(gpu, NAMES.card, place));
}
```

- The walk, the text shaping and the shader are the screen's, so the
  texture holds what the user sees. `px_per_epx` is the texture's own
  scale: here three pixels per epx, whatever the screen has.
- `before_draw` is the one call that has a `PageGpu`. A tap that wants
  the texture sets a flag in `handle`, as `is_card_wanted` here.
- The texture's colors are multiplied by alpha, and it is transparent
  where nothing was drawn. Its type says so.
- Each call makes a texture and a pass. Draw at a change, not in every
  frame.

Nodes that no screen shows (art for a file to save, a panel for a wall
of a world) go into a page of their own, kept off screen:

```rust
fn loaded(&mut self, host: &mut Host<'_, AppState>) {
    self.art = Some(host.nav.keep_off_screen(ArtPage, SizeEpx::new(1024.0, 960.0)));
}

fn before_draw(&mut self, _host: &mut Host<'_, AppState>, gpu: &mut PageGpu<'_>) {
    let Some(tile) = self.art.and_then(|art| gpu.draw_to_texture(art, ART.frame, self.art_place)) else { return };
    self.art_tile = Some(tile);
}
```

- The kept page is a page like any other: a file, a struct, `show`,
  `frame`, the program's language. It is laid out for the size named,
  at one pixel per epx: the window's size and scale do not reach it.
- It lives with the page that keeps it. Another page writes into it
  with `host.with_page`.
- It is laid out at the frame after it was kept. Drawn before that, it
  draws nothing (`None`).

---

## How do I draw 3D, or with a shader of my own, inside a page?

Put a `Surface` with `draw=gpu` where it goes:

```gogo
View shop {
    Layers width=fill, height=fill {
        Surface model draw=gpu, width=fill, height=300, valign=top
        Panel buyBar valign=bottom, height=56 { }
    }
}
```

The code's GPU draw calls run inside the pass that draws the pages, at
the Surface's place: over what comes before it in the file, under what
comes after. No pass of its own, and no copy.

gogo sets the viewport to the Surface's rectangle and the scissor to the
part of it that shows. So the code draws as if the Surface were its
whole screen (clip space -1 to 1 is the Surface), and does nothing for a
page that slides in or a box that clips the Surface: the drawing moves
and is cut with it.

A page of a TurboDot program makes its pipeline in `Page::before_draw`,
for the format the pass has (`host.ui.target_format()`), and its calls
in `Page::draw_surface_gpu`:

```rust
fn draw_surface_gpu(&self, _app: &AppState, _surface: GpuSurface, target: &mut turbodot::SurfaceTarget<'_, '_>, place: &SurfacePlace) {
    let Some((made_for, pipeline)) = &self.pipeline else { return };
    if *made_for != (place.target_format, place.depth_format) {
        return;
    }
    let pass: &mut wgpu::RenderPass<'_> = target.pass();
    pass.set_pipeline(pipeline);
    pass.draw(0..3, 0..1);
}
```

gogo repaints only the parts of the window that changed, and cannot see
what your code draws. So the page says whether its drawing changed, in a
trait the build writes for this file, with one function for each `Surface
draw=gpu`:

```rust
impl SurfaceChanges<AppState> for ShopPage {
    fn has_model_changed(&mut self, _app: &AppState) -> bool {
        false
    }
}
```

The shop's model is the same in every frame. A world with a camera keeps
what it drew last, and compares:

```rust
impl SurfaceChanges<AppState> for WorldPage {
    fn has_world_changed(&mut self, app: &AppState) -> bool {
        let now: (f32, f32) = (app.yaw_rad, app.pitch_rad);
        std::mem::replace(&mut self.drawn, now) != now
    }
}
```

A page that leaves this out does not build, and the compiler names the
Surfaces it does not speak of. Return `true` when in doubt: that costs
time, a wrong `false` leaves an old picture on the screen. gogo sees by
itself that a Surface came into view, moved or has another size. And
after a `false` your code may still be called, where a label over the
world changed: draw the same again.

The page asks for the pass (`target.pass()`) once it knows it has
something to draw. A page that returns without it costs nothing.

The page keeps the pipeline with the formats of the pass it was made
for, and draws nothing in a pass that has others: a window and a picture
of the program (`Gpu::draw_program`) may differ, and `before_draw` makes
the pipeline again for the pass at hand.
(`examples/notes/src/paper_page.rs` is a whole page of this kind, drawn
and read back pixel by pixel in that example's tests.) A host with its
own frame loop calls `UiRenderer::render_with` in place of `render` and
makes the calls in the closure it hands over.

`place` says the rectangle and the part that shows in device pixels, the
pixels per epx and the target's format. After the calls gogo sets its
own state again, so the code leaves the pass in any state.

The Surface turns, fades and darkens as any box: `rotate=`, a
`page_transition` that turns its page, `opacity=`, `brightness=`. Your
code draws as it does at rest. In a frame where the Surface is turned,
faded or darkened, gogo has the code draw into a texture of the
Surface's size and shows that: one more pass in such a frame, none at
rest. The texture and that pass are made when the code asks for the
pass, so a Surface whose code has nothing to draw costs neither. What
your code writes as alpha is how see-through the picture is.

### A 3D world needs a depth buffer: `depth=true`

Without one, the triangle drawn last covers the ones drawn before it,
also the ones in front of it. Say `depth=true` on the Surface:

```gogo
View game {
    Layers width=fill, height=fill {
        Surface world draw=gpu, depth=true, width=fill, height=fill
        Label score text="0", font_size=24, halign=right, valign=top
    }
}
```

Now the pass has a depth buffer, and the code's pipeline tests against
it. The depth is 1.0, the far end, when the code is called, so a
pipeline that keeps what is `Less` is the one to make:

```rust
depth_stencil: host.ui.depth_format().map(|format| wgpu::DepthStencilState {
    format,
    depth_write_enabled: Some(true),
    depth_compare: Some(wgpu::CompareFunction::Less),
    stencil: wgpu::StencilState::default(),
    bias: wgpu::DepthBiasState::default(),
}),
```

(`examples/world` is the whole of it: a cube that spins under a label
and a button, read back pixel by pixel in its tests.)

Three things to know:

- **gogo's own drawing takes no part.** The label is drawn over the
  world, however near the code drew. Nothing of the page is ever hidden
  by the world's depth.
- **One such Surface gives every frame of the program a depth buffer**;
  a program with none never makes one. On a phone it costs memory (about
  10 MB at 1080 x 2400) and nearly no time. That is why the word cannot
  be in a `when` (G7018).
- **With a depth buffer in the pass, every pipeline you draw with in a
  `draw=gpu` Surface names its format**, also in a Surface without
  `depth=true`: `host.ui.depth_format()` in `before_draw`,
  `place.depth_format` at the draw call. The GPU refuses a pipeline with
  no depth format there. A Surface without `depth=true` leaves depth
  alone: no depth write, compare `Always`.

A host with its own frame loop does two things when the build's
`ui::HAS_DEPTH_SURFACE` is true: it hands `UiRenderer::new` the depth
buffer's format, and gives its pass a depth buffer of that format,
cleared to 1.0. TurboDot does both by itself.

No stencil, and no smoothing of edges for the whole pass (MSAA): a
world that needs them draws into a texture of its own and shows it with
`draw=picture`. That is also the way to draw a world at a lower
resolution than the UI.

---

## How do I open a menu beside a button?

Write a `Popup` inside the node that opens it, and show it while
that Check is checked:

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

- The Popup is drawn above the whole page and is as big as what it
  holds. `side=top, align=end` puts it above the Check with their right
  edges in line; gogo moves it back inside the page when it would reach
  past an edge.
- A tap on the Check opens it, a second tap closes it: `when selected`
  ties the two, and no code runs.
- Back closes it before it leaves the page. In a TurboDot program that
  needs no code either.
- A line of the menu is a Button of the page like any other: its
  handler is the page's. To close the menu after a pick, the handler
  unchecks the Check:

```rust
Handler::About => {
    host.ui.set_checked(NAMES.more, false);
    host.with_page::<ToastPage>(|toast, host| toast.say(host, "Notes, a TurboDot example"));
}
```

A dialog is something else: any page can open it and it blocks what is
under it. That is a page (`PageKind::Overlay`), opened with
`host.nav.go`.

(`examples/notes` has this menu on its first page, under "More".)

## How do I let a person pick one of many?

Two to four that fit in a row: a `choice` of `Radio`s, all in view. More,
or where the room is short: a `DropDown`, which shows the one picked and
opens the rest.

```gogo
View page {
    Column spacing=8, width=fill, height=fill {
        DropDown textSize value=normal, halign=left, on:change=TextSizePicked {
            Radio small text="Small letters"
            Radio normal text="Normal letters"
            Radio large text="Large letters"
        }
        Document sample width=fill, height=fill,
            text=rich"Pick a size: **these words** follow."
    }
}
```

```rust
                Handler::TextSizePicked(size) => {
                    let letters: Epx = match size {
                        TextSize::Small => Epx(13.0),
                        TextSize::Normal => Epx(16.0),
                        TextSize::Large => Epx(20.0),
                    };
                    host.ui.runtime.set_prop(NAMES.sample, prop::FONT_SIZE, letters);
                }
```

- Code picks one with
  `host.ui.runtime.pick(NAMES.text_size, TextSize::Large)`, which reports
  nothing.
- Going from one to the other is one word in the file: `DropDown` in place
  of `choice`. The handler and the enum stay.
- Rows your code knows (printers, files) are a `repeat` of `Radio`s, each
  with `selected=$item.is_picked` and its own `on:activate=`: the handler
  gets the row.

The tour's text page (`examples/tour/ui/text_page.gogo`) has this one.

## How do I open a menu with a right click?

Write a `Menu` inside what it is about. Each kind of row has its own, in
its template:

```gogo
View page {
    Tree files width=240, height=fill {
        template TreeItem for_type=folder, $title="" {
            Label text=$title, height=24
            Menu {
                MenuItem text="New file", on:activate=NewFile
            }
        }
        template TreeItem for_type=file, $title="" {
            Label text=$title, height=24
            Menu {
                MenuItem text="Rename", keys=F2, on:activate=RenameFile
                MenuItem text="Copy path", on:activate=CopyPath
            }
        }
        empty { Label text="No files" }
        repeat rows by $item.path {
            TreeItem type=$item.type, leaf=$item.is_file, title=$item.title
        }
    }
}
```

The handler gets the key of the row that was clicked, whichever is
picked:

```rust
                Handler::CopyPath(ItemKey::Str(path)) => host.platform.copy_text(&path),
```

- `keys=` shows at the right of the words, and works on the picked row
  without the menu: F2 renames it.
- An item that only some rows have reads a field of the row:
  `visibility=$can_rename`, with `gone` or `visible` in the item.
- Two kinds of row with the same menu: make the Menu a widget's body, and
  place the widget in both templates.
- Items your code knows: a `repeat` of `MenuItem`s in the Menu, filled
  when the Menu's `on:open=` is heard.
- The row has a line around it while its menu is open. For a look of your
  own, write `when menu_opened background=#2C2F38` on the `TreeItem`.
- A finger held still on the row, the keyboard's menu key and Shift+F10
  open it too, with no word in the file.

A button opens a menu too: see the next answer. The tour's tree page (`examples/tour/ui/tree_page.gogo`) has a row's menu.

## How do I open a menu from a button?

Write the `Menu` in the Button, and open it where the press is heard:

```gogo
View page {
    Button sort text="Sort", on:activate=SortPressed {
        Menu {
            repeat orders by $item.name {
                MenuItem text=$item.name, selected=$item.is_picked, on:activate=SortPicked
            }
        }
    }
}
```

`Handler::SortPressed` fills the rows (`host.ui.set_items(NAMES.orders, …)`)
and calls `host.ui.open_menu(NAMES.sort)`. `Handler::SortPicked` gets the
picked row's key.

- It opens under the button, or over it where the page ends. A press beside
  it or on the button closes it, Escape too.
- `selected=` puts a check mark before the words. To pick one of a few, with
  the pick on the closed box, use a `DropDown`: it needs no code.

## How do I keep a title bar or a tab bar in reach while pages open?

`host.nav.go(SettingsPage)` opens Settings over the whole window: it covers
your tabs, and the window's buttons with them. Write `open_pages_inside=true`
on the `ChildPage` box beside the bar, and the pages opened from inside that
box open in it:

```gogo
Column width=fill, height=fill {
    Tabs tabs width=fill, height=hug, on:change=TabPicked, on:reselect=TabReselected {
        layout Row spacing=2 {
            Tab all padding=8 { Label text="All notes" }
            repeat notes by $item.id {
                Tab note padding=8 { Label text=$item.title }
            }
        }
    }
    ChildPage content width=fill, height=fill, open_pages_inside=true
}
```

The pages themselves stay as they are: the same `nav.go` covers the window
where no box says the word, on a phone for example. `on:show` and `on:hide`
play in the box, and `nav.back()`, Esc and a phone's back go to the page under
it.

- **Each tab keeps its own opened pages.** Pick another tab, come back, and
  Settings is there as you left it. The page under it is asleep, as the page of
  a hidden tab is.
- **A press on the picked tab goes back to its first page**, as on a phone:

  ```rust
                // A press on the picked tab: back to the tab's first page,
                // from the pages opened over it.
                Handler::TabReselected(_) => host.nav.back_to_first(NAMES.content),
  ```

  Not in `on:activate=`: that one hears the press that picks a tab too, which
  leaves the tab as it was.
- **A button on the bar itself** opens a page under the bar with
  `host.nav.open_inside(NAMES.content, SettingsPage)`. The bar's page is not in
  the box, so its `nav.go` covers the window.
- **A question over everything** is a page with `KIND` `PageKind::Overlay`: it
  covers the bar too.
- **In a test** `program.child_page(NAMES.content)` is the page on top in the
  box, and `program.page()` is still the page with the bar.

The tour's tabs page (`examples/tour/ui/tabs_page.gogo`) keeps its strip this
way, and Storvald its title bar.

## How do I draw the window's title bar myself?

Put what you want at the top of the window in a `TitleBar`: a title, tabs, a
search field, and the window's buttons at its end, a `WindowButton` each. Its
free room, where nothing takes a press, then moves the window as a title bar
does, and each button does what its `action=` says. The page writes no code
for it.

```gogo
style WindowControl width=46, height=fill, background=#00000000, corner_radius=0 {
    when hovered background=#FFFFFF1A
    when held background=#FFFFFF33
}

View mainPage background=#17181C {
    Column width=fill, height=fill {
        TitleBar titleBar width=fill, height=36, show_under_system_title_bar_macos_linux=true {
            Label text="My game", padding_left=12, valign=center
            gap fill
            WindowButton minimize .WindowControl, action=minimize, text="–"
            WindowButton maximize .WindowControl, action=maximize {
                Label sign text="□", halign=center, valign=center
                when maximized sign.text="❐"
            }
            WindowButton closeWindow .WindowControl, action=close, text="×"
        }
        Panel content width=fill, height=fill
    }
}
```

(No program of the docs has this page: every page of the tour would need the
bar. Storvald's, named below, is built and tested.)

- **On Windows** the window is made with no title bar of the system's. Windows
  still does what it does with one: a drag moves the window and snaps it, a
  double click makes it as large as its screen, a right click opens its menu,
  its upper edge resizes it, and Windows 11 shows its choice of places (Snap
  Layouts) over the button that maximizes.
- **On macOS and Linux** the window keeps the system's title bar, and the
  `WindowButton`s are gone, so there is one set of buttons.
  `show_under_system_title_bar_macos_linux=` says whether your row shows
  there: `true` for a row with tabs or tools, `false` for one that holds a
  title and buttons alone, as a dialog's.

  | | Windows | macOS and Linux, `true` | macOS and Linux, `false` |
  |---|---|---|---|
  | The system's title bar | none | drawn | drawn |
  | Your `TitleBar` | the window's title bar | a row under the system's | takes no room |
  | Your `WindowButton`s | shown | gone | gone |
- **Another sign on the middle button** while the window is as large as its
  screen: a `when maximized` line in that button's block, as above.
- **Code before a button's action**: write `on:activate=` on the button. Its
  handler runs first, and `event.prevent_default()` in it keeps the window as
  it is.

  ```rust partial
            // The press is no update: forget that one was asked for.
            Handler::WindowClosed => self.is_update_asked = false,
  ```

  `action=close` asks every page first (`Page::may_close`), as the system's
  own close button does: a page that says no there needs no handler here.
- **Leave some room free**, also when tabs fill the row (`gap 48`), or there is
  nothing left to move the window by.
- **Open pages under the bar**: `ChildPage content open_pages_inside=true` in
  place of the `Panel`, above. A page over the whole window has no window
  buttons. The strip where the bar was still moves the window, but for what the
  page has there to press.
- **In a test**, `program.title_bar_part_at(at)` says what a press there does
  to the window.

Storvald's own window is made this way
(`crates/storvald/ui/shell_page.gogo`, `src/shell_page.rs`).

## How do I open a second window?

A page asks for it: `host.nav.show_window(name, options, make)`. The window
gets a page of its own, and the pages of both windows are in the one program.

```rust
    /// The palette's window: its name, the same at every start.
    pub const PALETTE_WINDOW: WindowName = WindowName::new("palette");
```

```rust
                windows_page::Handler::PaletteOpened => {
                    let options: WindowOptions = WindowOptions { title: "Palette".to_string(), size: SizeEpx::new(320.0, 200.0), stays_over: StaysOver::Opener, remembers_place: true, held_at: None };
                    // Opens the window with a new page, or brings the open one to the front.
                    host.nav.show_window(PALETTE_WINDOW, options, PalettePage::default);
                }
```

The window's page draws its title bar as the recipe above does:

```gogo
View palettePage background=#17181C {
    Column width=fill, height=fill {
        TitleBar bar width=fill, height=hug, background=#2C2F38, show_under_system_title_bar_macos_linux=false {
            Label barTitle text="Palette", width=fill, padding=8, padding_left=12, valign=center
            WindowButton closeWindow action=close, text="×"
        }
        Row spacing=8, padding=16 {
            Button red text="Red", on:activate=RedPicked
            Button green text="Green", on:activate=GreenPicked
        }
    }
}
```

Its code reaches the first window's page as it reaches any page:

```rust
            // The pages of every window are in the one program.
            host.with_page(|_: &mut WindowsPage, host| host.ui.set_text(windows_page::NAMES.picked, color));
```

- **A name, no handle.** A second `show_window` with the name of an open
  window brings that window to the front and makes no page. The window's
  place on the screen is kept under its name (`remembers_place: true`), so
  the name stays the same at every start.
- **A page's calls mean its own window.** `host.nav.go` and `host.nav.back`
  in it leave the other window's pages alone, `host.device.screen()` is its
  own window's, and `host.platform.close_window()` closes it. Back or Esc on a
  window's first page closes that window. Any page closes it by its name:
  `host.nav.close_window(&PALETTE_WINDOW)`.
- **`StaysOver::Opener`** keeps the window over the window that opened it, and
  it is minimized and closed with that one. On Windows only: on macOS and
  Linux it opens as any other window, as with `StaysOver::Nothing`.
- **Closing the first window** ends the program, and its other windows with
  it.
- **Where one window alone can show** (a phone, a PC whose graphics card
  TurboDot cannot use, a program shown inside another), the page opens over
  the page that asked, as `host.nav.go` opens one, and closing "its window" is
  a step back from it.
- **A window that rests is not drawn again** while the other one draws.
- **In a test** with no window, `program.take_windows_ask()` gives
  `WindowsAsk::Open { id, .. }`, and `program.in_window(id, |program| …)` runs
  a frame (`frame_window_pages`), a tap or a read in that window.

The tour's "Windows" page is this recipe (`examples/tour/ui/windows_page.gogo`,
`palette_page.gogo`).

## How do I show another program inside mine?

Any TurboDot program runs in a box of your page, with no change to its code. It
stays a process of its own: a crash there leaves your program running.

```gogo
Surface app draw=picture, width=fill, height=fill, interactive=true, mouse_buttons=any,
    on:pointer=App, on:hover=App, on:wheel=App, on:key=App
```

Keep a `GuestBox` in the page, `app: GuestBox::new(NAMES.app)`
(`turbodot::inside`), and call it in three places:

```rust
        fn show(&mut self, host: &mut Host<AppState>) {
            if let Err(why) = self.app.start(Command::new(&self.file), host.waker()) {
                host.ui.set_text(NAMES.news, &why);
            }
        }
```

```rust
                Handler::App => self.app.handle(event.kind),
```

```rust
        fn before_draw(&mut self, host: &mut Host<'_, AppState>, gpu: &mut PageGpu<'_>) {
            self.app.before_draw(host, gpu);
        }
```

- **Where it is**: `self.app.guest()` has `place()`: `Starting`, `Inside`,
  `InOwnWindow`, `Waiting`, `Ended`.
- **Move it into a window of its own**: `detach()`. `attach()` brings it back. It
  goes on as it is.
- **It ends with your page.** It has three seconds to save. To let it ask
  "Save?" first, call `close()` and wait for `Ended`.
- **To start it again after `stop()`**, wait for the `GuestEnd` that returns:
  `has_saved()` before the next one reads what this one saved, `is_over()` before a
  build writes over its file, or Windows refuses.
- **A tool may start it** (`cargo run`), and start it again later: the box keeps
  the last picture meanwhile (`Waiting`). WARNING: such a tool must end when its
  standard input does (`Stdio::piped()`), or it stays when your program crashes.
- **Show a phone's screen**: `set_guest_size` gives it a size of its own, and the
  box shows it as large as fits.
- A screen reader does not read what is in the box.

(`examples/inside` is a whole program: a list of two programs, and the one you
pick runs beside it.)

## How do I turn a camera with the mouse (hide the cursor, like a game)?

Say `capture_mouse=true` on the `Surface` that shows the world:

```gogo
View game {
    Layers width=fill, height=fill {
        Surface world draw=gpu, depth=true, width=fill, height=fill,
            interactive=true, on:pointer=turn, on:hover=turn, on:wheel=zoom,
            capture_mouse=true
        Label score text="0", font_size=24, halign=right, valign=top
    }
}
```

While the word is in effect the cursor is hidden and held, and
everything the mouse does goes to that Surface, with no search for the
node under it:

| The mouse | Goes to | As |
|---|---|---|
| moves, no button down | `on:hover=` | `Over`, with the move in `mouse_counts` |
| moves, a button down | `on:pointer=` | `Move`, with the move in `mouse_counts` |
| a button goes down or lifts | `on:pointer=` | `Down`, `Up`; `Move` for a second button |
| the wheel turns | `on:wheel=` | the notches |

`mouse_counts` are the mouse's own counts, before the system speeds a
cursor up: multiply them by your own sensitivity. The sample's `step`,
a free pointer's move in epx, is zero meanwhile. Every move the mouse
reports is one event; none is summed.

```rust
Handler::Turn => match event.kind {
    EventKind::Hover(HoverPhase::Over, sample) | EventKind::Pointer(Phase::Move, sample) => {
        // A captured mouse moves in its own counts, a free
        // pointer in epx: the other of the two is zero.
        host.app.yaw_rad += (sample.mouse_counts.0 + sample.step.x / DRAG_EPX_PER_COUNT) * TURN_RAD_PER_COUNT;
        host.app.pitch_rad += (sample.mouse_counts.1 + sample.step.y / DRAG_EPX_PER_COUNT) * TURN_RAD_PER_COUNT;
    }
    _ => {}
},
```

Most programs do not start captured. The code writes the word when play
starts and when it stops:

```rust
host.ui.set_capture_mouse(NAMES.world, true);
```

(`examples/world` is the whole of it: "Look around" captures the mouse,
Esc opens a pause page.)

Three things to know:

- **The word is in effect only while its page is the top page and the
  window has the keyboard.** Open a pause menu over the world and the
  user has their cursor for its buttons, with nothing done in your
  code; leave it, and the world has the mouse again. The same when the
  user goes to another window and comes back.
- **With no cursor the user can press no button of the page.** Give
  them a key: Esc is the back request (`Page::back`), and the page
  answers it by opening its pause page or by writing the word false.
- **One Surface of a page at a time.** When two say true, the first in
  the file has the mouse.

A host with its own window also shows the cursor's shape: it reads
`Program::mouse_cursor()` after each move of the mouse and each frame,
and shows the system's hand for `MouseCursor::Hand` (the mouse is over a
link's words, a `Tab`, a `Button`, a `Radio` or a `DropDown`), its text
cursor for `MouseCursor::Text` (over the words of an `Input` or a `Document`,
which a drag selects), its two resize cursors for `MouseCursor::ResizeColumn` and
`MouseCursor::ResizeRow` (over a `Splitter`), and its arrow for
`MouseCursor::Arrow`.

A host with its own window reads `Program::is_mouse_captured()` after
each frame: on true it hides and holds the cursor and hands the device's
own moves to `Program::captured_mouse_moved`; it tells the program when
its window gains or loses the keyboard (`set_window_focused`). TurboDot's
own window does all of it.

## How do I show text in a font the user picks?

A font a page's file names (`theme { font = ".." }`, `font=`) is built
into the program. A font that is in no file, such as one the user picks
from a list, is added by the page's code through `host.fonts`, under a
key of your choice. `add_face` hands back that key as a `FontKey`, and
a node shows its text in the font once the key is written on it:

```rust
Handler::PickFont => {
    if let Some(key) = host.fonts.add_face("picked://daniel", DANIEL_TTF) {
        host.ui.set_font(NAMES.caption, &key);
    }
}
```

The text shows in the new font in the frame of the tap.

- **Add a font when it is first needed.** `add_face` parses the file
  then; 28 files at start took about a second on a phone. A key that
  already names a face keeps it. `host.fonts.face_key(key)` asks first
  and answers the `FontKey` when the face is there, so a second pick of
  the same font reads no file.
- **The bytes are not copied.** `add_face` takes bytes compiled into
  the program (`include_bytes!`, as above) or a `Vec<u8>` (a file read
  at run time), and keeps them as they are.
- **The fonts are the program's.** A face one page adds, every page can
  name, and it stays until the program ends.
- **Arrows and signs** (→ ✓ ★) need no font of yours on a PC: TurboDot
  takes the ones your fonts lack from the system's.
- **The device's own fonts** come in two steps:
  `host.fonts.load_system_fonts()` reads them once (hundreds of
  milliseconds on a phone: call it when the list first opens),
  `host.fonts.system_families()` gives their names, and
  `host.fonts.add_system_face(key, family)` puts one under a key.
- **`set_font` takes a `FontKey`, never a text.** Only `host.fonts`
  hands one out, and only for a face it has, so a mistyped key does
  not reach a node: `add_face` and `face_key` answer `None`, and your
  code says what happens then.
- **Bold and italic:** `key.styled(true, false)` is the same face in
  bold; `(false, true)` italic. A variable font file brings its own
  bold, and the text is laid out in it. For any other file the engine
  thickens and skews the regular letters, so any font takes it.
- **Back to the file's font:** `host.ui.clear_font(node)`.
- **A row's font from its item** (`Label text=$item.name, font=$item.font`
  in a `repeat`): hand the field `ItemValue::Font(Some(key))`, or
  `ItemValue::Font(None)` for the font the row's file says. Text in a
  `font=` field is refused by `set_items`.

---

## How do I make a tab's words bold when it is picked?

(Two buttons stand for tabs here. A real strip of tabs is a `Tabs`:
"How do I show tabs?". The rule below holds for a `Tab` too.)

Write `font_weight=bold` under a `when` of the tab, or of its style:

```gogo
style Tab font="res://assets/Sora.ttf", padding=8 {
    when selected font_weight=bold
}

View tabsPage {
    Row tabs valign=top, halign=left, spacing=4 {
        Button files .Tab text="Files", toggle=true
        Button notes .Tab text="Notes", toggle=true
    }
}
```

The picked tab's words turn bold, and no tab moves.

- **Each tab keeps the room of its bold words.** A bold font has wider
  letters. A tab sized by the words it shows now would grow when
  picked and push the tabs after it. So a box whose `when` writes
  `font_weight=` or `italic=` is always as wide as its words in bold, picked
  or not, in a family of fonts too. You write no word for it.
- **No word changes line, and a link pushes no word.** The same rule
  holds inside a text. A wrapped Label that turns bold ends each line
  where its bold words end it, in both looks. A link in a sentence
  (`Run docs { when hovered { font_weight=bold } }`) keeps each word the room
  of its bold letters, so the words after it stay put under the mouse.
- **Where the bold comes from.** A family
  (`$body = font_family { regular = "…", bold = "…" }`, `font=$body`)
  has a file for it: the letters a type designer drew. With one file
  in `font=`: a variable font file (Sora, Inter, Roboto Flex) holds
  every weight, so its bold is its own too. Any other file has one
  weight, and gogo draws its bold: the regular letters, thicker. Drawn
  bold takes the room of the regular words, so nothing is kept.
- **Any box that shows text takes `font_weight=` and `italic=`**: a Label, a
  Button, an Input, a Check, a Radio, a Toggle. The words are the box's
  own: a Label inside a bold Button writes its own.
- **From code**: `host.ui.runtime.set_prop(NAMES.files, prop::FONT_WEIGHT, gogo_ui::FontWeight::BOLD)`. No
  room is kept for a bold code writes: the box grows, as it does when
  its text changes.
- **A bold word inside a sentence** is `**word**` in a rich text: the
  next recipe.

---

## How do I put a bold word or a link in a sentence?

Write the Label's text as a **sentence**: `rich` before its string. The
words wrap as one text, and Markdown's marks give words their looks:

```gogo
style Link font_color=#8AB4F8, underline=true

View helpPage {
    Label helpBody wrap=true, width=fill, text=rich"""
            Add a note with the **first button**.
            Pick a language in the [settings](settings).
            Read the [guide](guide) on the web.
        """ {
        Run settings .Link, on:activate=openSettings
        Run guide .Link, url="https://example.com/guide", on:activate=openGuide
    }
}
```

- `**words**` is bold, `*words*` italic.
- `[words](settings)` gives the words the look of the Label's `Run`
  named `settings`. A `Run` takes no room: it holds a look, the
  `hovered` and `held` states, a press and an address.
- `on:activate=openSettings` runs a handler when the words are tapped
  or clicked:

```rust
// A tap on the words "settings" in the sentence.
Handler::OpenSettings => host.nav.go(SettingsPage),
```

- `url="https://…"` opens the address in the system's browser, with no
  code; `mailto:` opens the mail program. No other address opens by
  itself. A handler on the same `Run` runs first, and can keep it closed
  with `event.prevent_default()`.
- The sentence is translated as one text, marks and all, so a language
  with another word order keeps the link on the right words.

The help page of the tour (`examples/tour/ui/help_page.gogo`) is this
recipe. REFERENCE.md, "Rich text in a `.gogo` file", has every mark,
pictures between the words, and values (`{$file_name}`).

---

## How do I show Markdown on a Label?

A text your code has at run time (a note, a short reply, a quote) is
Markdown: `set_markdown` shows it on any Label, its stars and hashes
read as marks.

```gogo
View textPage {
    Label quoted wrap=true, width=fill,
        text="Select words in the text, then quote them."
}
```

The tour's text page quotes what the reader selected:

```rust
host.ui.set_markdown(NAMES.quoted, &self.quote);
```

- The file's `text=` shows until code writes.
- **Each part takes the Label's text theme's look** (next recipe), or
  gogo's, made from the Label's own size and color.
- **Markdown code writes runs nothing.** Its links open their addresses;
  `[words](name)` never reaches a `Run`, and `{$name}` shows as written.
  A reply from a server cannot press your buttons.
- `set_text` after it shows plain text again.
- A long text belongs on a `Document` (below): a Label lays its whole
  text out at once.

---

## How do I give Markdown my app's look?

A **text theme** gives each part of a rich text its look, once for the
whole page: headings, code, links, quotes, and on a Document its blocks
of code, rules, lists, pictures and tables. The dark variant of the
theme can pick its own:

```gogo
$accent = #2060FF
$tint = #EEF0F4

// Every part of a Markdown text, in the page's colors.
text_theme Reader spacing=12 {
    h1 font_size=28, font_color=$accent
    // Letters all one width: code's columns line up.
    code font="res://assets/Roboto Mono Regular.ttf"
    h2 font_size=20
    link font_color=$accent
    quote italic=true
    code_block background=$tint, corner_radius=6, padding=10
    quote_bar color=$accent, width=4
    rule color=border, height=2
    list indent=28, bullet="–"
    picture max_width=320, corner_radius=8, halign=center
    table border_color=border, header_background=$tint, padding=6
}

// The dark look's own: warm headings, quotes upright.
text_theme Night .Reader {
    h1 font_color=#FFD27A
    h2 font_color=#FFD27A
    quote italic=false
}

theme {
    text_theme = Reader
}

theme dark {
    $accent = #8AB4F8
    $tint = #2C2F38
    text_theme = Night
}

View textPage background=surface {
    Column width=fill, height=fill {
        Toggle darkLook on:change=darkChanged
        Document sample width=fill, height=fill, font_color=text, text=rich"""
                # A day at the lake
                > Bring a warm coat.

                - [The map](https://example.com/map)
                - The boat leaves at `9:15`

                | Day      | Weather |
                |----------|---------|
                | Saturday | Sun     |
            """
    }
}
```

- **A part it writes nothing for keeps gogo's look**, made from the
  text's own size and color: a heading 1 twice the size and bold.
- **A task is a `Check`** in its line (`- [ ] to do`, `- [x] done`), 0.8
  of the text's size unless `task size=14` says otherwise. It wears the
  page's `theme { Check … }` look, as every Check does; `task
  .TaskCheck` gives a text theme's tasks a style of their own. A copy
  gives "☐" or "☑".
- **`code font=` names a font whose letters are all one width**, so a
  table or a drawing in a block of code lines up. The build puts the
  file into the program. The tour uses Roboto Mono (SIL Open Font
  License 1.1: ship its `OFL.txt` with it).
- **`.Reader`** after the name starts from Reader's words; the nearer block's
  word wins.
- **The nearest pick wins**: the page's `theme { text_theme = … }`, a
  box's `theme text_theme=…` line, a Label's or a Document's own
  `text_theme=`.
- `surface`, `text` and `border` are gogo's colors that turn with the
  `dark` variant; `$accent` turns because `theme dark` writes it again.

The whole program turns dark when the user flips the switch. Its
`on:change=darkChanged` hands the new side to `Handler::DarkChanged`:

```rust
// The switch's new side turns the whole program: every
// page's colors and text theme, and the pages opened later.
Handler::DarkChanged(is_dark) => host.nav.set_theme_variant(if is_dark { "dark" } else { "" }),
```

- **Every page turns at the next frame**, the ones alive and the ones
  opened later: its colors, and every text built again in Night's looks.
  `program.set_theme_variant("dark")` does the same at start, for a
  dark mode the app saved with its settings.
- **A page shows the program's variant** on a control of its own with
  `host.nav.theme_variant()`; the tour's page sets its switch in `show`,
  which runs at each open and when a page above it leaves:

```rust
// At each open, and when a page above it leaves: the switch shows
// the program's theme variant, which another page may have turned.
fn show(&mut self, host: &mut Host<AppState>) {
    host.ui.set_value(NAMES.dark_look, if host.nav.theme_variant() == "dark" { 1.0 } else { 0.0 });
}
```

- **A page that differs** (a dark photo viewer in a light app) picks its
  own with `host.ui.set_theme_variant("dark")`, and keeps it when the
  program's changes.

---

## How do I let a person pick the accent color?

Write `accent` in your files where the accent color goes, and give the
program another with `host.nav.set_accent(color)`. Every page shows it at the
next frame, the ones opened later too, and so do gogo's own switches, sliders
and marks.

In the tour's lab ("Transitions") the tiles, the links and the slider say
`$accent`, which is gogo's `accent` in the color the lab starts in
(`examples/tour/ui/lab_look.gogo`):

```gogo
theme {
    // The color the lab starts in. The person picks another on the accent
    // page, and all that says `accent` follows (`AccentPage` in
    // `src/transitions.rs`).
    accent = #1BA1E2
}
$accent = accent
```

A press on a square of its accent page picks that color
(`examples/tour/src/transitions.rs`):

```rust
// All that says `accent` in the pages' files has the color from
// the next frame on, in the pages behind this one too.
host.nav.set_accent(ACCENTS[at].1);
```

- **A paler accent follows too**: `alpha(accent, 0.3)` for a picked row, `alpha(accent, 0.8)`
  for a button under the mouse.
- **Save the pick with your app's settings**, and set it at start with
  `program.set_accent(color)`. `host.nav.accent()` says which one is set.
- **`None` goes back** to the color each file says.
- **Pick colors that words read on**: a button in the accent has white words, and
  a link in the accent stands on your background.
- **A page that differs** picks its own with `host.ui.set_accent(color)`, and
  keeps it when the program's changes.

---

## How do I show a long text or a file?

A **Document** shows a long text: a help page, a Markdown file, a log. It
lays out only the blocks near its view, so a file of megabytes shows its
first lines at the next frame. A help page stands on the Document's own
line, as Markdown:

```gogo
View helpPage {
    Document help width=fill, height=fill, padding=12, text=rich"""
            # Saving

            Your notes are saved as you type.

            - **Ctrl+S** saves a copy.
            - [The guide](https://example.com/guide) has the rest.
        """
}
```

A file, and a text that the program makes, come from code, which writes
over the text of the line. The tour's text page shows a Markdown file that
is built into the program:

```rust
/// A Markdown file with every part a text shows (`ui/text_sample.md`).
pub const SAMPLE: &str = include_str!("../ui/text_sample.md");
```

```rust
// The text shows from the page's first frame.
fn loaded(&mut self, host: &mut Host<AppState>) {
    host.ui.set_markdown(NAMES.sample, SAMPLE);
}
```

- **It scrolls itself**, with the wheel, a finger and its bar. Never put
  it in a `Scroll`.
- **A text of many pages** belongs in a `.md` file, as the tour's: an
  editor shows it as Markdown, and a translator gets one file a language.
- `set_text` shows plain text, a block a line: a log, a file of code. A long
  line goes on past the edge; `wrap=true` on the Document folds it.
- **A file with pictures beside it**: `set_markdown_in(NAMES.sample,
  &text, folder)` reads `![Our lake](lake.jpg)` from that folder.
- **A long file**: read it into blocks on the thread that reads it from
  the disk, and the window does not stop for it.
  `host.ui.text_reader(NAMES.sample)` gives the reader the thread takes,
  `reader.read_markdown(text)` reads there, and
  `host.ui.set_read_text(NAMES.sample, read)` shows it.
- Nodes written inside the Document (a title) stack above its text and
  scroll with it.
- `host.ui.source_of(NAMES.sample)` gives back the text code wrote.

---

## How do I show a reply as it arrives?

An AI's reply comes a few words at a time. `append_markdown` adds the
new words to the end of a Document: only the last block is laid out
again, however long the text above it.

The tour's text page plays a reply a word at a time. The button starts
it with an empty text:

```rust
// The reply starts empty and grows in `frame`.
Handler::StreamReply => {
    host.ui.set_markdown(NAMES.sample, "");
    self.reply_left = REPLY;
}
```

Each frame adds the next piece:

```rust
// Once a frame while the page is drawn: adds the reply's next
// piece, up to the next space, every `PIECE_SEC`.
fn frame(&mut self, host: &mut Host<AppState>, dt_sec: f32) {
    if self.reply_left.is_empty() {
        return;
    }
    self.until_piece_sec -= dt_sec;
    if self.until_piece_sec > 0.0 {
        return;
    }
    self.until_piece_sec = PIECE_SEC;
    let end: usize = self.reply_left.find(' ').map_or(self.reply_left.len(), |space| space + 1);
    let (piece, rest) = self.reply_left.split_at(end);
    host.ui.append_markdown(NAMES.sample, piece);
    self.reply_left = rest;
}
```

- **The reader's selection stays** while the reply grows.
- **A last line that changes**, such as a command that runs and then ended:
  `host.ui.replace_markdown_end(NAMES.sample, old.len(), new)` writes the
  text's last bytes anew. What the reader selected stays selected, in those
  bytes too: a time that counts in a line does not take the selection away.
- `needs_frames` keeps frames coming while the reply arrives; the page
  asks for none once it is whole.

---

## How do I let the reader select, copy and quote?

A Document lets the reader select its words, with nothing to write:

- **With the mouse**: a press and a drag. A double click selects a word,
  a triple click its block, a shift click moves the selection's end.
- **With a finger**: hold a word for half a second. Handles show at the
  ends of the selection, and the edit bar offers Copy and All.
- **On the keyboard**: Ctrl+A selects the whole text, Ctrl+C copies it.
  A copy gives the words as they show: no stars, no bullets, a tab
  between a table's cells.

Code reads the selection. `selected_source` gives it as written, marks
and all; `selected_words` gives the words a copy gives. The tour's text
page quotes it on a Label:

```rust
/// Shows the reader's selection on the quote Label as a Markdown
/// quote, with its marks: a bold word stays bold.
fn quote_selection(&mut self, host: &mut Host<AppState>) {
    let Some(source) = host.ui.selected_source(NAMES.sample) else {
        host.ui.set_text(NAMES.quoted, "Select words in the text first.");
        return;
    };
    self.quote.clear();
    for line in source.lines() {
        self.quote.push_str("> ");
        self.quote.push_str(line);
        self.quote.push('\n');
    }
    host.ui.set_markdown(NAMES.quoted, &self.quote);
}
```

- `selection_color=` on the Document paints the highlight.
- A Label's words cannot be selected yet: a text to select belongs on a
  Document.

---

## How do I let a person edit a file?

Write `editable=true` on the `Document` that shows it:

```gogo
View filePage {
    Document file width=fill, height=fill, padding=12, line_numbers=true,
        editable=true, scroll_past_end=true, on:edit=fileChanged,
        on:change=saveFile, text="lives = 3\nspeed = 12"
}
```

That is a code editor: carets, undo, lines that move with Alt and an arrow
(REFERENCE.md, "A text to type in", lists the keys). Code writes the file's
text once, and then reads and changes it beside the person:

```rust partial
// The text of the file, when it opens.
host.ui.set_text(NAMES.file, &text);
// Saving, at Ctrl+S and at `on:change=` (the keyboard left a text that
// changed): the text as it is now, and from here on it counts as saved.
std::fs::write(&path, host.ui.source_of(NAMES.file).unwrap_or_default())?;
host.ui.runtime.mark_saved(NAMES.file);
// `on:edit=`: a dot on the tab while something is not saved.
let is_unsaved: bool = host.ui.runtime.is_changed(NAMES.file);
```

- **Change the text with `edit_text`, not with `set_text`**, while someone
  may be typing: it is one step of undo, and the caret stays at its letter.
  `set_text` is another text: its undo is gone.
- **Your page's shortcuts come first.** A `Page::shortcut` that takes Ctrl+S
  gets it while the text has the keyboard.
- **Keep what is not saved** a moment after it was typed, in your program's own
  folder: a program that is ended by force loses nothing then. At the next
  start show the file as it was with `set_text`, and put the typing back with
  `edit_text`: Ctrl+Z still takes it out.
- Ctrl+Tab still goes to the next tab; Tab indents.
- **`caret_line_color=#FFFFFF0C`** marks the line the caret is on.
- **Long lines go on past the edge**, and the text scrolls sideways. `wrap=true`
  folds them. To let the person choose, turn it from code, and keep their pick:
  `host.ui.runtime.set_prop(NAMES.file, prop::WRAP, wraps)`.
- **`scroll_past_end=true`** lets the last line come up to the top of the
  view, as VS Code does. Leave it out for a log or a chat, whose newest
  words belong at the bottom.

## How do I show pictures and tables in Markdown?

Write them as Markdown writes them. The tour's sample
(`examples/tour/ui/text_sample.md`) ends with both:

```markdown
| Part | Its line in a text theme | Shown on |
|:---|:---:|---:|
| a heading | `h1` to `h6` | a Label, a Document |
| a block of code | `code_block` | a Document |

![Hills at dawn](res://ui/pictures/hills.png)
```

- **`res://…` is built into the program**: every `.md` file under the
  crate's folder puts the pictures it names into the build, so they
  show in the text's first frame.
- **A file's picture** (`lake.jpg`) is read from the folder
  `set_markdown_in` names. **A web picture** (`https://…`) is fetched by
  TurboDot on a thread (its `web_pictures` feature, on by default). Its
  words show until it lands; then the text shows the picture, and what
  the reader looks at stays still.
- A picture is never made bigger than its file; the text theme's
  `picture max_width=` and `max_height=` make it smaller.
- **A table on a Document is a grid**: `:---:` centers a column, `---:`
  puts it at the right. Its head row is bold. A copy gives a tab between
  cells, so a spreadsheet takes it pasted.
- `~~words~~` draws a line through the words.

---

## How do I handle a link in Markdown myself?

A link in Markdown to a web page opens in the browser, and one to a mail
(`mailto:`) in the mail program, with no code. TurboDot opens no other
address by itself. A link that should open a page of your program gets an
address of your own, `[settings](tour:settings)`, and the Document's
`on:run_activate=` handler opens it:

```gogo
View textPage {
    Document sample width=fill, height=fill, on:run_activate=linkPressed,
        text=rich"Pick a language in the [settings](tour:settings)."
}
```

```rust
// A link whose address names a page of the program opens
// it here. A web page's opens in the browser.
Handler::LinkPressed(link) => {
    if host.ui.link_url(NAMES.sample, link) == Some("tour:settings") {
        host.nav.go(SettingsPage);
    }
}
```

- The handler hears the link's id: its place among the text's links,
  from `LinkId(0)`. `link_url` reads its address.
- `event.prevent_default()` keeps TurboDot from opening a web page's or
  a mail's address. Without it the address opens after the handler.
- Any other address (`file:`, `tel:`, an app's own) opens nothing by
  itself: a Markdown file from elsewhere could name a program on the disk,
  and the OS would run it. A handler that knows the address is safe opens
  it with `host.platform.open_url(address)`.
- The same works on a Label that shows Markdown.
- A block of code can be one link: put it on the line that opens the block,
  `` ```diff [48 more lines](tour:changes) ``. The words show as the block's
  last line, and a press anywhere on the block goes to the handler. To unfold
  the block in its place, write the longer text and call
  `host.ui.runtime.keep_view_still(NAMES.sample)`: what the reader pressed stays
  where it is.

---

## How do I put a Copy button on a block of code?

Write a `template CodeBlock` in the Document that shows the text. It holds what
each block of code shows: `CodeLines` is where the code's lines go, and a
handler in it gets the block:

```gogo
View chatPage {
    Document reply width=fill, height=fill, padding=12, text=rich"""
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
}
```

```rust partial
Handler::CopyCode(code) => {
    host.platform.copy_text(&code.text);
    // The button that was pressed, in the boxes of that block.
    host.ui.set_text(NAMES.reply_code.at(code.row).copy, "Copied");
}
// `run_in_shell`: your program's own.
Handler::RunCode(code) => self.run_in_shell(&code.text),
```

- **`for_type=sh`** is for the blocks that open with three backticks and
  `sh`, `bash` or `zsh`. The template with no `for_type=` is for every other
  block of code.
- **The lines fold beside the buttons**: `CodeLines` has the room that they
  leave.
- **`NAMES.reply_code`** is the template with no `for_type=` of the Document
  `reply`, `NAMES.reply_sh_code` the one for `sh`.
- **Run only what the person pressed.** The text may come from elsewhere, and
  a command can delete files: show it, and let the person start it.

---

## How do I draw a block of code my own way, as a chart?

Leave `CodeLines` out of the template: the block then shows your boxes in place
of its lines. `on:change=` hands your code each block that comes into view, and
again when its text grows:

```gogo
View chatPage {
    Document reply width=fill, height=fill, padding=12, text=rich"""
            Seconds a build takes:

            ```chart
            before 21
            after 9
            ```
        """ {
        template CodeBlock for_type=chart, on:change=ChartChanged {
            Surface bars draw=commands, width=fill, height=120
        }
    }
}
```

```rust partial
// A line of the block is a name and a number: `before 21`.
Handler::ChartChanged(code) => self.draw_bars(host, NAMES.reply_chart_code.at(code.row).bars, &code.text),
```

- **The text stays readable** where nobody draws it: GitHub shows the lines.
- **Under the lines, not in their place**: a `Column` with `CodeLines` and your
  box. A box that starts with `visibility=gone` opens when a button's handler
  shows it, and its block gets as tall as it needs.
- **What your handler writes shows in the same frame.** A block keeps its boxes,
  so it is asked for once, not at each scroll.

---

## How do I show a colored dot or my own icon as a bullet?

Write a `template Bullet` for each sort of item in the Document that shows
the text, with any boxes in it:

```gogo
View chatPage {
    Document steps width=fill, height=fill, padding=12, text=rich"""
            - [worked] Build it
            - [failed] Run the tests
            - [running] Publish it
        """ {
        template Bullet for_type=running {
            Image 12x12, source="res://ring.svg", is_playing=true, halign=right, valign=center
        }
        template Bullet for_type=worked {
            Circle 8x8, color=#3FB950, halign=right, valign=center
        }
        template Bullet for_type=failed {
            Circle 8x8, color=#FF7B72, halign=right, valign=center
        }
    }
}
```

An item that starts with such a name in square brackets has those boxes where
its bullet would be: `- [worked] Run the tests`. The build makes a type of the
names, so the code that writes the text can't misspell one:

```rust partial
// "- [worked] Run the tests"
let step: String = format!("- {} {title}", if has_failed { Bullet::Failed } else { Bullet::Worked });
host.ui.append_markdown(NAMES.steps, &step);
```

- **`halign=right, valign=center`** puts a small box where a bullet stands.
- **Wider than a bullet**, as a small chart: write how wide it is on the
  template's line, `template Bullet for_type=running, width=72 { … }`, and the
  item's words start right of it.
- **A name that no template has shows as words**, and so does the whole text
  on GitHub: `[worked] Run the tests`, after a plain bullet.
- **One sort turns into another** when code writes the text again. For the last
  line of a long text, use `replace_markdown_end`.
- **A template with no `for_type=`** is every other bullet of the text.

---

## How do I let the reader tick a task?

A task in Markdown (`- [ ] buy milk`) shows as a `Check`. With no
handler it only shows what the text says: a tap on it does nothing.
Give the Label or the Document an `on:task_toggle=` handler, and a tap
on the Check or on the task's words ticks the task:

```gogo
View textPage {
    Document sample width=fill, height=fill, on:task_toggle=taskTicked, text=rich"""
            - [ ] Buy milk
            - [x] Call Anna
        """
}
```

```rust
// A tap on a task's Check: the text code wrote gets the
// task's new side, so it says what the reader sees.
Handler::TaskTicked(task) => {
    let mut text: String = host.ui.source_of(NAMES.sample).unwrap_or_default().to_string();
    if task.write_into(&mut text) {
        host.ui.set_markdown(NAMES.sample, &text);
    }
}
```

- **The tap flips the Check at once.** The handler hears a
  `TaskToggle`: `index`, the task's place among the text's tasks, from
  0; `is_done`, its new side; and `at`, the byte of its `[` in the
  Markdown code wrote.
- **`write_into` writes `[x]` or `[ ]` at that byte.** It writes nothing
  and returns false when the text holds no task's mark there: a text
  other than the one the reader tapped.
- **gogo never edits the text code wrote.** Code writes it again, so a
  copy and the next `set_markdown` say what the reader sees. An app that
  keeps its tasks elsewhere ticks them there instead, by `index`.
- The tap is the text's: the Check sends no `change` of its own.
- A test taps a task with `program.tap_task(NAMES.sample, 1, t)`;
  `task_check` finds the Check that shows a task.

---

## How do I pin something to a screen corner or edge?

Say *where* with `halign`/`valign`, push off the edge with margins — on a
free layer that is all it takes:

```gogo
Layers screen {
    Button fab halign=right, valign=bottom, margin=16, text="+"       // corner
    Panel banner valign=top, width=fill, margin_left=12, margin_right=12,
            margin_top=20 {                                           // edge, inset both sides
        Label text="pinned to the top edge", font_size=15
    }
    Column hud halign=left, valign=top, margin_left=30, margin_top=20 { ... }
}
```

Margins are **signed** — positive sits inside, negative hangs past the
edge — and they carve whatever box the axis already has: an inset of a
filled/default axis (the unnamed edge stays at the parent's edge), an
offset of the pinned edge under alignment, and a pin of a natural-size box
on a `hug` axis.

```gogo
// a bar whose bottom 30 epx (its labels) hang below the screen edge:
Layers bar width=fill, valign=bottom, height=80, margin_bottom=-30
// parked fully past the bottom (off-screen until a state lifts it):
Layers tray valign=bottom, height=50, margin_bottom=-90
// two per-edge keys with no alignment pin BOTH edges — the box spans:
Rectangle rule margin_left=20, margin_right=20
```

A per-edge key on the far edge of an aligned axis moves nothing, and the
build says nothing. On a centered axis one margin shifts the box by half
of it: the box is centered in the room the margins leave. Two margins
beside an exact size for that side (`margin_left` with `margin_right`
beside `width=200`, or the pair for the height) are a build error
(G1006). The `margin=N` shorthand writes all four sides, so beside an
exact size on a side with no alignment it is the same error: give that
side an alignment, or drop the size. For poses that *change* at runtime
(drawer open/closed), declare an `arrangement` (two recipes down); for
transient motion, animate `translate` (next recipe).

---

## How do I keep content out of the notch (safe area)?

Give the element `safe` margins or padding — `safe` is a length value that
reads the screen's inset for that edge. The host program writes the four
insets (in epx) whenever they change, on rotation for example:

```rust
    // The screen's insets in epx: left, top, right, bottom.
    host.rt.safe = EdgesEpx::new(0.0, 24.0, 0.0, 0.0);
    host.rt.dirty = true; // a plain field: say that the page must lay out again
```

In the file:

```gogo
Layers screen {
    Image photo width=fill, height=fill      // full-bleed: under the cutout
    Layers content margin=safe {             // carved clear of every inset
        Column menu halign=left, valign=top, margin_left=30, margin_top=20 { ... }
        Button back halign=left, valign=bottom, text="back"
    }
}
```

Opt-in, per edge: name only the edges the element actually reaches
(`margin=safe` / `padding=safe` are the all-four sugar — right for a
full-screen frame like this one; a docked panel names its edges, next
recipe). Design offsets compose structurally: the safe layer supplies the
cutout inset, `margin_top=20` stays the pure design value — no arithmetic,
no code-behind re-deriving offsets. Full-bleed layers (backdrops, canvases,
scrims) simply name no safe edges. See REFERENCE "Safe-area insets". For
lists that should scroll UNDER the cutout, the padding goes on the scroll
content — next recipe.

---

## How do I let a list scroll under the notch?

Put the `safe` padding on the scroll CONTENT, not around the Scroll.
Around it the insets frame the viewport, and scrolling rows cut off at the
safe line in mid-air — looks broken. On the content they pad the scrolling
block instead: at rest the first row sits clear of the cutout, and scrolled
rows glide under it and clip at the physical screen edge:

```gogo
// a left-docked sidebar: only left and top can ever meet a cutout
Scroll gallery allow=vertical, bars=never {
    Panel rows padding_left=safe, padding_top=safe, padding_bottom=20 {
        Column list spacing=0 { ... }
    }
}
```

Name only the edges the element actually REACHES: `safe` knows the
screen's insets, not where your panel sits, so a left-docked sidebar takes
left/top — naming the right would widen it with dead space on the far side
(user-caught, D73). Design values go on the remaining edges of the same
element (`padding_bottom=20` = scroll room after the last row). WHERE the
padding sits in the tree says WHETHER the inset scrolls.

---

## How do I make a fixed-width panel's plate reach under the cutout?

The safe-inset SPACER. A right-docked 320-wide panel whose smoke should
run to the physical screen edge is "320 + the right inset" — a sum the
language deliberately can't write. Say it structurally instead: an EMPTY
panel is exactly as wide as its padding, so a box with `padding_right=safe`
IS the inset — zero on every device without a side cutout. Give it the
same background and the two plates read as one:

```gogo
Row dock width=fill, valign=bottom, spacing=0 {
    Panel push width=fill                          // the star: docks the pair right
    Panel pane width=320, background=#222222EE { ... }
    Panel edge background=#222222EE, padding_right=safe   // the `+ inset` term
}
```

Content stays in the honest 320 box, the plate reaches the edge, and no
value was computed anywhere — the WPF star trick plus a box whose width
is the inset itself.

---

## How do I slide a panel off-screen?

Pick the leg that matches what "off-screen" means:

**It's hidden when off** (a gallery, a toast): declare the VISIBLE position in
layout, start `visibility=gone`, and let show/hide play transient motion — the
slide is a visual-only offset transform, so layout never moves and the
transform disarms itself at rest:

```gogo
anim appear duration_each=0.5, easing=cubic_out {
    panel.translate.x from=-60, to=0
    and panel.opacity from=0,   to=1
}
anim disappear duration_each=0.25, easing=cubic_out {
    panel.translate.x to=-60
    and panel.opacity to=0
}

Panel panel visibility=gone, halign=left, height=fill,
        on:show=play(appear), on:hide=play(disappear) { ... }
```

Flipping the visibility runs the pair (the hide plays first, then hides and
restores the base look). Played mid-flight, the opposite anim starts each
line from the current value unless the line names a `from=`: `disappear`
turns around where the panel is, `appear` jumps back to its `from=`.

**It stays off-screen as a standing pose** (a parked tile, a collapsed
drawer): that's an `arrangement`, not an anim — next recipe.

---

## How do I make a two-position panel (drawer, toolbar, parked tile)?

Declare the base pose in layout, declare the other pose as an `arrangement`
with a `when` block, and time the flip with a `transition`:

```gogo
arrangement expanded

transition duration=0.3, easing=cubic_out

when expanded {
    bar.margin_bottom = 0
    tile.margin_right = 0
}

Layers chrome {
    // base pose: the bar hangs 30 below the edge, the tile parks past the corner
    Layers bar width=fill, valign=bottom, height=80, margin_bottom=-30, background=panel { ... }
    Button tile 60x60, halign=right, valign=bottom,
            margin_right=-80, margin_bottom=200, text="fullscreen"
}
```

From code, `Runtime::go` tweens both nodes there with the matching rule,
and going back to `BASE` tweens home (going home mirrors the entering
rule). On a page compiled while the program runs, the arrangement is found
by its name:

```rust
    let expanded = ArrangementId::from_index(host.page.arrangements.iter().position(|a| host.page.str(*a) == "expanded").expect("arrangement expanded"));
    host.rt.go_id(expanded);
```

```rust
    host.rt.go_id(gogo_ui::BASE); // back to what the page declares
```

A build generates an `enum Arrangement` per page, and the calls are then
`rt.go(Arrangement::Expanded)` and `rt.go(Arrangement::Base)`. Or flip
straight from markup: `on:activate=go(expanded)`. The active pose holds
across rotation and hot reload — that's what makes an arrangement the right
home for a standing pose, where an anim's end value is only where the anim
happened to stop. `Runtime::arrangement_is` asks which pose is in force.

Scope rules to EXACT pairs and the other flips snap declaratively — a
switch whose option poses glide into each other while entering or leaving
Off seats instantly needs no code flag:

```gogo partial
transition option1 -> option2 duration=0.5, easing=cubic_out
transition option2 -> option1 duration=0.5, easing=cubic_out
// no rules touching base — those flips snap
```

Pose tweens run current seat -> new seat, so a mid-flight re-flip glides
from wherever the node visually is (WPF To-animation feel) — never a snap
back to the full offset. When one node needs its own pace inside the same
flip — a plate sliding slower than the tiles it backs, or a toast that must
snap to its seat while only its opacity fades — give THAT node an exact
pair rule; `duration=0` means "this node snaps":

```gogo partial
Rectangle plate 60x120 {
    transition option2 -> option1 duration=0.6, easing=cubic_out
    transition option1 -> option2 duration=0.4, easing=cubic_out
}
```

To place such a switch twice on one page, write it as a `widget` and move
its `arrangement` lines, its rules and its `when` blocks inside, beside
the body: each instance is then in an arrangement of its own, and code
sets one with `rt.go_in(&NAMES.<instance>, …)` (REFERENCE, "Arrangements
inside a widget"). Written as the page's arrangements, the two would flip
together.

The switch's `anim` blocks move inside too. Each instance then has its
own copy, and code plays one with `rt.play_in(&page, &NAMES.<instance>,
<Widget>Anim::<Name>, …)` (REFERENCE, "Playing").

---

## How do I slide a box my code moves (a floating bar, a tab underline)?

When the code picks the spot (above the tapped photo, under the picked
tab), there is no fixed pose to name. Give the properties their own
timing, then just write them:

```gogo
transition commandBar.{margin_left, margin_top, opacity} duration=0.4, easing=expo_in_out
transition underline.margin_left duration=0.4, easing=expo_in_out

View page {
    Layers area {
        Panel commandBar overlay=true, halign=left, valign=top, width=108, height=57,
                visibility=gone { … }
    }
    Rectangle underline halign=left, valign=bottom, width=53, height=3, color=accent
}
```

```rust partial
// Every write slides from where the box shows now; a write mid-slide
// turns around. `tab_x` and `y` are lengths (`Epx`).
rt.set_prop(NAMES.underline, prop::MARGIN_LEFT, tab_x);

// Show the bar floating in: land the start values at once, then write
// the end values.
rt.set_prop_instant(NAMES.command_bar, prop::MARGIN_TOP, y - Epx(28.0));
rt.set_prop_instant(NAMES.command_bar, prop::OPACITY, 0.0);
rt.set_visible(page, NAMES.command_bar, true);
rt.set_prop(NAMES.command_bar, prop::MARGIN_TOP, y);
rt.set_prop(NAMES.command_bar, prop::OPACITY, 1.0);
```

A re-layout (rotation, a new size) that re-seats the bar should use
`set_prop_instant` so it doesn't drift. Writes to a hidden box land at
once. `visibility` itself never slides — fade `opacity`.

---

## How do I lay a view out differently in landscape?

`when screen.<class>` blocks — a second pose axis the HOST drives, not a
button. The host program names the screen's size class and orientation
whenever the screen changes size (five fixed classes: portraitSmall /
portraitMedium / portraitLarge / landscapeSmall / lotsOfSpace):

```rust
        // Tell the page which `when screen.*` words hold.
        hosted.rt.set_screen(&hosted.page, Orientation::from_view(hosted.screen.size()), ScreenClass::from_view(hosted.screen.size()));
```

The page's matching block applies, instantly:

```gogo partial
when screen.landscapeSmall {
    optionsPane.halign = left     // docked at the left edge,
    optionsPane.width = 280       // 280 wide,
    optionsPane.margin_left = 60  // 60 in from that edge
    hint.opacity = 0.5
}
```

Pose keys are margins, `width`/`height`, `halign`/`valign` and any style
prop. A posed alignment replaces the declared alignment word and nothing
else: the declared margins and size stay unless the pose writes them too.
That's how a stretch-with-margins portrait panel becomes a docked
fixed-width landscape one. (An arrangement can re-anchor too: its flip
glides the box to the new seat.)

It composes with arrangements: a dialog holding its `expanded` pose on a
rotated screen keeps BOTH — a key both set goes to the block written later
in the file, each keeps the rest, and closing the pose lands back on the
landscape seat, not on the portrait base. No transition rules here: a
rotation is the OS snapping the window, and the pose snaps with it.

When the layout question is "is the screen SIDEWAYS?" — not "how much
room is there?" — key the ORIENTATION axis instead (the same
`set_screen` call names it; two fixed values):

```gogo partial
when screen.landscape {          // wider than tall, any size
    bodyStack.visibility = gone
    wideRow.visibility = visible
}
```

Don't spell "landscape" by enumerating the landscape-ish classes
(`landscapeSmall` + `lotsOfSpace`): `lotsOfSpace` also covers big
PORTRAIT screens, so an upright tablet would wear the sideways layout —
and the duplicated blocks drift apart over time. One target never takes a
class pose AND an orientation pose (G3005 — both can hold at once);
when you mean the intersection, compose them, orientation first:
`when screen.landscape screen.lotsOfSpace { ... }`.

When a pose only makes sense with an arrangement open ON a certain screen
— say the expanded panel needs a second column just in landscape — compose
the conditions in one block, arrangement first (the second slot takes a
class or an orientation):

```gogo partial
when expanded screen.landscapeSmall {
    optionsPane.margin_left = 300   // only while BOTH hold; wins any key
    hint.opacity = 0.25             // the single-axis blocks also set
}
```

Either half dropping releases the block back to whichever single-axis pose
still holds.

When landscape needs a node in a DIFFERENT PARENT — a stack that becomes a
second column, a panel that joins the app bar — declare a `seat` where it
goes and move it from the when (a pose can't reparent, but the seat
response can):

```gogo
Row {
    Column mainColumn {
        ...recents...
        Column savedStack { ... }   // rests here, below the recents
    }
    seat sideSeat                   // hugs to zero until occupied
}

when screen.landscapeSmall {
    savedStack.seat = sideSeat      // beside the recents, instantly
}
```

Dropping the condition returns the stack to its declared spot. When a
MORE specific condition needs the node back where the class alone moved
it FROM — the panel leaves the app bar again while a dialog is open —
`home` is the reserved return target:

```gogo partial
when expanded screen.landscapeSmall {
    savedStack.seat = home          // back at its declared spot while BOTH hold
}
```

See the seat card for the full rules.

A pose may also RESIZE any child in place — a `width`/`height`/
`min_width`/`min_height` written in a `when` block behaves exactly as if
the file had declared it, for as long as the condition applies (D249).
On a flow child a posed `width`/`height` takes the child out of the
leftover-space split (the star space moves to whoever still fills — how
an app bar's back column narrows to make room); on a free child it moves
the box AND the minimum it reports, so a pose can shrink a node below
its declared size:

```gogo partial
when screen.landscapeSmall {
    backColumn.width = 60           // pinned; the slot column takes the star
}
when screen.portraitSmall {
    sideRail.width = 50             // below the declared 60 — and it shows 50
}
```

A declared `min_width`/`min_height` floor still clamps every posed size
(declare `min_width=30` and a posed `width=20` renders 30 — the floor
rule), and a posed `min_*` replaces the declared floor for as long as
its block applies. Margins on container children stay build errors (G1014)
— the parent seats its children; a pose may write the SIZE and the
alignment a child may write there (`halign` in a `Column`).

---

## How do I make one button expand AND collapse a panel?

`toggle(pose)` — the disclosure button. The press goes to the pose when
base is active and comes home when the pose is: `go(active == pose ? base
: pose)` in one word. Style the button THROUGH the pose (the `when` block
reaches it like any node — numbers, booleans, colors and the motion words),
so its look can never disagree with the panel:

```gogo
arrangement expanded

transition duration=0.2, easing=cubic_out

when expanded {
    bar.height = 120
    moreButton.rotate = 180   // the chevron points back up
}

Layers stage width=240, height=200 {
    Rectangle bar color=accent, width=200, height=50, halign=center,
        valign=top
    Button moreButton text="v", min_width=88, halign=center,
        valign=bottom, on:activate=toggle(expanded)
}
```

Keep the button **momentary** — don't add `toggle=true`. A toggle-MODE
button holds its own selected state next to the pose's, and the two drift
apart the moment anything else flips the pose (a second button, code,
`go(base)` anywhere), and the build says nothing. The pose IS the state.

---

## How do I slide content open smoothly (animated expand)?

`reveal_y=` — the node's layout SPACE as a 0..1 fraction. `visibility` is a
word and words snap; a fraction is a float, and floats tween under the
`transition` rule — so the label below slides open and the panel border
grows WITH it, no magic heights to maintain:

```gogo
arrangement expanded

transition duration=0.2, easing=cubic_out

when expanded {
    hello.reveal_y = 1     // grant the label its space — the slide
    hello.opacity = 1      // and fade it in on the way
}

Panel border_color=red, border_thickness=1, padding=5, corner_radius=9 {
    Column {
        Button more text="v", 50x50, on:activate=toggle(expanded)
        Label hello text="Hello, Gogo", reveal_y=0, opacity=0
    }
}
```

Collapsed, the label earns no height (clipped past its top edge, taps
included) but stays alive; expanding tweens the fraction to 1 and every
sibling reflows each frame. The resting value on the node's line is what
DECLARES the channel — a `when` or anim driving `hello.reveal_y` without it
is a build error. `reveal_x=` slides horizontally the same way. It works
under any parent: in a `Column`/`Row`/`Grid` the siblings close up as the
box shrinks; under `Layers` the box shows its fraction from the edge its
alignment names.

---

## How does the user make a pane wider, and find it so next time?

Write a `Splitter` between the two panes:

```gogo
View panesPage {
    Row width=fill, height=fill {
        Column names width=160, min_width=100, max_width=300 {
            Label heading text="Notes", width=fill, clip_text=end
        }
        Splitter
        Panel note width=fill, min_width=120 { Label trip text="Trip" }
    }
}
```

That is all of it: the line lights under the mouse, the mouse shows the
resize cursor, the bar stops at the limits of both panes, and the arrow
keys move it.

The bar moves the pane whose size is a number. The other one is `fill`
and takes what is left, so a wider window gives it all the new room. Two
editors side by side want their shares instead: write `width=fill` on
both, and the bar trades the one's share for the other's. In a `Column`
the bar moves up and down, and it is all `height=`.

To find it so next time, keep the page's layout with what your program
saves:

```rust
fn loaded(&mut self, host: &mut Host<AppState>) {
    // Before the first frame: the page opens as it was left.
    host.ui.restore_layout(&host.app.panes_layout);
    host.nav.set_child_page(NAMES.note, NotePage::new("Trip".to_string()));
}

fn left(&mut self, host: &mut Host<AppState>) {
    host.app.panes_layout = host.ui.save_layout();
}
```

- **One value is the whole page's.** A `SavedLayout` holds every pane the
  person sized, by its name in the file. A second `Splitter` is saved
  with no new code.
- **It holds what they changed and nothing else.** A size you change in
  the file later reaches everyone who never touched that pane.
- **On disk** it is yours to write: it is `serde`'s, so
  `serde_json::to_string(&layout)` gives `{"names":{"width":300.0}}`.
- **"Reset layout"** is `host.ui.reset_layout()`.
- **Name the panes.** One with no name cannot be saved; the build warns
  (G7027).
- **A pane may be a page of its own**: `ChildPage note page="note_page.gogo",
  width=fill` beside the `Splitter` (the tour's panes page).

---

## How does the person arrange the panes of a page?

Put the panes in a `Dock`. The person drags a pane by its tab to any
other place, moves the bars between them and picks their tabs; the file
says where everything is at the start. This is
the tour's desk page (`examples/tour/ui/desk_page.gogo`), a list of notes
with the open ones beside it:

```gogo
View deskPage {
    Dock desk width=fill, height=fill, on:close=PaneClosed, on:pane_from_outside=NoteArrived {
        // What each pane's tab shows.
        template Tab $title="", $close_button=visible {
            Row spacing=8, padding=8 {
                Label title text=$title
                Button close text="x", visibility=$close_button, on:activate=PaneClosed
            }
            when selected background=#2C2F38
        }
        // Where the panes are until the person moves them.
        layout Row {
            Pane list title="Notes", close_button=gone, width=140, min_width=100 {
                Column width=fill, height=fill {
                    List titles width=fill, height=fill, select=off, on:activate=NotePressed, on:drag_out=NoteDraggedOut {
                        empty { }
                        repeat shelf by $item.title {
                            ListItem title padding=8 { Label words text=$item.title }
                        }
                    }
                    Button toggle text="Summary", on:activate=ToggleSummary
                }
            }
            Tabs editors {
                repeat notes by $item.title {
                    Pane note title=$item.title, min_width=120 {
                        ChildPage paper width=fill, height=fill
                    }
                }
                empty { Label hint text="Open a note" }
            }
            Pane summary title="Summary", width=120 {
                Label count text=""
            }
        }
    }
}
```

Read the `layout` block as a picture: a list 140 wide, the open notes in
what is left, a summary 120 wide. The bars between them need no line.

The open notes are data, as in any `repeat`. Hand the Dock an item a note
and it has a pane a note. Each pane here holds a page of its own:

```rust
        /// Hands the Dock a pane a note, and each new pane its page.
        fn show_notes(&self, host: &mut Host<AppState>) {
            let items: Vec<Item> = self.open.iter().map(|title| Item::Record(vec![("title".to_string(), ItemValue::Str(title.clone()))])).collect();
            host.ui.set_items(NAMES.notes, &items).expect("a title a note");
            host.ui.set_text(NAMES.count, &format!("{} open", self.open.len()));
            for title in self.open.clone() {
                let key: ItemKey = ItemKey::from(title.as_str());
                let Some(pane) = host.ui.row_for_key(NAMES.desk, &key) else { continue };
                // Made at the first call for this key; the page is there as
                // it was left when its pane moves or its tab is picked.
                host.nav.show_child_page(NAMES.notes.at(pane).paper, key, move || NotePage::new(title));
            }
        }
```

The build writes the panes as an enum, named from the Dock's name (`Dock
desk` gives `DeskPane`): `DeskPane::List`, `DeskPane::Summary`, and
`DeskPane::Note(key)` for a note's. To open a note, add it and pick its
pane:

```rust
        /// Opens `title`, or picks its pane when it is open.
        fn open_note(&mut self, host: &mut Host<AppState>, title: &str) {
            if !self.open.iter().any(|open| open == title) {
                self.open.push(title.to_string());
                self.show_notes(host);
            }
            host.ui.pick_tab(NAMES.desk, &DeskPane::Note(title.into()));
        }
```

A press on a title opens its note behind the tab in use. To let the person
say where it opens, let them drag the title there: `on:drag_out=` on the
List hears the drag, `on:pane_from_outside=` on the Dock hears where the
title was let go.

```rust
                // Dragged out of the list: its name follows the pointer, and
                // the Dock shows where the note will open.
                Handler::NoteDraggedOut(ItemKey::Str(title), _) => _ = host.drag_as_pane(ItemKey::from(title.as_str()), DragLabel { name: &title, icon: None, hint: "Esc to cancel" }),
                // Let go over the Dock: the note opens where the mark was.
                Handler::NoteArrived => {
                    for pane in host.panes_from_outside() {
                        let OutsidePane::Row(ItemKey::Str(title)) = pane else { continue };
                        self.open_note(host, &title);
                        if let Some(pane) = host.ui.row_for_key(NAMES.desk, &ItemKey::from(title.as_str())) {
                            host.ui.land_panes_from_outside(&[pane]);
                        }
                    }
                }
```

Esc ends the drag, and a title let go over the list stays there. A list in
a page of its own works the same: the Dock's page then asks
`host.with_page_of_outside_panes` which row came.

No pane closes by itself. The close button and Ctrl+W ask, and the page
takes the note out of its list:

```rust
                // A tab's own button, Ctrl+W. No pane closes by itself: the
                // page takes the note out of its list.
                Handler::PaneClosed(DeskPane::Note(key)) => {
                    if let Some(pane) = host.ui.row_for_key(NAMES.desk, &key) {
                        host.nav.close_child_page(NAMES.notes.at(pane).paper, key.clone());
                    }
                    self.open.retain(|title| ItemKey::from(title.as_str()) != key);
                    self.show_notes(host);
                }
```

The summary is written in the file, so there is no item to take out. Its
close button hides it, and the list's button shows it again:

```rust
                // Written in the file, so it is hidden: it keeps its place.
                Handler::PaneClosed(DeskPane::Summary) => host.ui.set_visible(NAMES.summary, false),
                Handler::PaneClosed(DeskPane::List) => {}
                Handler::ToggleSummary => {
                    let is_hidden: bool = host.ui.is_pane_hidden(NAMES.summary);
                    host.ui.set_visible(NAMES.summary, is_hidden);
                }
```

The notes get the room while it is hidden, and it comes back where it was,
as wide as it was. Keep no `bool` of your own: the saved layout has it.

To find it all as it was left, keep the layout with what your program
saves:

```rust
        fn loaded(&mut self, host: &mut Host<AppState>) {
            // Before the first frame: the page opens as it was left.
            host.ui.restore_layout(&host.app.desk_layout);
            self.open = host.app.desk_notes.clone();
            self.show_notes(host);
            // The list: each title opens its note.
            let titles: Vec<Item> = ["Trip", "Ideas"].map(|title| Item::Record(vec![("title".to_string(), ItemValue::Str(title.to_string()))])).into();
            host.ui.set_items(NAMES.shelf, &titles).expect("a title a note");
        }

        fn left(&mut self, host: &mut Host<AppState>) {
            host.app.desk_layout = host.ui.save_layout();
            host.app.desk_notes = self.open.clone();
        }
```

- **The layout may come before the notes.** A saved pane whose note is
  not there yet keeps its place until `set_items` brings it, so the page
  is laid out once.
- **On disk** the layout is plain words, by the panes' names:
  `{"desk":{"row":[{"width":180.0,"tabs":["list"]},{"fill":1.0,"name":"editors","tabs":["note:Trip"]},{"width":120.0,"tabs":["summary"]}]}}`.
- **A pane you add to the file later** shows for everyone, at the place
  the file gives it, also for a person with a saved layout.
- **"Reset layout"** is `host.ui.reset_layout()`.
- **Nothing to write for the drag.** A tint shows where the pane will go,
  Escape puts it back, and `save_layout` has the new place.
- **The strips and the bars** take their looks from two more lines in the
  Dock: `template TabBar height=34, background=#24262E` and `template
  Splitter color=#3A3D46`.
- **A button after the last tab**, as "+" in a browser, goes in the block of
  `template TabBar`. Around it, `when selected` says that the person is in
  that group of tabs:

  ```gogo partial
  template TabBar height=34, background=#24262E {
      Row newNoteRoom visibility=gone {
          Button newNote text="+", accessibility_name="New note", valign=center, on:activate=NewNote
      }
      when selected newNoteRoom.visibility = visible
  }
  ```

  At the strip's right end instead, as in VS Code: a line `gap fill` before
  the `Row`.
- **The same panes in more than one place?** Write the Dock in a widget.
  Each copy has its own panes and layout, and a widget with code opens and
  closes them itself: the tour's `examples/tour/ui/workbench.gogo`, placed
  twice by `benches_page.gogo`.
- **Only two panes, and they stay where they are?** A `Splitter` between
  them is less to write: the recipe above.

---

## How do I make something fill the leftover space?

`width=fill`. In a container:

```gogo
Row spacing=8 {
    Label label text="Size", font_size=15, valign=center
    Slider sizeSlider width=fill, min=1, max=100   // WPF "*"
}
```

On a `Layers` free layer, the same words — the filler fills, a margin skips
past the fixed part:

```gogo
Layers row min_height=48 {
    Image icon source="res://icon.png", size=32x32, valign=center, margin_left=8
    Label title width=fill, height=fill, margin_left=48,
        font_size=15, vertical_alignment=center
}
```

Filling siblings split the space by weight — `width=fill(2)` takes twice a
plain `fill`'s share (WPF `2*`). Weights divide the *leftover*, not the
parent: fixed and `hug` siblings take their sizes first.

---

## How do I line up a form (label / control / value columns)?

Stacks can't share tracks across rows — that's `Grid`. Declare the columns
once, then each `row { }` is one line of the form; placement IS the
structure, no coordinates:

```gogo
Grid cols=[hug, fill, 60] {        // label hugs, control stretches, value 60
    row { Label a text="Size";     Slider s;  Label sv }
    row { Label b text="Hardness"; Slider h;  Label hv }
    row height=fill {
        Layers preview col_span=3      // one cell spanning all three tracks
    }
}
```

Moving a form row is cut/pasting one block. An empty cell is `skip`; a row
may end early (trailing tracks stay empty). A cell spanning DOWN
(`row_span=2`) owns the covered tracks — write `skip` under it, the error
will walk you through. The keypad shape shows everything at once:

```gogo
Grid cols=[hug, hug, hug, hug] {
    row { Button k7; Button k8; Button k9; Button plus row_span=2 }
    row { Button k4; Button k5; Button k6; skip }
    row { Button k1; Button k2; Button k3; Button enter row_span=2 }
    row { Button k0 col_span=2; Button dot; skip }
}
```

For a page shell, place by NAME instead — the areas form (one string per
row, `.` for holes, a REQUIRED `: height` riding each row):

```gogo
$bar = #34495E

Grid cols=[hug, fill],
     areas=["header header : 60",
            "nav    body   : fill",
            "footer footer : 40"] {
    Panel header background=$bar { ... }    // binds to the area named "header"
    Column nav { ... }
    Label body text="The page"
    Rectangle footer color=$bar
}
```

One Grid uses one form, never both. WPF habits that route with an error:
whole-grid overlay spans (`RowSpan=99` scrims) are a `Layers` sibling here;
`Grid.Row="2"` coordinates don't exist; `auto` is spelled `hug`; weights
live on tracks (`cols=[fill(2), fill]`), not on cells.

---

## How do I make a tile mosaic (photo gallery, launcher grid)?

`Tiles` — equal columns, cells flow in order and wrap. Nothing is addressed:
add a tile, everything after it re-packs. Give each tile's Image
`aspect=natural` and the bitmap's ratio sizes the tile
(square photos make square tiles); headers sit in the same list with
`full_row=true`, and a featured tile takes `span=2`:

```gogo
Scroll {
    Tiles gallery cols=2 {
        Label t1 text="top picks", full_row=true, font_size=24
        Panel p1 { Image source="res://a.jpg", aspect=natural }
        Panel featured span=2 {
            Image source="res://wide.jpg", aspect=natural
        }
        Panel p2 { Image source="res://b.jpg", aspect=natural }
        Label t2 text="more", full_row=true, font_size=24
        Panel p3 { Image source="res://c.jpg", aspect=natural }
    }
}
```

A span that can't fit the row's remainder wraps whole to the next row (the
tail stays empty — first-fit, no reshuffling). `cols=` is live: set it from
code (`rt.set_prop(tiles, prop::COLS, 3)`) and the mosaic
re-packs — a switch between small and large tiles
is that one write. Air between tiles is `spacing=` on the Tiles
(`Tiles cols=3, spacing=6`): the gap between the columns and between the
rows. Padding inside a tile (a `Panel padding=6` around the content)
keeps the whole cell one hit rect. A caption Label
on a tile needs `clip_text=end` (plus `width=fill` to keep it stretched):
without it, a long name's minimum makes the tile OVERLAP its neighbors —
cells never shrink content, and nothing warns when one outgrows its cell.

**A names-only view of the same mosaic.** Give each tile a second look — its
name in a bordered `Panel` — hidden under pictures, and let one arrangement
hide the picture parts, show the names and pack the cells at their own
width. The list is written once; nothing is duplicated:

```gogo
arrangement names
style PictureOnly { when names visibility=gone }
widget NameChip $text="" {
    Panel box border_color=#FFFFFFFF, border_thickness=1.5, padding_left=10,
            padding_right=10, min_height=40, visibility=gone {
        when names visibility=visible
        Label text=$text, wrap=true, vertical_alignment=center   // a long name folds, never clips
    }
}
when names { gallery.cells = natural }      // chips pack at their own width

Tiles gallery cols=2, cells=lattice {
    Label t1 .PictureOnly text="top picks", full_row=true, font_size=24
    Panel p1 { Image .PictureOnly source="res://a.jpg", aspect=natural; NameChip text="Autumn" }
    Panel p2 { Image .PictureOnly source="res://b.jpg", aspect=natural; NameChip text="Beach" }
}
```

Code flips it with `rt.go(Arrangement::Names)` and back with
`rt.go(Arrangement::Base)`.

---

## How do I open an image-heavy page fast (lazy images)?

By default every `source=` decodes before the first frame that shows it —
fine for a few icons, a frozen first frame for a catalog of 70 photos (a
fifth of a second on an old phone). `loading=lazy` moves the decode to a
background thread: the page shows at once, never waiting for a picture, and
each image fills in the moment its pixels are ready, in declaration order —
the top of the page first:

```gogo
Scroll {
    Tiles catalog cols=2 {
        Panel p1 { Image a source="res://a.jpg", loading=lazy,
            aspect=natural }
        Panel p2 { Image b source="res://b.jpg", loading=lazy,
            aspect=natural }
    }
}
```

- The file's existence is still checked at build time — a typo'd path fails
  the build loudly, lazy or not. Only the decode moves off the main thread.
- A lazy image draws EMPTY until its pixels land, usually a few frames
  later. TurboDot uploads decoded pictures for 4 ms a frame, and only
  ones that frame draws: a page full of them fills in over several
  frames and holds none. Its size is read from the file header before
  the page first shows, so `aspect=natural` tiles have their final size
  from the start —
  nothing moves when the pixels arrive. Decoding is the host program's
  work (gogo-ui only carries the `loading=lazy` word to it), so code that
  needs the pixels themselves (a screenshot, a reveal gate) asks the host
  whether any decode is still out.
- Reserve it for the image-heavy pages. `eager` stays the default: a
  toolbar icon that pops in a frame late looks broken; a catalog thumbnail
  that streams in behind the page slide looks fast.
- The biggest win pairs it with a KEPT page: keep the page and its
  `Runtime` when it closes, and every reopen is instant with the scroll
  position still set — lazy loading makes the first open cheap, keeping
  the page makes it the only one.

---

## How do I show many small pictures from one file (an atlas)?

A sticker picker shows 54 animals. Written as 54 `Image` lines over 54
PNG files, the page decodes 54 files — 25 MB of pixels for thumbnails
the size of a fingertip — and every one stays in memory. Artists solve
this with a **sheet**: one picture with all 54 thumbnails laid out in
a grid. An `atlas` line tells gogo how to cut that picture, and each
Image shows one piece of it:

```gogo partial
// 480x720 picture, 80x80 squares: 6 across, 9 down, cells 0 to 53.
atlas animals source="res://assets/stickers/animals.jpg", cell=80x80

View v {
    Flow sheet {
        Image a 57x57, source=animals[0], loading=lazy
        Image b 57x57, source=animals[1], loading=lazy
        Image c 57x57, source=animals[2], loading=lazy
    }
}
```

That one line does three things for you:

- **One decode.** The sheet decodes once; every cell draws from it.
- **Numbered pieces.** `animals[12]` is row 2, first column. gogo counts
  the cells from the picture's real size, so a sheet redrawn with one
  more row needs no edit.
- **Build-time checks.** A cell past the end, or squares that do not
  tile the picture, fail the build:

```text
ui/stickers.gogo:5: error G2016: `animals` has 54 cells — `animals[0]` to `animals[53]`
```

When code picks the cell (a picker filled from a table), write the
tiles once and let the page's code set each one:
`rt.set_prop(tile, prop::SOURCE, atlas::ANIMALS[i])`.
Every atlas is a typed constant in the build's `atlas` module.

- Pieces of different sizes? Name them instead of numbering them:
  `atlas toolbar source="…" { slice play x=0, y=0, size=48x48 }`, shown
  as `source=toolbar.play`.
- A smoothed, scaled slice reads one pixel past its edge: leave space
  between slices (a contact sheet's own margins are enough).

---

## How do I stretch a picture without blurring its corners (9-slice)?

A speech-bubble picture is 64x32 with rounded corners. Stretch it to
fit a long caption and the corners stretch too — fat, blurry, lopsided.
A **9-slice** keeps the corners at their own size: `edge=` says how many
picture pixels on each side must not stretch.

```gogo partial
atlas bubble source="res://assets/ui/bubble.png", edge=10

View v {
    Image caption width=fill, height=80, source=bubble
}
```

gogo cuts the picture into nine parts along those bands:

- **Corners** draw at their own size, one epx per picture pixel.
- **Edges** stretch one way — the top and bottom edges get wider, the
  left and right edges get taller.
- **The middle** stretches both ways.

Sides can differ — the bubble's tail sits at the bottom:
`edge=10, edge_bottom=18` (the later word wins, like `padding`). If
the Image gets smaller than two corners, all bands shrink together
instead of overlapping. A 9-slice always fills its Image, so `fit=` on
it is an error (G2018). In an atlas of named slices, `edge=` goes on
each `slice` line that stretches.

---

## How do I use a TexturePacker or Aseprite export?

Point `from=` at the exported JSON ("JSON (Hash)" or "JSON (Array)" —
Free Texture Packer and ShoeBox write the same). The JSON names its own
picture; every frame becomes a named slice:

```gogo partial
atlas ui from="res://assets/ui/ui.json" {
    slice panel edge=16     // make the imported `panel` a 9-slice
}

View v {
    Image play 32x32, source=ui.buttons_play   // "buttons/play.png"
    Image back 200x120, source=ui.panel
}
```

- **Names**: the file name without its extension, lowercased, every
  other character turned into `_` — `buttons/Play-Hover.png` becomes
  `ui.buttons_play_hover`; a leading digit gets a `_` (`01.png` →
  `ui._01`).
- **Trimmed sprites** keep their original size for layout, so turning
  trimming on in the packer never moves your page. They cannot take
  `edge=` — turn trimming off for a sprite you 9-slice.
- **Rotated sprites** are refused: turn rotation off in the packer.
- **A stale export** — the picture's size no longer matching the JSON —
  fails the build with "export the atlas again".

---

## How do I paint a gradient (fade a color)?

`Gradient` with a `stops=` list — colors in order, evenly spaced unless you
pin them with `@position`:

```gogo
Gradient veil  120x40, fill=radial, stops=[accent, alpha(accent, 0)]      // fade to clear
Gradient sky   120x40, angle=90, stops=[#0F1B2B, #4A6FA5]         // aimed linear (90 = to right)
Gradient wheel 40x40, fill=conic, stops=[red, yellow, green, blue, red]
Gradient flash 120x40, fill=radial,
    stops=[#FFFFFF6B@0, #FFFFFF6B@0.94, alpha(#FFFFFF6B, 0)@1]    // hold, then fade
```

- Positions are all-or-none, never decrease (equal = a hard step), and
  under `repeat=mirror` stop at 0.5. Any entry may be an `alpha(…)`.
- Fade out with `C/0` (first example). Stops mix premultiplied, so the RGB
  under alpha 0 adds nothing to the blend: `alpha(accent, 0)` and `#00000000` both
  fade clean. Bare `transparent` is still refused in `stops=` (G2006):
  write `alpha(white, 0)` or `alpha(black, 0)`.
- A **solid color is a `Rectangle`**, not a one-stop gradient — the build
  says so (G2003) and offers the rewrite. The reverse trap: two stacked
  `Rectangle`s do NOT make a fade — there is no interpolation between
  siblings; a fade is one `Gradient` with two stops (the first example).
- Stops stay live: `flash.stop_1_color.a from=0, to=0.42` animates a stop
  like any property. Numbered from 1 in declaration order — `stop_1` is
  the first stop in `stops=[...]`, not an array index.

---

## How do I draw a circle or a ring?

`Circle` — size the box, get the disc; the radius derives from the short
side. A ring is a transparent fill with a stroked rim:

```gogo
Circle dot 24x24, color=accent                     // a filled disc
Circle ring width=50, height=50,                   // the classic icon ring
    border_color=accent, border_thickness=1.5
```

Like every gogo panel, a bare `Circle` draws nothing until `color=` or a
border says so. All three properties are anim/when-drivable
(`when hovered color=#FF0000FF`).

---

## How do I make an on/off switch (toggle)?

`Toggle` is gogo's switch:

```gogo
Toggle mute value=1, on:change=OnMuteChange
```

One number is the truth: `value` runs 0..1, the thumb follows it, and
`selected` flips as it crosses the middle — live while a finger drags
(state is presentation). Taps
glide to the other end; drags settle on the side they land — `change(bool)`
fires on settle, and only when the settled side differs from where the
gesture began (wiggling across the middle is zero changes). The handler
`on:change=OnMuteChange` names carries the new side:
`Handler::OnMuteChange(bool)`.

The knob takes 0.12 s to the other end. A `transition` line in the
Toggle's block sets another time, and `duration=0` makes it jump:

```gogo
Toggle slowSwitch text="Slow" {
    transition duration=0.3, easing=cubic_out
}
```

A Toggle answers to the states like any control, so a style can respond to
`selected`, `held`, `focused` and `disabled`:

```gogo
style DimWhenOff for=Toggle {
    when selected opacity=1
    when disabled opacity=0.3
}
Toggle wifi .DimWhenOff opacity=0.7
```

Its drawn parts (the pill and the knob) take no restyle today: a
`slot.` path on a Toggle is build error G3002. A switch with its own look
is a widget with `behavior toggle` over a `slot track` holding a
`slot thumb` ("How do I build a slider or a knob of my own?").

For an independent checkbox look use `Check`; for one-of-N use `choice`
with `Radio`s (below).

---

## How do I make radio buttons (one-of-N)?

Wrap `Radio`s in a `choice`. The choice is structure (erased at build — the
radios parent flat where the choice sits), and every Radio inside joins one
exclusive group, whatever layout nests between:

```gogo
choice size value=medium {
    Radio small text="Small"
    Radio medium text="Medium"
    Radio large text="Large"
}
```

The same set in two columns:

```gogo
choice size value=medium {
    Row {
        Column { Radio small text="Small";  Radio medium text="Medium" }
        Column { Radio large text="Large" }
    }
}
```

- `value=` pre-presses one Radio by name; omit it for none-selected.
- A named choice reports its pick to a handler: the choice's own name
  (`choice size ...` names `size`), or the one you write:
  `on:change=Handler`. The handler carries the pick as the choice's
  enum, one variant per Radio in the file's order: `Handler::Size(Size::Large)`
  on a page; in a widget the enum is the widget's name and the choice's
  (`choice mode` in `PaintModeRow` gives `PaintModeRowMode`). The event
  lives on the GROUP — items refuse `on:change` (a Radio's rows expose
  `when selected`).
- In code, write a pick with the enum: `rt.pick(NAMES.size, Size::Large)`
  (it reports nothing). Say what each Radio means with a `match` on the
  enum: a Radio added to the file then stops the build until the code
  says what it means.
- Radios need names — each is a variant of the choice's enum. An
  independent toggle (no group) is `Check`:

```gogo
Check newStroke text="new stroke", on:change=OnNewStrokeChange
```

---

## How do I make a radio that doesn't look like a checkbox?

Give the `Radio` a body. A bodied Radio draws NONE of the default radio
visuals — the body is the whole look (the same blank overlay canvas as
Button content), while exclusivity, `value=` seating and the change
report still come from the `choice`. `selected` is how the body shows the
selection:

```gogo
choice paintMode value=color {
    Radio color 52x50 {
        Circle colorRing 35x35, halign=center, valign=top,
            border_color=#FFFFFFFF, border_thickness=1.5
        Image 32x32, halign=center, valign=top,
            source="res://assets/icons/color.png"
        Label text="color", font_size=11, valign=top, margin_top=36,
            width=fill, horizontal_alignment=center
        when selected colorRing.color=accent
    }
    Radio rainbow 52x50 { ... }
}
```

- The body replaces ALL default visuals, the Button plate included (D144):
  the plates come blank — no style needed for a plateless radio, and the
  focus ring stays so keyboard focus indicates. `background=`/`when`
  responses recolor the blank slate when you DO want a plate.
- `text=` on a bodied Radio errors — letters live in the body's own
  Labels.
- Re-tapping the current pick keeps it selected and does NOT re-report:
  changed means CHANGED.
- An independent toggle takes the same body spelling: `Check name { ... }`
  is the bodied Radio's twin — same blank canvas and `selected` responses,
  no group, and a `Change` event carrying a bool.

---

## How do I share one radio look across many radios?

Factor the body into a **host widget** (D276): `for=Radio` announces that
the widget fills a Radio's body, and a `when selected` at WIDGET scope —
beside the body root, not inside it — responds on the hosting Radio:

```gogo
widget OptionLook for=Radio, $label="" {
    Row width=fill {
        Circle dot 10x10, color=accent, opacity=0
        Label text=$label
    }
    when selected dot.opacity=1     // the HOSTING Radio's selected
}
choice saveLocation {
    Radio btnDefault { OptionLook label="Default album" }
    Radio btnCustom  { OptionLook label="Custom location" }
}
```

- Keep the `when` at widget scope. Written on a body node's own line
  (`Circle dot ... { when selected opacity=1 }`) it answers that node's own
  never-raised `selected`, and the build does not refuse it (the dead-when
  trap: the app builds, the dots just never fill).
- A `for=` widget only instantiates as the direct body of its host type
  (`Radio` here; `Check` and `Button` work the same way).
- The host can add its own `when selected`, inline or in a style: both show.
  `Radio btnDefault .Plate { ... }`, where `Plate` has
  `when selected background=accent`, colors its plate and fills the dot.
  Where both write one property, the host's stands (nearer scope wins).

---

## How do I hide something without collapsing the layout?

`visibility=gone` releases the space — siblings reflow over it. The
keeps-space form is `visibility=space_only` (WPF `Hidden`): invisible,
hit-inert, unfocusable, but the node still holds its layout slot, so
toggling it never moves a neighbor:

```gogo
Layers strip width=hug, height=hug {
    Label note text="saved", halign=left, valign=top
    // away right now — the strip still hugs this seat, so the note
    // doesn't jump when the banner returns
    Rectangle banner color=#E51400FF, width=240, height=40,
        visibility=space_only
}
```

It holds its slot under any parent, a `Column` or `Row` included:

```gogo
Column spacing=8 {
    Button ghostButton text="soon", visibility=space_only
    Button saveButton  text="save"
}
```

---

## How do I split my UI into files?

One view per file; shared themes/styles/widgets in their own files, imported with
`uses` (paths relative to the current file):

```gogo partial
uses "styles/theme.gogo"
uses "widgets/cards.gogo"
```

---

## How do I translate my UI (and switch language at runtime)?

Suffix any displayed string with a translation key — the literal stays the
English text, the key names the term:

```gogo
Label tip text="new stroke"/newStroke
Button ok   text="keep changes"/keepChanges
```

The host program builds one table per language and hands it to the page —
every keyed string on the page shows the new language at the next frame:

```rust
    // One language: (key, translated text). A key the list leaves out
    // shows its English.
    let title_key: KeyId = keys.get("appTitle").expect("the page names /appTitle");
    let german: Locale = Locale::build(MENU_KEYS, &[(title_key, "Malen")]);
    host.rt.set_locale(Some(Arc::new(german)));
```

```rust
    host.rt.set_locale(None); // the literals as the file wrote them
```

`MENU_KEYS` is the list of every key with its English, in id order. A
build generates it as `KEYS`, with an `enum Key` beside it (`Key::from_name`
turns a translation file's key into its id).

- No table / missing key → the literal shows, so an untranslated app is just
  the English one. Your `.gogo` files ARE the English strings file.
- Reuse a key by repeating it with the SAME literal; a different literal
  under a known key is a build error (G8001) — that's the net that catches
  "edited one copy of the string, forgot the other".
- Dynamic strings from code use the same rule:
  `rt.translate("PaintingSaved", "Your painting has been saved")` (the key,
  then the English to show when the language has no entry).
- Make sure nothing ships untranslated: turn on
  `CompileOptions::require_keys` and every displayed string with no key
  fails the build (G8002). Mark a string that must stay English with `/_`
  (`text="Leon Shaw"/_`), and a whole dev or release-notes file with an
  `allow untranslated` line at its top.

---

## How do I debug a tap that misses?

The model first: **interactive controls answer input by default, everything
else is transparent, and `interactive=true/false` overrides per control**
(REFERENCE "Input"). Then check, in order:

1. **Is the surface declared?** A drag row, a blocking plate, a catcher —
   anything passive that should respond needs `interactive=true`.
2. **Ask who is under the finger.** `gogo_ui::hit` answers with the node a
   touch at that point lands on, or none:

   ```rust
       // Which node would a touch at this point land on? `false`: only
       // nodes that take input count.
       let r: RectEpx = host.kept.rects()[start.index()];
       assert_eq!(gogo_ui::hit(&host.page, host.kept.frame(), PointEpx { x: r.x + Epx(5.0), y: r.y + Epx(5.0) }, false), Some(start));
   ```
3. **Is something eating it?** An `interactive=true` catcher (or another
   button) drawn ABOVE the target claims the tap first — later (higher)
   layers hit-test first.
4. **Is the hit rect as big as the visuals?** Content can DRAW outside its
   control's rect while taps land by rect. gogo buttons derive their minimum
   from their content (REFERENCE "Button content sizing"), but a plain
   container can still be smaller than what it shows: check the control's
   rect (`frame.rects()[node.index()]`), not the pixels.

---

## How do I see my edits without rebuilding? (hot reload)

Turn on the cargo feature `hot-reload` for your development builds and
make one `Reloader`. From then on a saved `.gogo` file shows in the
running program within a quarter of a second, and the page keeps its
state: where it was scrolled to, its arrangement, what your code wrote,
its list rows.

```rust partial
// Cargo.toml, development builds only:
//     gogo-ui = { version = "0.5", features = ["hot-reload"] }
use gogo_ui::reload::{Reloader, Sources};

// Once, at start. `ui::BUILD` is generated by `build_pages`.
let mut reload = Reloader::new(&ui::BUILD, Sources::dir("ui"));

// When a page opens: the page as its file says now.
let mut page = reload.open(&ui::menu::PAGE);

// Before the page's frame.
match reload.refresh(&mut page, &mut runtime) {
    Ok(true) => { /* a new page is in: lay it out again */ }
    Ok(false) => {}
    Err(why) => eprintln!("{why}"), // the page on screen stays
}
```

(Nothing compiles this example: it needs the `ui` module a build script
generates.)

- **The build you ship leaves the feature off.** The same code then does
  nothing: `open` hands the page as built, `refresh` returns at once,
  and the program does not carry the compiler.
- **A save that cannot be shown changes nothing.** `refresh` returns
  why, with the file and the line. Fix the file and save again.
- **Nodes added, removed and moved show too**, and your code finds each
  by its name as before. A button whose handler your code has no match
  for yet does nothing until you rebuild.
- **Some changes need a rebuild:** a node of a list's row added or
  taken away, a list or a control your code uses taken away, a Tab or a
  Radio added to the ones your code knows, a new picture, a new
  translation key, a changed `atlas` line, another English text under a
  key the program was built with, and another `by` on a repeat: your code
  and the program's tables were made by the build. The rest of the file
  reloads: nodes, sizes, colors, text, layout words, `when` blocks,
  styles, themes, anims.
- **On a phone** the files are not there: copy the `ui` folder to the
  device and point `Sources::dir` at the copy. Empty the copy when you
  install a new build, or its old files show in place of the new pages.
- **A program with no build step**, which compiles its page when it
  starts, makes `Reloader::files(Sources::dir("ui"))` and hands the page
  over with `reload.follow(&mut page, "menu.gogo")`. `examples/window`
  does this. A program that compiles with behaviors of its own makes
  `Reloader::files_with(sources, options)` with the same options, so a
  reload knows them too. A page with an `atlas` line is
  still refused at its first edit: the picture reader is not kept.

REFERENCE "Host API" lists what a reload keeps and what it refuses.

---

## How do I see what my page repaints?

A window paints only the parts that changed since its last frame. A small
change that repaints the whole window costs battery, and makes a graphics card
work for nothing. Start your program with a flag that shows it:

```sh
cargo run -- --debug-flash-repaints
```

Each part that a frame paints anew flashes pink for half a
second. A ring that turns should flash where the ring is. When the whole window
flashes, look for:

- a page that leaves a pixel free, in a program whose
  `StartOptions::background` is see-through: give the page's root a
  `background=` with no transparency;
- a large box that changes: a picture behind everything that moves, an
  `opacity` on the root;
- a `Surface` whose code answers `true` in `has_<name>_changed`, or hands over
  `Pixels::Changed`, in frames where nothing changed.

A change of more than half of the window paints all of it: that is cheaper than
many parts.

A pixel that is wrong, and right with `--debug-repaint-everything`, was left out
by a frame that should have painted it. That is a mistake in gogo or in a
`has_<name>_changed`, not in your page.

Both can be switched while the program runs, for a debug key of your own:
`host.nav.set_debug_painting(DebugPainting { flash_repaints: true, ..Default::default() })`.

---

## How do I find out what's wrong?

Build. An error reports the file, the line, a code and the message, which
usually names the fix:

```text
ui/toolbar.gogo:9: error G7011: unknown node type `Buttn` — did you mean 'Button'? (or: List, empty, seat, slot)
```

Node types, properties, style names, states, easings, and `$values` are all
known sets — most typos come back with a suggestion. The code (`G7011`) is
a search key: `docs/gogo-errors.md` has one entry per code, saying what the
message means and how to fix it. With hot reload, a file with an error is
refused and the last good version of the page stays on screen.

---

# Coming from XAML

The migration questions — the same answers as the recipes above, entered
from the WPF/XAML instinct you already have. Each subsection is one
question.

## Where does my wrapping text get its width?

WPF's measure pass hands *available size* down to every element — even a
size-to-content one. A left-aligned `CheckBox` in a 640-wide panel is
measured with 640 available, its `TextBlock TextWrapping="Wrap"` wraps
there, and the checkbox still hugs the wrapped result. gogo hands the room
down the same way through a hugging `Panel`, `Column`, `Button` or `Check`,
but not through a `Row`, and not to a Label that hugs: there wrap-text
only wraps where a .gogo width **binds** it (D254). Porting XAML text means
deciding, per shape, where that bound comes from:

| XAML shape | gogo spelling |
|---|---|
| `<TextBlock TextWrapping="Wrap"/>` stretching in a panel | `Label wrap=true, width=fill` |
| Left-aligned content control holding wrap text (`<CheckBox HorizontalAlignment="Left">`) | bind the chain: `width=fill` on the control, the row AND the label — a `Row` in a hug chain hands no width down, and a `fill` label inside one gets the leftover of a content-sized row: the width of its longest word (linted, G1004) |
| `MaxWidth` hug — size to text, wrap at the screen (a toast) | `width=hug, max_width=fill` on the box (a number caps at a fixed width) |
| Wrap text inside a floored button (`MinWidth` guarantees the line) | `min_width` on the BUTTON + `width=fill` down to the label — the floor is the width the wrap binds at, and G1004 credits it |
| `TextTrimming` / no wrapping | plain `Label` — no `wrap=`, no width decision needed |

The trade the left-aligned row makes: with the chain bound `fill`, the
control's hit area spans the row instead of hugging the text. If the hug
tap target matters, keep the control hugging and cap the label instead
(`max_width=` a number) — a *fixed* cap needs no parent frame, so it works
under a hug chain where `max_width=fill` has nothing to read.

A box that must sit on its parent without making the parent bigger (a
badge, a touch plate larger than its button) is `overlay=true`.

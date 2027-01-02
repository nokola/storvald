# gogo error codes

Every diagnostic the compiler and runtime can emit, by code. The same
list lives in code as `diag::REGISTRY` (diag.rs) — a test keeps this
file and the registry matched both ways, so a code you see on screen is
always findable here.

How to read an entry: the first line says what the message means, the
rest says how to fix it. Where an entry shows a `Wrong` example, the
tests compile it and check that the compiler refuses it with exactly that
code; a `Fix` example must compile.

Codes are grouped in bands: G0xxx language and parsing, G1xxx placement,
G2xxx properties and their values (unknown words, colors, gradients,
pictures and atlases), G3xxx styles and theme shape, G4xxx animation,
G5xxx widgets, G6xxx theme values, G7xxx file structure,
G8xxx translation, G9xxx repeat and List. Retired numbers
(`diag::RETIRED`) are never reused.

## G0001 — unexpected character

A character the language has no meaning for; the message names it and
its line. Usually a stray symbol from a paste; delete it or quote it if
it was meant as text.

## G0002 — unclosed block

A `{` was opened and the file ended before its `}`. The message gives
the line where the file ends, not the line of the `{` that was never
closed. Indentation finds it fast: the `}` almost always goes at the
first line that dedents past the opener.

Wrong:

```gogo error=G0002
Column menu {
    Button a text="One"
    Button b text="Two"
```

Fix:

```gogo
Column menu {
    Button a text="One"
    Button b text="Two"
}
```

## G0003 — unterminated string

A string was opened and its line, or the file, ended before it closed.
A string of one quote ends on its line: close it there, or open it with
three quotes (`"""`), which may go over several lines and end at three
quotes in a row.

## G0004 — unknown escape

Inside a string, `\` starts an escape and the letter after it is not
one gogo knows: `\n`, `\t`, `\"`, `\\`, and the marks of a rich
string, `\{`, `\}`, `\*`, `\[` and `\]`, each its own letter. For a
literal backslash write `\\`.

## G0005 — one hex color form

Colors are `#RRGGBB` or `#RRGGBBAA` — six or eight hex digits, alpha
LAST. A three- or four-digit form (`#F00`) is refused rather than
guessed. An eight-digit `#AARRGGBB` paste cannot be told apart: it is
read alpha LAST like any other (G2004 catches the one case where that
leaves the alpha at 00).

## G0006 — `$` must be followed by a name

A `$` alone or before a non-name character. Theme values and widget
parameters are `$word`.

## G0007 — a color's alpha is `alpha(<color>, <0..1>)`

`alpha(black, 0.5)` is black with half its alpha: the color, then a
written number from 0 to 1. `alpha(black, 50)` does not build.

`black/0.5` does not build either: `/` divides. Until calculations came
it was how an alpha was written, and the build's line names the call
to write.

Wrong:

```gogo error=G0007
View page {
    Rectangle scrim color=black/0.5
}
```

## G0008 — `@pos` is 0..1

The `@` suffix places a gradient stop and takes a fraction along the
run: `white@0.24`.

## G0009 — bad number

Digits that do not form a number (two dots as in `1.2.3`, a leading dot
as in `.5`, …). Rewrite the number.

## G0011 — unexpected `}`

A `}` with no open block to close. Count braces upward — an extra one
usually rides a deleted block.

## G0012 — `$name needs = value` here

At top level a `$name` line is a definition and must assign:
`$accent = #FF6A00FF`. To USE a value, write `$name` in a property
position instead.

## G0013 — expected a node type or `$value`

A line starts with something that is not a word at all — a number, a
quoted string, a stray symbol — where a node kind (`Button`,
`Column`…), a directive (`theme`, `style`…) or a `$definition` goes.
The message names what it found. (A misspelled kind word is G7011.)

## G0014 — expected end of line

An assignment line (`$name = value`, or `node.prop = value` in a `when`
block) holds one value, and more tokens follow it. Put the second
assignment on its own line. (Two properties run together on a node
line are G0017.)

## G0015 — a comma before `{`

The property list ends before the body: `Button b text="x" { … }`, not
`Button b text="x", { … }`. Drop the trailing comma. It is refused with
the `{` on the same line and on the next.

## G0016 — `->` needs a state name

A transition arrow with a missing end: `transition base -> held …`.
Both ends are state or arrangement words (`any` matches all).

## G0017 — missing `,` between names

Two properties or names ran together without a comma. The message names
the token where the list broke.

A node whose first word is `x` and a number (`Rectangle x0 10x10`) gets
this error too, with a note: `x0` is the size shorthand for "0 tall", so
it is read as a size and the word after it looks like a member with no
comma before it. Give the node another name.

## G0018 — duplicate parameter / property

The same key appears twice on one line or one widget head. The second
would silently win or lose — say it once.

## G0019 — missing `)`

A call `name(…` reached the end of the line unclosed.

## G0020 — missing `]`

A list `[…` reached the end of the file unclosed.

## G0021 — expected a value

A property position holds something that is not a value (a stray
symbol, or nothing: the line ends after `=`). Inside calls, named
arguments are legal grammar: `arc(from=-135, sweep=270)`.

## G0022 — `key = …` is only legal inside a `when` block

A bare `name = value` line at top level or in a node body. Assignments
pose properties in `when` blocks; a definition needs the `$` sigil; a
node property is `key=value` on the node's own line.

## G0023 — `uses` path rules

`uses` takes one quoted path, and a path never carries a translation
key. Write `uses "widgets.gogo"`. Two files are two lines: a second path
on one line (`uses "a.gogo", "b.gogo"`) is refused. A nested `uses`
resolves against the INCLUDING file's directory (`sub/widgets.gogo`
writing `uses "inner.gogo"` loads `sub/inner.gogo`; `..` climbs).

A path with no quotes is refused too: `uses look.gogo`.

The same code answers a translation key on a picture's address:
`source="res://a.png"/k`. An address is never translated; the key goes
on text.

## G0024 — `uses` file not found

The loader has no file at the resolved path. When the spelled and the
resolved path differ, the message shows both, so a wrong base directory
is visible.

## G0025 — `style` needs a name

`style Tool { … }` — the name is how nodes wear it (`.Tool`).

## G0026 — a style block holds `when` and `transition` lines

A style's body responds to states; static looks go on the style's own
line: `style Tool background=black { when held opacity=0.5 }`. A bare
assignment inside the block belongs on the head line.

## G0027 — `widget` needs a name

`widget LabeledSlider { … }` — the name is the node type instances use.

## G0028 — a widget body has one root

A widget is a fragment with exactly one root node; wrap several parts
in a `Column` or `Layers`.

## G0029 — `anim` needs a name

`anim pop { … }` — `play(pop)` and `transition … anim=pop` call it by
name.

## G0030 — anim defined twice

Two `anim` blocks share a name in one scope; rename one.

## G0031 — `arrangement` needs a name

`arrangement wide` — the name `when wide { … }` blocks pose against.

## G0032 — reserved arrangement name

`base` and `any` are the transition grammar's own words, and a state
word (`held`, `selected`, …) cannot name an arrangement — `when held`
must mean one thing. An arrangement line also declares a NAME and
nothing else; poses go in a `when <name> { … }` block.

## G0033 — arrangement declared twice

The same arrangement name on two lines; delete one.

## G0034 — a transition rule is `A -> B`

A view or node transition names its endpoints (`transition base -> held
duration=0.1`); only the listed keys ride it (duration, easing and its
parameters, anim). A widget's own `transition` line, beside its body,
is its default feel and takes NO endpoints.

Three more forms are refused, because each would build and time nothing:

- a rule written as a block (`transition base -> edit { duration=0.25 }`):
  a rule is one line, and its words go on the line;
- a `screen.` word as an endpoint (`transition any -> screen.landscape
  duration=0.3`): a screen change lands at once;
- `anim=` on a node's rule between two arrangements: an arrangement
  change plays the anim of a top-level rule only (`transition base -> edit
  anim=open`).

## G0035 — misspelled word, with the spelling

A word gogo knows under another spelling (`pressed` → `held`, `max=` →
`capacity=`…). The message says the one to write.

## G0036 — unknown screen word / state

A `when` condition that is no built-in state, declared arrangement,
`screen.` word, or (on a widget) a state its `state` line declares. The
message lists what IS in scope. On a widget instance the block is
parked as a warning so copied files keep building.

## G0037 — `when` needs a state

A `when` head with no condition word.

## G0038 — retired spellings

Forms gogo v1 dropped on purpose: `px` (lengths are epx), `%` (shares
are `fill(n)`), and over-composed `when` conditions. The message names
the replacement.

## G0039 — `alpha(…)` and `@` are for colors

An alpha or a stop's place on a word that takes neither
(`alpha(fill, 0.5)`), or on a `$value` that holds a number
(`spacing=alpha($gap, 0.5)`). Move it to the color it belongs to.

## G0040 — `@pos` / a list where none belongs

A stop position (`white@0.24`) outside `stops=`, or a `[list]` on a
property that takes none. Positions mean nothing off a gradient; lists
go on `cols=`, `areas=`, `stops=`, `border_dash=`, `dash=` and
`window=`.

## G0041 — retired placement words

Godot property names that gogo spells another way: `anchors`,
`offset_*` and `size_flags_*` (placement says it: halign/valign,
width/height, margins), `stretch_mode`/`expand_mode` (`fit=`),
`autowrap_mode` (`wrap=true`) and `texture` (`source=`). The message
names today's word.

## G0044 — node name used twice

Two nodes share a name in one scope; `find`, responses and anims could
target either. Rename one.

## G0045 — `gap` takes one size word

`gap 12` or `gap fill` — nothing else rides the line, and a gap IS the
space: it holds no children.

## G0046 — a reserved word cannot name a node

`base`, `any`, value words and property words cannot be node names —
`transition base -> held` next to a child called `base` would read as
two things. Any other stray word, number or string after the name gets
this code too: a property is `key=value`.

## G0047 — `gap` lives in a Column/Row

A gap is a stack's spacer; in free parents position the box instead.

## G0048 — `gap` needs a size

`gap` alone says nothing — `gap 12` (epx) or `gap fill` (leftover).

## G0049 — an engine's event name — the events are gogo's

`on:pressed=`, `on:value_changed=` and other engines' names on a node
are not events. The events are `activate`, `double_click`, `press`,
`release`, `change`, `edit`, `show`, `hide`, `pointer`, `hover`, `wheel`; the message maps the
old name. On the line that places a widget, `on:` names one of the
widget's signals instead (`Fader volume on:value_changed=VolumeChanged`,
G5005).

## G0050 — action call form

Action calls take exactly one argument (`go(wide)`, `emit(saved)`) —
extras would carry nothing. `toggle(base)` is spelled `go(base)`: base
is home, there is nothing to toggle to.

## G0051 — unknown arrangement in an action

`go(x)` / `toggle(x)` where no `arrangement x` exists. Declare it or
fix the spelling.

## G0052 — not an action

`on:` takes `play(name)`, `go(name)`, `toggle(name)`, `emit(name)` or a
bare handler name for the host. `emit()` with nothing in it is refused:
it names what it raises.

## G0054 — a `when` block sets properties

Inside `when`: `opacity=0.5` or `node.prop = value` — never `$theme`
definitions, never nested nodes. An empty top-level `when s { }` is
refused too (it can never do anything), and two blocks on ONE condition
may not both set the same property — the loser would silently vanish.

A `when` answers a state and sets none. `selected=` in a `when`, and
`value=` in a `when` on a Toggle, are refused: `when held selected=true`
would leave the Button unselected, and `when held value=1` would move a
Toggle's knob while the Toggle stays off. A state changes by a tap, a
key or code; `selected=true` or `value=1` on the node's own line is
where it starts.

## G0055 — `=host` is gone

`width=host` / `height=host` were the Godot addon's words for an axis
the host's code sizes. The host program now sizes a page by the
rectangle it lays it out in, so a size is a number, `fill` or `hug`.

## G0056 — a size is a number, `fill`, `hug`, `fill(n)`

A size key got a word outside the size vocabulary, or a `$value` that is
not a number. (A numeric `$value` is fine: `height=$backBoxHeight`.)

## G0057 — cross-axis alignment word

A property that takes one of a fixed list of words got another: an
alignment word from the other axis (`halign=top`), `visibility=maybe`,
`fit=stretch`. The message lists the words the property takes.

## G0058 — a number key given a non-number

`spacing=big` — the key wants epx. (A numeric `$value` is fine:
`min_width=$rowFont`.) A `$value` that holds a color or a text is
refused like the word itself: `$c = #ff0000` then `spacing=$c`.

## G0059 — a top-level `when` writes `node.prop = value`

View-level poses target nodes by name; a bare `opacity=0.5` there names
nobody.

## G0060 — no slot/node of that name

A response, anim lane or pose targets a name the page does not have.
Inside a widget, body names carry the instance prefix (`inst/label`),
`self` is the widget's root and the body root's own name is an alias
for the instance (`a/root` = `a`). At page scope `self` is the file's
root.

## G0061 — an anim step says when it runs

Every step after the first starts with `and` (alongside the previous)
or `then` (after the whole cluster); the first stands alone.

## G0062 — anim step edges: `after=`, `play`, `each`, `group` misuse

A step of an anim placed or named in a way that cannot play. `after=`
goes on a `group` line and names another named `group` of the same anim
(`group late after=intro { … }`); it stands instead of `and`/`then`,
never beside one, and two groups never wait on each other. A `group`
holds at least one step and its name is used once. `play <name>` names
a declared anim that ends (not `repeat=forever`) and does not play
itself. `each <node>` or `each .Style` names who it drives, never sits
inside another `each`, and its lines are bare (`opacity to=0`). A
`then` cannot wait on an `each … stagger_by=`, a pause (`delay=`) is
never negative, and `key` lines sit inside a property line. `after=` is
a `group` word only: an `each` or a `play` step that should wait on a
group is wrapped in one (`group late after=intro { play pop }`).

## G0063 — anim lane shape

An anim line drives `<node>.<motion word>` — translate.x, translate.y,
scale, scale.x, scale.y, rotate, opacity — or `<node>.<property>` for a
look property (`box.background`, `box.corner_radius`, `box.font_size`)
or a size, a margin or a padding (`box.width`, `box.margin_left`,
`box.padding_top`).
`slot.<name>.<channel>` lanes
belong to a widget's OWN scoped anims. And an anim holds journeys,
never assignments: `box.opacity from=1, to=0, duration=0.2` — a bare
`box.opacity = 0` would snap with no track to play.

## G0064 — an anim lane needs `to=`

A journey without a destination; `from=` is optional (the current value
fills in), `to=` is not.

Two steps that write `from=` on one property and run at the same time are
refused too: the property would start at two values at once. One after
the other is fine, each step starts at its own `from=` (a blink).

## G0065 — `easing=` takes a name

An easing word (`cubic_out`, `bounce_out`, …), not a number. A curve of
your own is `bezier(x1, y1, x2, y2)`, four numbers with `x1` and `x2`
from 0 to 1; it takes no parameter words such as `amplitude=`.

## G0066 — the words of an anim line

An anim's header line takes `repeat=forever` (a one-shot anim just omits
it; there is no repeat count), `speed=` above 0, `duration_each=`,
`easing=` and `autoreverse=`.

A step line takes its own words and nothing else. A word no line reads
would be dropped without a sign, so it is refused:

| Line | Takes |
|------|-------|
| a property line (`box.opacity …`) | `to=`, `from=`, `duration=`, `offset=`, `easing=`, `autoreverse=` |
| a property line with `key` children | `offset=`, `autoreverse=` |
| a `key` line | `t=`, `v=`, `easing=`, `jump=` |
| a `group` | `duration_each=`, `easing=`, `offset=`, `after=`, `autoreverse=` |
| an `each` | `stagger_by=`, `duration_each=`, `easing=`, `offset=`, `autoreverse=` |
| a `play` step | `offset=` |
| a pause | `delay=` |

`repeat=` on a step line gets a pointer to the header: a step plays once
each time the anim runs.

Wrong:

```gogo error=G0066
anim flash {
    badge.opacity from=1, to=0, duration=0.3, repeat=forever
}
View page { Panel badge width=20, height=20 }
```

Fix:

```gogo
anim flash repeat=forever {
    badge.opacity from=1, to=0, duration=0.3
}
View page { Panel badge width=20, height=20 }
```

## G0067 — `a..b` only after `in` on a slot line

Ranges couple a driven slot to its value:
`slot thumb automatic=position by $value in $min..$max`. From the right to
the left, for `position` alone: `in $max..$min`.

## G0068 — `choice` rules

A `Check` never sits inside `choice` (exclusivity is Radio's), and a
bodied Radio/Check draws its own content — `text=` beside a body would
be two labels.

## G0069 — Radio naming / `choice value=` rules

Every Radio in a `choice` has a name (the value is "which one"), a
Radio outside any `choice` has nothing to be exclusive with, and
`value=` on the choice line names one of its Radios, as the file writes
it (in a widget's body too). A choice whose change reaches a handler has
a name: the name names the enum its pick comes as (`choice size
on:change=SizePicked` gives `Size`). A choice holds at most 65,536
Radios and a page at most 65,535 choices: the places a pick carries.

## G0070 — retired event spellings / nested `choice`

Old event words, and a `choice` inside a `choice` (one exclusivity
scope per group).

## G0071 — an asset path carries `res://`

Image and font paths are explicit: `source="res://icons/save.png"`. A
bare file name could be a label or a path — the scheme says which. The
names it is asked of end in `.png`, `.jpg`, `.jpeg`, `.svg`, `.ttf` or
`.otf`.

## G0072 — `on:<event>` fires only on a press surface

`activate`/`press`/`release` live on Button, Check, Toggle, Radio,
ListItem. A List takes `on:activate` only (for the rows it owns); a
Slider takes `on:press`/`on:release` (they bracket its drag) but not
`on:activate`, and so does the root of a widget with a `behavior` line.
`change` on a Radio belongs on the `choice` line. `on:pointer` goes on a
passive box — on a Button or a Slider it would fight the node's own
gestures. So do `on:hover` and `on:wheel`: a Button has its own answer to
the mouse. `on:run_activate` lives on a Label or a Document: a press on
the words of a link of its text (`RichText::push_link`, a Markdown link).
`on:task_toggle` lives there too: a tap on the Check of a task in its
Markdown (`- [ ] buy milk`). `on:drag_out=` is for what can be dragged
away: a tab of a `Tabs`, a row of a `List` or a `Tree`.

## G0073 — `on:pointer`, `on:pointer_multi`, `on:hover` and `on:wheel` need `interactive=true`

Passive boxes are transparent to input, always; the wire alone claims
nothing. Declare the surface: `interactive=true`.

## G0074 — a 1x1 box clips its children (warning)

A written 1x1 size on a box with content is almost always a stray size
arg; the content would be invisible.

## G0075 — `modulate.a` is an engine word

Write `opacity` — the gogo word for the same channel.

## G0076 — a name-list head needs at least one name

`state`, `state_builtin` and `signal` lines declare comma-separated
names; an empty head declares nothing.

## G0077 — the rules of a widget's `signal`, `state`, `state_builtin` and `keys` lines

Each of these lines says something about the widget, and a slip in one
is refused here, with the spelling that builds:

- `signal` lists names, each with at most one type:
  `signal value_changed(f64), drag_started`. A name listed twice is
  refused. So is a signal named like an event (`signal change`,
  `signal press`): `on:change=` on the line that places the widget could
  not say whether it means the signal or the event. Name what happened
  in the widget's own words: `value_changed`, `undo_pressed`.
- `state_builtin` takes the built-in states only: `held`, `hovered`,
  `focused`, `focus_within`, `selected`, `disabled`.
- `state` declares the widget's own words. A built-in's name is refused
  there: `state held` claims a built-in, so declare it
  `state_builtin held`. Another dialect's word for a built-in (`hover`,
  `pressed`, `focus`, `checked`) is answered with the spelling that
  builds: `state_builtin hovered`.
- `keys` claims key groups: `arrows`, `home_end`, `enter`, `space`. Tab
  is never claimable: it is how focus leaves the widget.

## G0078 — a bool key / overlay rules

A true/false key got something else; `reveal_x=` or `reveal_y=` got a
number outside 0..1; `overlay=true` sits beside `visibility=space_only`;
or an `overlay` box's `fill` axis sits under a hug parent that nothing
sizes.

## G0079 — unknown unit on a number

Numbers take `epx` (the default — just write the number). `px` and `%`
are read as units too: `px` is retired (G0038); `%` is retired as a
length (G0038) and lives on in `key_unit=5%` and in an anim's
`translate.x`/`translate.y` values (`to=100%`). Anything else is a typo.

## G0081 — `live()` and `bind()` are gone

Both wrapped a widget's value so that a label would follow it. A
`$value` follows by itself now, on any property: write
`Label text=$value`, not `Label text=live($value)`. To pick how a shown
number is rounded, write `text=round($value, 1)`. The message names the
spelling to write.

## G0082 — the `behavior` line

`behavior <name> by $value in $min..$max, step=$step, key_unit=5%`
names the input behavior that answers a widget (GP52/GP53): gogo's
`slider` and `toggle`, or a behavior the host registered
(`CompileOptions::behaviors` + `Input::register`) — an unknown name
lists every behavior the build knows. The wiring is spelled in full;
`step=` and `key_unit=` are positive (`key_unit` in value units or `%`
of the range); every slot the behavior reads must be a `slot` in the
body (`slider`: track; `toggle`: track and thumb); one `behavior` line
per widget; and the behavior OWNS the key groups its spec lists
(`slider`: arrows, home_end; `toggle`: all four) — a `keys` claim on
one is a second owner, refused. The Godot addon's `script "x.gd"` line
is refused here too, naming `behavior` (a line dropped without a word
would leave taps on the widget doing nothing).

## G0083 — a `when` response reads the widget's `$value`

In a widget that declares `$value`, the value moves while the page runs:
a drag, a key, the widget's code or the page's code writes it, and a
property that reads it on a node line follows
(`Rectangle opacity=$value`). A `when` response is different: it is one
fixed value, held while its state is on, so it cannot follow.
`when hovered opacity=$value` would keep the number the widget started
with and look right until the value moved, so it is refused.

Write the property on the node line and it follows. A `$param` that is
not the widget's value never changes after the build, and stays legal
in a `when`.

Wrong:

```gogo error=G0083
widget Dimmer $value=0.5, $min=0, $max=1 {
    behavior slider by $value in $min..$max
    state_builtin focused, held
    Layers width=100, height=20 {
        slot track width=fill, height=fill { Rectangle color=#333333FF }
        Rectangle glow color=white {
            when held opacity=$value
        }
    }
}

View v { Dimmer d }
```

Right:

```gogo
widget Dimmer $value=0.5, $min=0, $max=1 {
    behavior slider by $value in $min..$max
    state_builtin focused, held
    Layers width=100, height=20 {
        slot track width=fill, height=fill { Rectangle color=#333333FF }
        Rectangle glow color=white, opacity=$value
    }
}

View v { Dimmer d }
```

## G0084 — `on:show` and `on:hide` take `play(…)` only

`on:show` and `on:hide` are hooks, not events: when a node shows or
hides, gogo plays the anim the hook names, and that is all it does. No
event leaves for the host and no arrangement flips. So
`on:show=go(edit)`, `on:show=toggle(edit)`, `on:show=emit(Shown)` and a
handler name (`on:show=Shown`) would sit on the line and never run, and
they are refused.

The code that shows a node already knows it did: run the handler's work
where the host calls `rt.show(…)`, or where it sets the state that shows
the node.

Wrong:

```gogo error=G0084
View page {
    Panel sheet width=200, height=100, on:show=Opened
}
```

Right:

```gogo
anim appear { sheet.opacity from=0, to=1, duration=0.2 }
View page {
    Panel sheet width=200, height=100, on:show=play(appear)
}
```

## G0085 — a call gogo does not have

The calls a value takes are few, and each has its place:

- `round(number, step)` on a number.
- `fill(n)` and `hug(n)` where a size is written: `width=`, `height=`,
  the floors and caps, an entry of `cols=`, `row_height=`.
- `arc(…)` and `angle(…)` on a slot's `automatic=`.
- The actions on an `on:` word: `play(name)`, `go(name)`,
  `toggle(name)`, `emit(name)` (a wrong one there is G0052).

Any other name would be stored and read by nothing: the line would
build and draw nothing. A size call where no size goes
(`opacity=fill(2)`) is refused too.

Wrong:

```gogo error=G0085
View page {
    Label title text=upper("hello")
}
```

Fix:

```gogo
View page {
    Label title text="HELLO"
}
```

## G0086 — `on:pointer=` and `on:pointer_multi=` on one node

A box takes fingers one of two ways. `on:pointer=` takes one finger at a
time: a second finger on the box does nothing. `on:pointer_multi=` takes
every finger that lands on the box, each with a press of its own. With
both on one node, a second finger would be dropped by one line and taken
by the other, so a node writes one of them.

Wrong:

```gogo error=G0086
View page {
    Panel ground width=200, height=200, interactive=true,
        on:pointer=drag, on:pointer_multi=pinch
}
```

Fix (one handler hears every finger; the sample's finger id says which):

```gogo
View page {
    Panel ground width=200, height=200, interactive=true,
        on:pointer_multi=ground_fingers
}
```

## G0087 — `on:arrangement_settled=` off a root line, or where no arrangement is declared

`on:arrangement_settled=` says a flip of an arrangement has landed. An
arrangement belongs to a widget or to a page, and to no node inside: the
root line of a widget's body hears that widget's own arrangement, a
page's root line hears the page's. On any other line the event would
never come. The same holds on a root whose widget or file declares no
arrangement: nothing there ever flips.

Wrong (the box is no root):

```gogo error=G0087
arrangement wide
when wide { box.width = 200 }
View page {
    Rectangle box width=100, height=10, color=#FFFFFF,
        on:arrangement_settled=BoxSettled
}
```

Fix (the page's root hears the page's arrangement):

```gogo
arrangement wide
when wide { box.width = 200 }
View page on:arrangement_settled=PageSettled {
    Rectangle box width=100, height=10, color=#FFFFFF
}
```

A page that wants to know when a widget's flip has landed does not write
the word on the line that places the widget (G5005): the widget's root
raises a signal (`on:arrangement_settled=emit(landed)`), and that line
wires it (`on:landed=SwitchLanded`).

## G0088 — `mouse_buttons=` with no `on:pointer=` on the node

`mouse_buttons=any` lets the right and the middle button of the mouse
into a box's `on:pointer=` (or `on:pointer_multi=`) code. A control takes
the primary button alone whatever it says, so on a node with no such
wire the word would do nothing.

Wrong:

```gogo error=G0088
View page {
    Panel ground width=200, height=200, interactive=true,
        mouse_buttons=any
}
```

Fix (the box's code hears every button, and reads which are down):

```gogo
View page {
    Panel ground width=200, height=200, interactive=true,
        on:pointer=ground_pressed, mouse_buttons=any
}
```

## G0089 — more quotes in a row than opened the string

A string opened with three quotes ends at three quotes in a row, and
fewer are text. Four in a row can be read two ways: three that end it
after a quote of text, or four of text. gogo guesses neither.

Wrong (the quote after "hi" touches the three that end the string):

```gogo error=G0089
View page {
    Label quote text="""She said "hi""""
}
```

Fix (that quote written as an escape):

```gogo
View page {
    Label quote text="""She said "hi\""""
}
```

Four quotes in a row inside the text, away from its end, take a string
opened and closed with five.

## G0090 — a touch margin under zero, or on a box that takes no input

`touch_margin=7` grows the place a box takes the mouse and a finger, 7
past its rectangle on every side. Two lines would build and do nothing.

A margin under zero reads as no margin. A control that takes the mouse
in a smaller place is a smaller box, with what it shows drawn past it.

Wrong:

```gogo error=G0090
View page {
    Button save text="Save", touch_margin=-4
}
```

A margin on a box that takes no input has no place to grow.

Wrong:

```gogo error=G0090
View page {
    Label title text="Save", touch_margin=7
}
```

Fix (the word on the control, or on a box that says it takes input):

```gogo
View page {
    Button save text="Save", touch_margin=7
    Panel ground width=200, height=200, interactive=true, touch_margin=7
}
```


## G0091 — a calculation where nothing reads one

`150 * $item.index` is a calculation: numbers with `+`, `-`, `*`, `/`
and parentheses between them. A step of an anim reads one, in its
`from=`, `to=` and `offset=`. Any other property takes a written
number.

A calculation takes written numbers, `$` values that hold a number, and
the numbers of the item an `each` line names. A word (`current`) and a
color are no numbers. A theme's number is read when the program is
built, as the default theme has it.

Wrong:

```gogo error=G0091
View page {
    Row tools spacing=4 * 2
}
```

## G1002 — grid track bookkeeping

The row form must square with `cols=`: a `row { }` covers no more
tracks than `cols=` declares (a `skip` covers one; a short row leaves
its last tracks empty), spans reach only declared tracks, weights ride
tracks not cells, and structure words never come from a style.

Wrong:

```gogo error=G1002
Grid form cols=[hug, fill] {
    row { Label a text="Size"; Slider b; Label c text="px" }   // three cells, two tracks
}
```

Fix:

```gogo
Grid form cols=[hug, fill, hug] {
    row { Label a text="Size"; Slider b; Label c text="px" }
}
```

## G1003 — areas-form rules

`areas=` strings draw the lattice: every row string lists one word per
track, a name marks a RECTANGLE (no L-shapes), `.` is a hole, `:
height` after a row string sizes it, and each named area binds one
child by name. The areas and row forms never mix in one Grid.

Wrong:

```gogo error=G1003
Grid shell cols=[80, fill],
     areas=["header header : 60",
            "nav    header : fill"] {      // `header` is an L, not a rectangle
    Panel header { }
    Column nav { }
}
```

## G1004 — `wrap=true` with no width to wrap at (lint)

A wrapping label whose width nothing determines never wraps
(`width=hug` measures the text on one line), or wraps at about one word
when the boxes above it size to their content. Give it `width=fill`, a
number or a `max_width`; in the second case give the boxes above it a
width too. A sized box around a `width=hug` label does not help.

Warns:

```gogo warning=G1004
Layers {
    Label note text="a long line of text that should wrap", wrap=true, width=hug
}
```

Fix:

```gogo
Layers {
    Label note text="a long line of text that should wrap", wrap=true, width=hug, max_width=200
}
```

## G1006 — both margins and an exact size over-constrain the axis

`width=200, margin_left=10, margin_right=10` says three things about
one axis; the box cannot honor them all. Drop one. The same holds for
`height=` with `margin_top=` and `margin_bottom=`, and for `margin=N`
beside an exact size on a side with no alignment (the shorthand writes
both margins there).

## G1010 — `height=fill` but no row takes the leftover (lint)

A Grid told to fill whose rows are all content-sized leaves dead space;
give a row the leftover (`: fill`) or hug the Grid.

## G1011 — an aligned axis with `fill` leaves nothing to position

`halign=center, width=fill` (or `valign=center, height=fill`) — a
filling box has no room to be centered in. Use `hug`, or cap the fill
(`max_width=`, `max_height=`). `left`/`right` with `fill` are not
refused.

## G1013 — a floor above its cap

`min_width` above `max_width`, or `min_height` above `max_height`: the
floor is above the ceiling; no size satisfies both.

## G1014 — a margin on a child of a box that places its children

A Column, Row, Choice, Flow, Grid or Tiles deals each child its place,
and so does a List with its rows: a margin on such a child is taken and
moves nothing, posed or declared. Space the children with `spacing=` on
the parent or a `gap` line between them, or give the parent `padding=`.
The one body of a `Scroll` is not such a child: a margin insets it and
scrolls with it. The same rule refuses `margin=` in a pose (a pose moves
one edge at a time — write `margin_left=`/…) and placement words under
an input state's `when` (placement answers the view's conditions —
`when <arrangement>`, `when screen.*`; a held box re-anchoring would
fight the finger).

## G1015 — a seat declaration's shape

`seat name` declares a named, empty socket: it needs a name (`home` is
taken — in a seat move it means the node's declared home) and holds no
children, only what a `when` moves into it. Size words on the seat line
size the socket (`seat socket width=200`).

## G1016 — a seat move's rules

`when <state> { node.seat = seatName }` at view level moves a node into
a DECLARED seat: the target must be a seat, a node cannot move into its
own subtree, one occupant per seat, one writer per node, and the
declared home is where it rests.

## G1017 — `aspect=` contract

`aspect=` relates the two axes, so one axis drives and the other is
derived (both `fill` is fine: the box is the largest of that ratio that
fits): two written numbers leave nothing to derive (the ratio IS the
second size), a hug axis is content-sized, a `max_*` cap would break the
ratio, and a stack/grid parent owns both axes (aspect needs a free
parent — Layers, View, Panel). A floor on the side the ratio works out
(`width=100, aspect=2, min_height=80`) is never read: put it on the side
that drives the ratio. The ratio is positive width/height;
`aspect=natural` follows the shape of a picture, so it goes on an Image
or a `Surface draw=picture` only.

## G1018 — a List's or a Document's cap rides its hug

`max_height=` on a List bounds `height=hug` (the box grows with its
rows to the cap, then scrolls); on any other height the cap would fight
the viewport. A `layout Row` strip runs sideways: its cap is
`max_width=` on `width=hug`.

A Document grows with its words the same way, and its hug needs the
cap: a Document holds texts of megabytes, and with no cap its whole
text would be laid out at once, as a Label's is.

Wrong:

```gogo error=G1018
View page {
    Document note width=fill, height=hug
}
```

Fix:

```gogo
View page {
    Document note width=fill, height=hug, max_height=200,
        text=rich"As tall as **its words**, and no taller than 200."
}
```

## G1019 — a floor or a cap beside an exact size for the same side

`width=100, min_width=200` on one line: an exact width is the width, so
the floor says nothing or contradicts it. `width=100, max_width=40`: the
cap is never read. Drop one of the two; a box that takes the room it is
given up to 40 is `width=fill, max_width=40`. The same holds for the
height, for `size=` and a bare `100x40`, and for `min_size=`.

Wrong:

```gogo error=G1019
Rectangle bar width=100, min_width=200
```

Two forms build, because there the second word has a job. A `when` that
writes that size on the node: the floor and the cap bound what the
`when` asks for. And words from different lines: a style or a widget's
body that carries `min_size=48x48`, used on a line that writes
`20x20` — the floor holds, in every parent.

```gogo
arrangement small
when small { bar.width = 20 }
Rectangle bar width=100, min_width=40
```

## G1020 — a Scroll that is 0 long on a side it pans, or that can never reach what it cuts

Three Scrolls that build nothing usable. A side that pans and hugs with
no cap (`allow=vertical, height=hug`, or an aligned side with no size
word): a side that pans asks its parent for no room, so the Scroll is 0
long there — write `height=fill`, a number, or `height=hug,
max_height=300`. A side that a cap cuts while `allow=` leaves it out
(`allow=horizontal, height=hug, max_height=300`): what lies past the cap
cannot be reached — name the side in `allow=`, or drop `allow=`. And
`height=hug, max_height=fill`: that side grows with its content, past
its parent, and never scrolls — write `height=fill`, or cap at a number.

Wrong:

```gogo error=G1020
Scroll page allow=vertical, height=hug {
    Column { Label text="row" }
}
```

## G1021 — a Scroll that pans no way never scrolls (warning)

A Scroll with no `allow=` pans down only, and a height that hugs its
content leaves nothing to scroll there: `Scroll width=fill, height=hug`
is a plain box. Give it a height (`height=fill`, a number, or
`height=hug, max_height=300`), or name the side it pans: a strip that
pans sideways is `allow=horizontal`.

## G1022 — `valign=baseline` out of a Row or a Toolbar, or on a box that holds boxes

`valign=baseline` stands the letters of a Row's or a Toolbar's boxes on one
line, whatever their font sizes. A box out of both has no neighbours to share
a line with, and a box that holds boxes (a Row, a Column, a Panel, a Button
with a body and no `text=`) has no letters of its own: put the word on the
texts themselves, in one Row. A picture or a plain shape may say it: it stands
with its bottom on the line.

Wrong:

```gogo error=G1022
View page {
    Column names {
        Label title text="Boss fight", font_size=20, valign=baseline
        Label status text="busy", font_size=12, valign=baseline
    }
}
```

Fix: the two in a Row.

```gogo
View page {
    Row names spacing=8 {
        Label title text="Boss fight", font_size=20, valign=baseline
        Label status text="busy", font_size=12, valign=baseline
    }
}
```

## G1023 — `scrollbar_side=` names the side of a scroll bar the box never has

`top` and `bottom` place the bar that goes sideways, `left` and `right` the
one that goes down. A Tree scrolls down only, and so does a Scroll with no
`allow=`: a bar at their top would never show.

Wrong:

```gogo error=G1023
View page {
    Scroll strip height=60, scrollbar_side=top {
        Row { Label text="wider than its box" }
    }
}
```

Fix: say that it scrolls sideways.

```gogo
View page {
    Scroll strip height=60, allow=horizontal, scrollbar_side=top {
        Row { Label text="wider than its box" }
    }
}
```

## G1024 — a box is larger than the room its parent has (warning)

A padding and a border take their room inside a box's written size. This
button is 32 wide, and its padding of 8 and its border of 1 on each side
leave 14: a picture of 16 does not fit. It hangs over the padding, and past
the button's edge it is cut.

Warns:

```gogo warning=G1024
Button down 32x32, padding=8, border_thickness=1 {
    Image arrow source="res://down.svg", 16x16
}
```

Fix: less padding, or a larger button. With both sizes written, no padding is
needed: what a button holds is in its middle.

```gogo
Button down 32x32, border_thickness=1 {
    Image arrow source="res://down.svg", 16x16
}
```

A box that is to hang out of its parent says so with `overlay=true` or a
negative margin, and a parent that is to cut says `clip_contents=true`: no
warning then.

## G2001 — unknown property

No kind takes this word. The message suggests the nearest real one, or
names the gogo word for a XAML or Godot spelling (`foreground=`,
`visible=`, `mouse_filter=`).

Wrong:

```gogo error=G2001
Label title text="Hello", no_such_word=1
```

## G2002 — a gogo word on a kind that does not take it

The word exists but not HERE: a Grid cell word off its lattice, a
`Scroll`-only word on a box, `color=` on a Label. The message names
where it belongs. (A XAML or Godot spelling that is no gogo word at
all, such as `foreground=` or `visible=`, is G2001.)

Some words belong to a kind's neighbours and not to the kind:

- `clip_text=` on a Button, a Check, a Radio or a Toggle. Their own text
  folds with `wrap=true`; text that is cut is a Label's
  (`Button { Label text="…", clip_text=end }`).
- `wrap=`, `clip_text=`, `horizontal_alignment=` and
  `vertical_alignment=` on an Input. An Input shows one line of text
  that starts at its left edge.
- `value=` on an Input. The field's text is `text=`.
- `valign=`, `aspect=` and `overlay=` on a ListItem. A List places its
  rows itself (a margin on a row is G1014).
- `disabled_opacity=` on any node's line. It is page-wide and has one
  home, the top `theme { }` block.
- `background=` or `color=` on a seat, a Grid's `row` or a `choice`.
  They draw nothing of their own.
- `toggle=` on anything but a Button.

Wrong:

```gogo error=G2002
Label title text="Hello", color=red        // a Label's text color is font_color=
```

Fix:

```gogo
Label title text="Hello", font_color=red
```

## G2003 — a one-stop gradient renders as a solid

One color is a `Rectangle color=…` — the message spells the rewrite.

Wrong:

```gogo error=G2003
Gradient veil stops=[blue]
```

Fix:

```gogo
Rectangle veil color=blue
```

## G2004 — invisible pigment

A hex color whose ALPHA channel reads zero because an `#AARRGGBB` paste
put alpha first (gogo is `#RRGGBBAA`, alpha LAST). The box would be
invisible with no other symptom. The compiler checks `background=` and
`border_color=` outside a `when`; other color words are not checked.

Wrong:

```gogo error=G2004
Panel scrim background=#FFFFFF00 { Label a text="x" }   // white, alpha 00: nothing shows
```

Fix:

```gogo
Panel scrim background=#FFFF00FF { Label a text="x" }   // the XAML paste #FFFFFF00, alpha moved LAST
```

## G2005 — `stops=` takes the gradient's color list

`stops=[white, black]` spaces evenly; `@positions` pin entries and are
all-or-none, never decreasing. A `when` or an anim line that writes a
stop (`g.stop_3_color`) names a stop the list declares: stop 3 of a
two-stop gradient is refused.

Two words are written LIVE (in a `when`, an anim, or from code) and
never on a node's line: a Gradient's `stop_<n>_color` / `stop_<n>_offset`
(the line says `stops=`), and a fill's `color.a` (the line puts the
alpha in the color: `color=black/0.5`, `color=#00000080`).

## G2006 — `transparent` in `stops=`

A stop is written as a color with its alpha: `white/0`, or the next
stop's color (`red/0`). Stops mix premultiplied, so a stop at alpha 0
adds no color of its own and each of these fades the same. The word
`transparent` stays refused all the same: it names no color, and a stop
that names one says the same thing however stops are mixed.

## G2007 — the word is not a color

A color position got a non-color word (or a `$ref@pos` whose ref is
not a color). The message suggests the nearest palette word.

## G2008 — a variant-flipping color inside `stops=`

`surface`, `text` and the other mode words carry a light and a dark
half; a gradient stop bakes ONE color. Write the hex you mean (the
light half still lands so the shape survives while you fix it).


## G2009 — `border_dash=` / `dash=` takes dash/gap lengths

`border_dash=[4, 1]`: a non-empty list of positive numbers in
`border_thickness` units (WPF StrokeDashArray — `4 1` at a 1-epx border is
4-epx dashes and 1-epx gaps; an odd list repeats to even out). A bare
number, an empty list, or a non-positive entry is this error. On a Circle
the lengths run along the ring, clockwise from the top. An Arc's `dash=`
takes the same list in `thickness` units along its sweep.

## G2010 — `window=` takes the texture rectangle

`window=[left, top, width, height]` on an Image: four numbers in the
texture's own pixels, the corner at or past 0 and a positive size. A
bare number, a short list, a negative corner or a zero size is this
error — such a window would draw nothing and say nothing.

## G2011 — an `atlas` line's shape

An `atlas` line names one picture and says how to cut it. It sits at the
top of a file (never inside a node), has one plain name, takes the picture
by `source="res://….png"` or a packer's export by `from="res://….json"`
(one of the two), and its words are `cell=`, `edge=`, the `edge_left`
/ `edge_top` / `edge_right` / `edge_bottom` family and `release=unused`
(G2020). Its block holds only
`slice` lines; a grid (`cell=`) has no block.

Wrong: `atlas icons cell=48x48` · Fix: `atlas icons source="res://icons.png", cell=48x48`

## G2012 — an atlas picture or file the build cannot read

An atlas reads its picture's size from the file header (and `from=`
reads the JSON), so the file must exist, sit outside any `.ignore`
fence, and be a PNG or JPEG. A standalone compile (a test, a tool)
needs `CompileOptions::assets` to read files; `build_pages` passes one.
A hot reload of a built program reads no picture: it takes each atlas
as the program was built with it (G2022).

## G2013 — `cell=` does not divide the picture

A grid's squares must tile the picture exactly: a 480x720 picture cuts
into 80x80 squares (6 by 9), not 80x70. `cell=` is one square's size in
whole picture pixels.

## G2014 — a `slice` line's place

`slice play x=0, y=0, size=48x48`: the slice's top-left corner and size
in whole picture pixels, inside the picture. Each slice name appears
once in its atlas.

## G2015 — `edge=` bands

`edge=12` keeps the outer 12 picture pixels of each side at their own
size while the rest stretches (a 9-slice). The numbers are whole pixels,
and left + right (and top + bottom) must leave a middle to stretch. On a
named atlas `edge=` goes on the `slice` lines; on an import it goes on a
`slice <name> edge=…` line in the block; a slice the packer trimmed
cannot take it (turn trimming off for that sprite).

## G2016 — `source=` names no such atlas, slice or cell

`source=animals[12]` picks cell 12 of the grid atlas `animals`,
`source=toolbar.play` the slice `play`, `source=bubble` a whole-picture
atlas. The atlas must be declared (in this file or a `uses` file), the
cell number inside the grid, the slice name one the atlas has. A quoted
`"res://…"` path shows a whole picture without any atlas.

## G2017 — a packer's JSON import that gogo cannot use

`from=` reads the TexturePacker "JSON (Hash)" or "JSON (Array)" layout
(also written by Free Texture Packer, ShoeBox and Aseprite). The message
says what is wrong: the file does not parse, has no `frames` or
`meta.image`, a frame is rotated (turn rotation off in the packer), two
file names become the same gogo name, a frame lies outside the picture,
or the picture changed size since the export (export again).

## G2018 — `window=` / `fit=` on an Image showing an atlas slice

A slice is already a part of its picture, so `window=` has nothing left
to choose — declare a smaller slice instead. A 9-slice (a slice with
`edge=`) always fills its Image's rectangle, so `fit=` does nothing on
it.

## G2019 — one atlas name declared twice with different slices

Atlas names are one namespace for the whole build (like translation
keys), because code reaches them as `atlas::NAME`. The same `uses` file
under two pages is fine; two different `atlas icons` lines are not —
rename one.

## G2020 — `release=` it cannot use

`release=unused` lets the app free a built-in picture while no page shows
it, and decode it again when one does. It takes only the word `unused`,
and it goes where the picture is declared:

```gogo partial
atlas stars source="res://assets/Images/Stickers/Stars.jpg", cell=80x80, release=unused
Image hero source="res://assets/big.jpg", release=unused
```

An Image showing an atlas slice (`source=stars[3]`) declares nothing —
put the word on the `atlas` line. A picture the program's code hands
over is in a `Surface`, which takes no `release=`: it has no file to
decode again, and the code that made it frees it.

## G2021 — a picture not in this build (hot reload)

A dev build reloads a `.gogo` file while the app runs, but the pictures it
can show were embedded when the app was built. A `source=` naming a file
the build never saw has no pixels to show, so the reload is refused at
that line. Rebuild the app once; from then on the picture reloads like
any other value. The compile-time switch is
`CompileOptions::refuse_new_keys_and_pictures` (`gogo_ui::reload`).

## G2022 — an `atlas` line that is not the build's (hot reload)

An atlas is cut when the app is built: the build reads the picture's
size, numbers the slices and writes those numbers into the code
(`atlas::STARS[3]`). A reload cannot number them again, so it takes every
atlas as built. An `atlas` line that says something else than it did at
build time, or one the build never saw, is refused at its line. Rebuild
once; from then on the page reloads again. The rest of a page with
atlases reloads like any other.

## G2023 — an Image's `source=` names no picture file

An Image shows a picture file (`res://…`) or an atlas slice. A name that
is no file used to make an Image show what the program's code draws, and
nothing on the line said so. A box that code fills is a `Surface`:
`draw=picture` for one picture the code hands over
(`Runtime::set_picture`).

Wrong:

```gogo error=G2023
View page {
    Image preview 240x80, source="preview://brush", fit=distort
}
```

Fix:

```gogo
View page {
    Surface preview 240x80, draw=picture, fit=distort
}
```

An Image whose file the code picks while the program runs writes
`source=""` (no picture yet), and the code writes the file's key.

## G2024 — a Button's autorepeat written in part

A Button that repeats while held needs its whole pace on its line: the
wait before the first repeat (`autorepeat_after_sec=`), how many repeats
come a second (`autorepeat_per_sec=`), and, when that pace speeds up
(`[from, to]`), how long the speed-up takes (`autorepeat_speed_up_sec=`).
An `on:autorepeat=` line hears the repeats. A part missing would build a
Button that never repeats, or repeats with nobody hearing it. The words are
read when the finger lands, so a `when` response cannot change them.

Wrong:

```gogo error=G2024
View page {
    Button undo text="Undo", on:press=Step, on:autorepeat=Step,
        autorepeat_after_sec=0.225, autorepeat_per_sec=[5, 30]
}
```

Fix:

```gogo
View page {
    Button undo text="Undo", on:press=Step, on:autorepeat=Step,
        autorepeat_after_sec=0.225, autorepeat_per_sec=[5, 30],
        autorepeat_speed_up_sec=0.9
}
```

One `autorepeat_per_sec=` number keeps the pace even and takes no
`autorepeat_speed_up_sec=`.

## G2025 — `rich"…"` anywhere but the own `text=` of a Label or a Document

`rich` before a string makes it a text with marks: `**bold**`,
`*italic*`, `[words](name)` and `{$value}`. A Label shows one, from the
`text=` on its own line, and a Document a whole page of Markdown. A
Button's text, a page value, a style or a `when` takes a plain string: a
style or a `when` that swapped a sentence would swap its names and looks
under it.

Wrong:

```gogo error=G2025
View page {
    Button save text=rich"Save **now**"
}
```

Fix (the Button's text plain, or the sentence on a Label):

```gogo
View page {
    Label saved text=rich"Saved **now**"
}
```

## G2026 — a sentence that does not read

Every mark letter in a rich string is a mark: `**` and `*` open and end
bold and italic, `[` and `]` hold words a `Run` gives a format or a link
gives an address, `{` and `}` hold a place, and in a text with Markdown's
blocks `` ` `` holds code. A mark with no end, or a letter that marks
nothing (a star beside a space, in "2 * 3"), does not read: Markdown
opens a mark right before a word and ends it right after one. A letter
meant as itself is escaped: `\*`, `\[`, `\]`, `\{`, `\}`, or any other
punctuation, as in Markdown. A Document's text is Markdown as a `.md` file
has it: a star that marks nothing is a star there, and a new line is one in
the text, between three quotes, not `\n`.

Wrong:

```gogo error=G2026
View page {
    Label sum text=rich"2 * 3 is **six"
}
```

Fix:

```gogo
View page {
    Label sum text=rich"2 \* 3 is **six**"
}
```

A picture in a file's text is one the build holds, `res://…`: the build
puts its file into the program. A file's or the web's picture is not
known when the program is built; code shows it, with `set_markdown_in`.

Wrong:

```gogo error=G2026
View page {
    Label trip text=rich"""# Our trip

![The lake](https://example.com/lake.jpg)"""
}
```

Fix:

```gogo
View page {
    Label trip text=rich"""# Our trip

![The lake](res://assets/lake.jpg)"""
}
```

## G2027 — `[…](name)` names no `Run` of the Label

`[words](docs)` gives its words the format of the `Run` named `docs`,
written inside the Label. With no such `Run` the words would have no
look to take.

Wrong:

```gogo error=G2027
View page {
    Label saved text=rich"Saved in [your docs](docs)"
}
```

Fix:

```gogo
View page {
    Label saved text=rich"Saved in [your docs](docs)" {
        Run docs font_color=#2060FF, underline=true
    }
}
```

## G2028 — a `Run` with no name, outside a Label, in a Document, holding a child, or naming no words

A `Run` is a format on a sentence's words: `font=`, `font_size=`,
`font_color=`, `background=`, `bold=`, `italic=` and `underline=`. It
sits inside the Label whose sentence names it with `[words](name)`, and
it holds nothing; it takes no room and draws nothing of its own. A `Run`
the sentence does not name would give no words its format.

Wrong:

```gogo error=G2028
View page {
    Label saved text=rich"Saved in your docs" {
        Run docs font_color=#2060FF
    }
}
```

Fix (the sentence names the words):

```gogo
View page {
    Label saved text=rich"Saved in [your docs](docs)" {
        Run docs font_color=#2060FF
    }
}
```

A `Run` named for a part of a text (`Run h2`, `Run link`) is refused
the same way when the text marks no words for it: the look of every
heading, piece of code, link and quote is the text theme's. A Document
takes no `Run` at all: code writes its text, which marks no words for
one.

Wrong:

```gogo error=G2028
View page {
    Label help text=rich"""
            ## Saving
            Press **Save**.
        """ {
        Run h2 font_size=22
    }
}
```

Fix (a text theme gives every `h2` its look):

```gogo
text_theme Help {
    h2 font_size=22
}

View page {
    Label help text_theme=Help, text=rich"""
            ## Saving
            Press **Save**.
        """
}
```

## G2029 — a sentence's `{name}` names no child of its Label

`{name}` lays the Label's child `name` into the sentence's line: a
picture, a Button or a widget between the words. With no child of that
name, the line has nothing to lay there. A value's text is `{$name}`,
with a dollar sign.

Wrong:

```gogo error=G2029
View page {
    Label saved text=rich"Saved {done}" {
        Rectangle check 12x12, color=#40C057
    }
}
```

Fix:

```gogo
View page {
    Label saved text=rich"Saved {done}" {
        Rectangle done 12x12, color=#40C057
    }
}
```

## G2030 — `{$name}` names a value that holds no text

`{$name}` shows a value's text in the sentence: a page value
(`$file_name = "notes.md"` at the top of the file) or a parameter of the
widget the Label is in. A number or a color has no words to show.

Wrong:

```gogo error=G2030
$count = 3
View page {
    Label files text=rich"{$count} files"
}
```

Fix (a page value that holds text; code writes it with
`Runtime::set_theme_text`):

```gogo
$count = "3"
View page {
    Label files text=rich"{$count} files"
}
```

## G2031 — a sentence in a row of a `repeat`

The rows of a `repeat` share their line's words, so a sentence written in
a row would show the first row's words and values in every row. This
build does not do it yet. Code writes a row's rich text instead
(`Runtime::set_rich`), or the row shows plain text.

Wrong:

```gogo error=G2031
View page {
    Column todo {
        repeat tasks by $item.id {
            Label title text=rich"**Due** today"/dueToday
        }
    }
}
```

Fix:

```gogo
View page {
    Column todo {
        repeat tasks by $item.id {
            Label title text="Due today"/dueToday
        }
    }
}
```

## G2033 — a box in a Label's line with `fill`

A box in a line takes its own size: a line has no room to share before
its words are laid out, so `fill` has nothing to fill. Give the box a
size, or let it hug what it holds. Every child of a Label is a box in
its line, whoever writes the text: a sentence's `{name}` places it, and
so does code's `RichText::push_box`.

Wrong:

```gogo error=G2033
View page {
    Label saved text=rich"Saved {done}" {
        Rectangle done width=fill, height=12, color=#40C057
    }
}
```

Fix:

```gogo
View page {
    Label saved text=rich"Saved {done}" {
        Rectangle done 12x12, color=#40C057
    }
}
```

## G2034 — a box in a Label's line with `valign=top` or `bottom`

A box in a line sits on the line's baseline, as a letter does, or with
`valign=center` in the middle of the small letters. A line has no top
or bottom for it until its words are laid out.

Wrong:

```gogo error=G2034
View page {
    Label saved text=rich"Saved {done}" {
        Rectangle done 12x12, valign=top, color=#40C057
    }
}
```

Fix:

```gogo
View page {
    Label saved text=rich"Saved {done}" {
        Rectangle done 12x12, valign=center, color=#40C057
    }
}
```

## G2035 — a box a sentence writes more than once that can be pressed

A picture can sit at several places in one sentence: the build makes a
copy of it for each place after the first. A box that can be pressed or
focused, or that a `when` or an `on:` line changes, cannot: a press or a
hover on one place would show on that place alone, and code's handler
could not tell which was pressed. Give each place its own child.

Wrong:

```gogo error=G2035
View page {
    Label saved text=rich"{undo} to go back, {undo} again for more" {
        Button undo text="Undo", on:activate=undoOnce
    }
}
```

Fix:

```gogo
View page {
    Label saved text=rich"{undo} to go back, {undoMore} again for more" {
        Button undo text="Undo", on:activate=undoOnce
        Button undoMore text="Undo", on:activate=undoOnce
    }
}
```

## G2036 — a child of a sentence's Label that the sentence does not name

A Label whose text is a sentence lays its children into its words where
`{name}` says, and its `Run`s give words their formats. A child the
sentence does not name has no place: write `{name}` where it sits, or
move it beside the Label.

Wrong:

```gogo error=G2036
View page {
    Label saved text=rich"Saved" {
        Rectangle done 12x12, color=#40C057
    }
}
```

Fix:

```gogo
View page {
    Label saved text=rich"Saved {done}" {
        Rectangle done 12x12, color=#40C057
    }
}
```

## G2038 — a text with more of Markdown than a sentence, in a program with no `markdown` feature

A rich string with Markdown's blocks (a heading, a list, a quote, code,
two paragraphs) is read by Markdown's reader, behind gogo's `markdown`
feature. A program that turned the feature off
(`default-features = false`) does not build such a text. For a Label on
line 2 of `page.gogo` that holds one:

```text
page.gogo:2: error G2038: this text has more of Markdown than a sentence (a heading, a list, two paragraphs, `` `code` ``) — gogo reads it with its `markdown` feature, which this program turned off; turn the feature on, or write a sentence
```

Fix: turn the feature on (`features = ["markdown"]`), or write the text
as sentences, one Label each.

## G2039 — `unused_keys_to=` names no List or Tree of the page

`unused_keys_to=` on an Input sends the keys the field does not use (Up,
Down, Page Up, Page Down) to a List or a Tree, which picks its rows by
them. The word names that List or Tree, as a `when` line names a box: in
a widget's body, a box of the same body. A name that is no box, a box of
another kind, a name in quotes, and the word in a `when` (the keys would
go one place or another as a state comes and goes) do not build.

Wrong:

```gogo error=G2039
View page {
    Column {
        Input search unused_keys_to=results
        Label results text="No results"
    }
}
```

Fix (name the List the field sorts out):

```gogo
View page {
    Column {
        Input search unused_keys_to=results
        List results height=200 {
            empty { }
            repeat rows by $item.name {
                ListItem { Label text=$item.name }
            }
        }
    }
}
```

## G2040 — a word that does not fit an Input's count of lines

`commit_on_enter=` says what Enter does in an Input of many lines: start
a line, or commit. An Input of one line always commits on Enter, so the
word says nothing there. `unused_keys_to=` is the other way round: it
sends Up, Down, Page Up and Page Down to a List, and in an Input of many
lines those keys go from line to line.

Wrong:

```gogo error=G2040
View page {
    Column {
        Input prompt commit_on_enter=true
    }
}
```

Fix (say that the field has many lines, or drop the word):

```gogo
View page {
    Column {
        Input prompt multiline=true, commit_on_enter=true
    }
}
```

## G2041 — a Document's `text=` with what only a Label's takes

A Document's `text=rich"…"` is Markdown as a `.md` file has it: a link has
its whole address, and nothing in it names a part of the page. `{$value}`,
`{name}` and `[words](name)` are a Label's. A brace meant as itself is
written `\{`.

A `when` cannot change the text. Code writes another with `set_markdown`, and
so it does for a Document in a `repeat`'s row, which takes no `text=`.

Wrong:

```gogo error=G2041
View page {
    Document help width=fill, height=fill, text=rich"""
            # Saving
            Pick another folder in the [settings](settings).
        """
}
```

Fix (an address of your own, which the handler knows):

```gogo
View page {
    Document help width=fill, height=fill, on:run_activate=linkPressed, text=rich"""
            # Saving
            Pick another folder in the [settings](app:settings).
        """
}
```

## G3002 — an automatic slot property assigned

`automatic=` couples the slot to the widget's value — the value
drives that geometry; writing it by hand would fight the driver.

Wrong:

```gogo error=G3002
widget Progress $value=0, $min=0, $max=100 {
    Layers {
        slot track width=fill, height=8 {
            slot progress automatic=length by $value in $min..$max { Rectangle color=blue }
        }
    }
}
style Half for=Progress, slot.progress.width=50     // the value drives this width
Progress download .Half 200x8
```

## G3005 — one screen vocabulary per target

A node posed from both a `screen.<class>` and a `screen.<orientation>`
block: both can hold at once and would fight. Compose them in one
condition or pick one vocabulary.

Wrong:

```gogo error=G3005
when screen.landscape { info.opacity = 0.5 }
when screen.lotsOfSpace { info.opacity = 1 }       // both can hold at once
Label info text="rotate me"
```

Fix:

```gogo
when screen.landscape screen.lotsOfSpace { info.opacity = 0.5 }
Label info text="rotate me"
```

## G3006 — style targeting / theme-entry shape

The style/theme bookkeeping family: `for=` must come first and name a
built-in kind or a widget that takes input or declares `$value`,
a style starts from another style (`style Warn .Base`), never from itself nor
from one for another kind, a subtree
`theme` line goes inside a node's body (top level uses a block), and a
`theme { Kind … }` entry carries props only — no name, no `on:` wiring,
no placement, no duplicates.

Two more, each a line that used to build and do nothing:

- `color = …` in a `theme` block. The page's text color is
  `font_color = …`, the word text color has everywhere else; `color` is
  a shape's fill.
- A style on a `widget` line (`widget Card .Big { … }`). The
  line declares a name and its `$params`; it is not a node, so nothing
  on it can wear a style. Write `.Big` on the first node of the body
  (every instance wears it) or on an instance line (that one does).

And two more:

- A block under a `theme { Kind … }` entry. An entry is one line of
  defaults for EVERY node of its kind; nothing reads a child, a `when`
  or a `transition` written under it. A look that answers a state goes
  in a style the entry wears (`theme { Button .Look }`).
- A `for=<widget>` style written above the `widget` it names. The
  style reads the widget's slots, so it goes after the declaration; the
  message names the widget's line.

## G3007 — property transition shape

A property transition (`transition commandBar.opacity duration=0.4`)
sits at the file's top level and names `node.prop` targets
(`commandBar.{margin, opacity}` names several). It needs `duration=`
above 0, takes only `duration=` and `easing=`, and names properties
that slide. `visibility` never slides: fade `opacity` instead.

## G3008 — one timing per property

A property is timed twice: by two property transitions, or by a
property transition plus a timed `transition A -> B` over a `when` that
sets it. The message names both lines. Keep one: drop the property from
the property rule, or move its value out of the `when`.

## G4003 — two writers on one property

A `when` holds a property while a `transition … anim=` (or the
widget's `$value`) drives the same one on the same node — they would fight on every flip
and the loser flickers. The message names both writers; keep one. It
holds for a motion word (`scale`) and for a look property (`background`)
alike.

Wrong:

```gogo error=G4003
anim press { newGame.scale to=0.9, duration=0.1 }
style MenuButton {
    transition any -> held anim=press
    when held scale=0.95                 // and the anim drives scale too
}
Button newGame .MenuButton text="New Game"
```

Fix:

```gogo
style MenuButton {
    transition any -> held duration=0.1
    when held scale=0.95
}
Button newGame .MenuButton text="New Game"
```

## G4004 — unknown anim

`play(x)` / `anim=x` names no declared `anim x`. The name is looked up
in the enclosing widget first, then among the page's anims, and the anim
may be written above or below the line that names it.

A widget's own anim is not visible from outside the widget: `play(pop)`
on a page cannot start the `pop` a widget declares.

## G4005 — an anim with `for=`, which plays an Image's picture

`anim think for=spark` plays the motion that the picture of the Image
`spark` holds: an SVG with CSS `@keyframes` or with its own animation
elements. The anim has no lines of
its own, and its header takes `repeat=forever` and `speed=`.

```gogo
anim think for=spark
View page {
    Image spark 48x48, source="res://pictures/spark.svg", on:show=play(think)
}
```

The message says which of these the line broke:

- `for=` names a node that is not an Image. A Panel has no picture to
  play.
- The anim has a body. Lines in it would move the page's boxes on the
  picture's clock: write a second anim for them.
- The header has `easing=`, `duration_each=` or `autoreverse=`. The
  picture's file holds its own times and curves.
- Another anim names it in a `play` step. How long the picture plays is
  in its file, which the page's build does not read, so a chain cannot
  wait for it. Play it by itself.
- The Image has `is_playing=`, and the anim plays its picture too. Each
  has a clock of its own, and the picture would jump back when the anim
  ends. Keep `is_playing=` for a picture that moves while it shows, or
  the anim for one that plays once or with other motion.

## G4006 — an Image whose picture moves, and nothing that plays it

A warning of the build. The SVG the Image shows has animation, and the
Image shows it still: its line has no `is_playing=`, and no
`anim … for=` names it. Say that it moves:

```gogo
View page {
    Image spark 48x48, source="res://pictures/spark.svg", is_playing=true
}
```

- A picture that code starts and stops: write `is_playing=false`, and
  code sets `prop::IS_PLAYING`.
- A picture that plays once: `anim think for=spark`, and
  `on:show=play(think)` on the Image. The Image needs a name for it.

## G4007 — a part of an Image's picture (`part.<id>.<word>`): what takes one, and its words

A part is an element of an SVG that has an `id`. A page fades, turns,
sizes and moves it with `part.<id>.<word>` on the Image's line, and
with `<image>.part.<id>.<word>` in an anim:

```gogo
anim wave {
    spark.part.rays.rotate from=0, to=90, duration=0.6
}
View page {
    Image spark 48x48, source="res://assets/spark.svg", part.core.opacity=0.5, on:show=play(wave)
}
```

The message says which of these the line broke:

- The word is on a node that is not an Image. Only an Image shows an
  SVG.
- The word after the id is none of `opacity`, `rotate`, `scale`,
  `scale.x`, `scale.y`, `translate.x`, `translate.y`. A part's color
  and shape stay the file's.
- The `id` is no plain word and has no quotes. One with `-` in it, a
  digit first, a space or a letter such as `é` goes in quotes, as the
  SVG writes it: `part."left-eye".opacity=0.5`.
- The value is no number. `opacity` takes 0 to 1, `rotate` degrees,
  `scale` 1 for the part's own size, `translate` the SVG's own units.

Wrong:

```gogo error=G4007
View page {
    Image spark 48x48, source="res://assets/spark.svg", part.core.fill=#FF0000
}
```

## G4008 — a part that the Image's picture does not have

A warning of the build. The page names `part.<id>`, and no element of
the Image's SVG has that `id`, so the page places nothing. The message
lists the ids the file has. Fix the spelling, or give the element an
`id` in the SVG.

A picture that is no SVG, such as a PNG, has no parts.

## G4009 — a `page_transition` block: its name, its words and its four slots

A `page_transition` says how a page comes onto the screen and leaves
it. It has a name, and four slots, each written once:

```gogo
page_transition slide {
    forward_enter { translate.x from=60, to=0, duration=0.3 }
    forward_exit { }
    back_exit { translate.x to=60, duration=0.2 }
    back_enter { }
}
View page page_transition=slide {
    Label title text="Settings"
}
```

The message says which of these the block broke:

- It has no name, or two blocks have the same name.
- A slot is missing. A slot that does nothing is still written:
  `forward_exit { }`.
- A slot is written twice, or a line in the block is none of
  `forward_enter`, `forward_exit`, `back_exit`, `back_enter`.
- A word after the name is none of `order=`, `stagger_by=`,
  `stagger_max_total=`, `pressed_item=`, `pivot_page=`, `pivot_item=`, `pivot_depth=`,
  `back_side=`, `every_other_item=`, `field_of_view=`, `duration_each=`, `easing=`,
  or its value is not one that word takes: `field_of_view=` takes
  degrees from 1 to 170, `pivot_depth=` a number from 0 to 10,
  `back_side=` `hidden` or `shown`, `pressed_item=` `last` or
  `in_order`.
- Both `pivot_page=` and `pivot_item=` are written. The items turn
  about one point of the page, or each about a point of its own box.
- `wait_for_completion=` is on an enter slot. Only a page that leaves
  can hold the other page back.

Wrong:

```gogo error=G4009
page_transition slide {
    forward_enter { opacity from=0, to=1, duration=0.2 }
    back_exit { opacity to=0, duration=0.2 }
}
View page page_transition=slide {
    Label title text="Settings"
}
```

## G4010 — what a slot of a `page_transition` holds

A slot holds steps with no node's name, which move the whole page, and
one `each page_item { … }`, which moves each box marked
`page_item=true` by itself. In its place a slot takes one
`each page_strip columns=8 { … }` (or `rows=6`), which moves strips of
a picture of the page: one of the two words, a whole number from 2 to
32. An enter slot also takes one `each page_shared_item { fly … }`.

A `page_transition` belongs to no page: many pages name the same block.
So a step cannot name a node, an `each` cannot name a style, and a slot
cannot `play` an anim.

Wrong:

```gogo error=G4010
page_transition slide {
    forward_enter { page.opacity from=0, to=1, duration=0.2 }
    forward_exit { }
    back_exit { }
    back_enter { }
}
View page page_transition=slide {
    Label title text="Settings"
}
```

Right: `opacity from=0, to=1, duration=0.2`.

## G4011 — `page_transition=`, `page_item=` and `page_shared_as=` on a node

- `page_transition=slide` goes on the page's `View` and names a
  `page_transition` block the page sees: one in its own file, or in a
  file it `uses`.
- `page_item=true` marks a box that a `page_transition` moves by
  itself. A marked box inside another marked box does not build: a box
  moves once.
- `page_shared_as=photo` takes a label of one word.

Wrong:

```gogo error=G4011
page_transition slide {
    forward_enter { opacity from=0, to=1, duration=0.2 }
    forward_exit { }
    back_exit { }
    back_enter { }
}
View page {
    Label title page_transition=slide, text="Settings"
}
```

## G4012 — the item an `each` line names, and its numbers

A step in an `each` may read the item it moves: its place, where it is,
where the person pressed. The `each` line names the item, and the step
reads one of its numbers by that name.

```gogo
page_transition burst {
    forward_exit {
        each page_item as $item {
            translate.x to=150 * $item.direction_from_tap.x, duration=0.3
        }
    }
    forward_enter { }
    back_exit { }
    back_enter { }
}
View page page_transition=burst {
    Label title text="Settings"
}
```

The build stops when:

- A step reads `$item.index` and no `each` line names `$item`. Write
  `as $item` on the `each` line.
- `as` is followed by something other than one `$name`.
- The item has no such number. It has `index`, `count`,
  `direction_from_tap.x`, `direction_from_tap.y`, `distance_from_tap`,
  `x`, `y` and `random`.
- The step reads `$item` with no number after it.
- An `each` of an `anim` reads a number other than `index` and `count`.
  The others need the page laid out and the press, which the items of
  a `page_transition` have.

Wrong:

```gogo error=G4012
page_transition burst {
    forward_exit {
        each page_item {
            translate.x to=150 * $item.direction_from_tap.x, duration=0.3
        }
    }
    forward_enter { }
    back_exit { }
    back_enter { }
}
View page page_transition=burst {
    Label title text="Settings"
}
```

## G5001 — widget naming / `for=` host contract

A widget cannot wear a built-in kind's name (`widget Slider` — the
built-in would be shadowed) or a gogo keyword (`widget each`,
`widget state`, `widget held`, `widget fill`): the name would be read as
the keyword wherever an instance is written. A `for=Radio` widget
dresses a Radio: used outside one, inside the wrong kind, or with
widget-scope `when`/`transition` and no `for=`, the
contract breaks — the message names which way. On the `widget` line
`for=` comes first, before the `$params`.

## G5002 — unknown style

`.Name` names no declared style. The message suggests the nearest one.

Wrong:

```gogo error=G5002
Button ok .NoSuchStyle text="OK"
```

## G5003 — widget cycle

`A` contains `B` contains `A` — the expansion would never end. The
message spells the cycle; break one link. (A widget MAY fill its own
slot from an instance site — that pops one level and ends.)

## G5004 — a slot fill that would never show

An instance fills a widget's slots: `slot header { … }` fills the slot
named `header`, and bare children go to the widget's default slot (the
bare `slot` line in its body). Without the check each of these builds
and shows nothing, or shows twice:

- A fill for a slot the widget does not have (`slot heder { … }`).
- Bare children on a widget with no default slot.
- A word on the fill's line (`slot header spacing=4 { … }`). A fill is a
  name and a block; the slot's size and look are written on the slot's
  own line in the widget.
- One slot filled twice.
- A second default `slot` in the widget's body. Bare children go to one
  place.

Wrong:

```gogo error=G5004
widget Card {
    Panel {
        Column {
            slot header { Label text="Untitled" }
            slot
        }
    }
}
View page {
    Card stats {
        slot heder { Label text="Run stats" }
    }
}
```

Fix:

```gogo
widget Card {
    Panel {
        Column {
            slot header { Label text="Untitled" }
            slot
        }
    }
}
View page {
    Card stats {
        slot header { Label text="Run stats" }
    }
}
```

## G5005 — an `on:` word on a widget's placement that is not one of its signals

The line that places a widget wires the widget's signals, and nothing
else: `Stepper count on:changed=CountChanged`. Any other `on:` word on
that line would sit there and never run, so the build refuses it and
lists the signals the widget has. Two slips are common:

- An event word (`on:activate=`). The tap happens on a node inside the
  widget, and the widget's own file raises a signal from it
  (`on:activate=emit(changed)` there).
- A misspelled signal (`on:chaged=`). The message suggests the nearest
  one.

A signal takes the same words whether the widget has code or not: a
handler's name, `emit(<signal>)` inside another widget, or an action
(`on:changed=go(wide)`, `toggle(wide)`, `play(flash)`).

`on:show` and `on:hide` on a placement are the instance root's own:
they play an anim when the instance shows or hides.

Wrong:

```gogo error=G5005
widget Stepper {
    signal changed
    Row spacing=8 {
        Button minus text="-", on:activate=emit(changed)
        Button plus text="+", on:activate=emit(changed)
    }
}
View page {
    Stepper count on:activate=Counted
}
```

```text
page.gogo:9: error G5005: `on:activate` on `count`: widget `Stepper` has no
signal `activate` — its signals: `changed`; `activate` is an event of a
node inside it; the widget's file raises a signal from it
(`on:activate=emit(<signal>)` there), and this line wires that signal
```

Fix:

```gogo
widget Stepper {
    signal changed
    Row spacing=8 {
        Button minus text="-", on:activate=emit(changed)
        Button plus text="+", on:activate=emit(changed)
    }
}
View page {
    Stepper count on:changed=Counted
}
```

## G5006 — `control` is gone

gogo has one word for a part you write once and place many times:
`widget`. What a widget can do is said by its own lines: a `behavior`
line turns a finger into its value, `state_builtin` and `state` lines
give it states, a `keys` line claims keys. Write `widget` where the file
says `control`; the lines in its body stay as they are.

Wrong:

```gogo error=G5006
control Switch $value=0, $min=0, $max=1 {
    behavior toggle by $value in $min..$max
    Layers {
        slot track width=48, height=24 { Rectangle color=#333333FF }
        slot thumb automatic=position by $value in $min..$max { Circle 20x20 }
    }
}
View page { Switch wifi }
```

Fix:

```gogo
widget Switch $value=0, $min=0, $max=1 {
    behavior toggle by $value in $min..$max
    Layers {
        slot track width=48, height=24 { Rectangle color=#333333FF }
        slot thumb automatic=position by $value in $min..$max { Circle 20x20 }
    }
}
View page { Switch wifi }
```

## G5007 — `emit(<signal>)` in a widget: a signal it does not declare, or a value the event does not carry

Inside a widget, `on:<event>=emit(<signal>)` raises one of the widget's
signals: the ones its `signal` line declares. Any other name is refused,
with the list of the signals there are.

A signal that carries a value takes it from the event that raises it:

- A Slider's `change` carries a number, so it can raise an `f64` or
  `f32` signal.
- A Check's or a Toggle's `change` carries on or off, so it can raise a
  `bool` signal.
- A Button's `activate` carries nothing, so it raises a signal with no
  value.

A value of any other type (a whole number, a struct of the app) comes
from the widget's code (`cx.emit`), so the widget needs a `code` line
for it.

The same holds when a widget passes on a signal of a widget inside it:
`CustomStepperWithInt32 stepper on:changed=emit(stepped)` keeps the
value's type, so `stepped` carries what `changed` carries.

Wrong:

```gogo error=G5007
widget Volume {
    signal changed(i32)
    Slider level min=0, max=10, on:change=emit(changed)
}
View page { Volume vol on:changed=VolumeChanged }
```

Fix:

```gogo
widget Volume {
    signal changed(f64)
    Slider level min=0, max=10, on:change=emit(changed)
}
View page { Volume vol on:changed=VolumeChanged }
```

## G5008 — a handler name in a widget with no `code` line

A widget with no code has no handlers of its own, and its file does not
know the page that places it. So a node in it raises one of the
widget's signals (`on:activate=emit(saved)`), and the line that places
the widget names the page's handler (`EditBar tools on:saved=Save`). A
handler name written in the widget's file (`on:activate=Save`) is
refused: the same widget placed on two pages would call a handler only
one of them has.

In a widget with a `code` line, `on:activate=Save` names a handler of
the widget's own code (`EditBarHandler::Save`), and builds.

Wrong:

```gogo error=G5008
widget EditBar {
    signal saved
    Row { Button save text="Save", on:activate=Save }
}
View page { EditBar tools on:saved=Save }
```

Fix:

```gogo
widget EditBar {
    signal saved
    Row { Button save text="Save", on:activate=emit(saved) }
}
View page { EditBar tools on:saved=Save }
```

## G5009 — a button, check, slider, text box or choice in a widget that sends nothing (warning)

A Button, Check, Toggle, Slider or Input inside a widget with no `on:`
line answers the finger and tells no one: the tap goes nowhere. So does
a `choice` with no `on:change=` line: its pick goes nowhere. On a
page, such a node reports under its own name. Inside a widget it does
not, because the page that places the widget does not know the nodes
inside it.

Give it an `on:` line. `on:activate=emit(<signal>)` raises a signal of
the widget; in a widget with code, `on:activate=<Name>` names a handler
of its code.

```gogo warning=G5009
widget EditBar {
    signal saved
    Row {
        Button save text="Save", on:activate=emit(saved)
        Button undo text="Undo"
    }
}
View page { EditBar tools on:saved=Save }
```

## G5010 — the `signals` word is gone

The `signals` word marked the node inside a widget that an instance's
`on:` line went to. A widget says what it tells the page with its own
`signal` line now; a node inside raises it with its own `on:` line, and
the line that places the widget wires it.

Wrong:

```gogo error=G5010
widget LabeledSlider $label="" {
    Column spacing=4 {
        Label text=$label
        Slider signals min=0, max=100
    }
}
View page { LabeledSlider size label="Size" }
```

Fix:

```gogo
widget LabeledSlider $label="" {
    signal changed(f64)
    Column spacing=4 {
        Label text=$label
        Slider min=0, max=100, on:change=emit(changed)
    }
}
View page { LabeledSlider size label="Size", on:changed=SizeChanged }
```

## G5011 — the `code` line's rules — one per widget, the struct's full path

A `code` line names the Rust struct that runs a widget's code:
`code crate::custom_stepper_with_int32::CustomStepperWithInt32`. The build
writes each page's routing to that struct, so the line has three rules:

- The path is a full path, as the crate reaches the struct
  (`crate::custom_stepper_with_int32::CustomStepperWithInt32`, not
  `CustomStepperWithInt32`). The routing is written in the build's own
  file, where the `use` lines of the widget's code do not reach.
- The line takes the path alone.
- One `code` line per widget: a widget has one struct.

A hot reload refuses a `code` line that is new, gone, or names another
struct than the build's. The routing to a widget's code was written
when the program was built, so that change needs a rebuild.

Wrong:

```gogo error=G5011
widget CustomStepperWithInt32 {
    code CustomStepperWithInt32
    signal changed(i32)
    Row spacing=8 {
        Button minus text="-", on:activate=StepDown
        Button plus text="+", on:activate=StepUp
    }
}
View page { CustomStepperWithInt32 count on:changed=CountChanged }
```

Fix:

```gogo
widget CustomStepperWithInt32 {
    code crate::custom_stepper_with_int32::CustomStepperWithInt32
    signal changed(i32)
    Row spacing=8 {
        Button minus text="-", on:activate=StepDown
        Button plus text="+", on:activate=StepUp
    }
}
View page { CustomStepperWithInt32 count on:changed=CountChanged }
```

## G5012 — a `signal` line's types — one type each, a type not Rust's own by its full path

A signal carries at most one value, and its type is written in
parentheses after its name: `signal changed(i32)`. Two types
(`moved(f32, f32)`) are refused; put both in one struct of the app.

A type that is not Rust's own (`f64`, `i32`, `bool`, `String` and the
other number types are) is written by its full path, for the same
reason as the `code` line's: the build writes the signal enum in its own
file.

Wrong:

```gogo error=G5012
widget SizePicker {
    code crate::size_picker::SizePicker
    signal size_changed(Size)
    Row { Button grow text="+", on:activate=Grow }
}
View page { SizePicker size on:size_changed=SizeChanged }
```

Fix:

```gogo
widget SizePicker {
    code crate::size_picker::SizePicker
    signal size_changed(crate::size_picker::Size)
    Row { Button grow text="+", on:activate=Grow }
}
View page { SizePicker size on:size_changed=SizeChanged }
```

## G5014 — `emit` on a page

`emit(<signal>)` raises a signal of the widget a node is in. A page has
no widget around its nodes, so on a page `on:activate=emit(Save)` would
only be a second spelling of `on:activate=Save`. The build refuses it
and names the spelling to write. The same holds on a `choice` line and
on the line that places a widget on a page:
`EditBar tools on:saved=Save`.

Wrong:

```gogo error=G5014
View page {
    Button ok text="OK", on:activate=emit(Confirmed)
}
```

Fix:

```gogo
View page {
    Button ok text="OK", on:activate=Confirmed
}
```

## G5015 — `arrangement=` names no arrangement of the widget

`arrangement=<name>` on the line that places a widget says which of the
widget's own arrangements the instance starts in. The name must be one
the widget declares beside its body (`arrangement <name>`), or `base`.
A page's arrangement is the page's, and a widget that declares none has
nothing to start in.

Wrong:

```gogo error=G5015
widget Bar {
    arrangement upright
    when upright { strip.width = 40 }
    Panel strip width=244, height=40
}
View page {
    Bar tall arrangement=upwards
}
```

Fix:

```gogo
widget Bar {
    arrangement upright
    when upright { strip.width = 40 }
    Panel strip width=244, height=40
}
View page {
    Bar tall arrangement=upright
}
```

## G5105 — an automatic slot in a host that measures children

A driven slot inside a Column/Row would re-lay out the whole stack on
every value change; driven layout stays relayout-local — put the slot
in a free parent (Layers).

Wrong:

```gogo error=G5105
widget Meter $value=0, $min=0, $max=100 {
    Column { slot progress automatic=length by $value in $min..$max { Rectangle color=blue } }
}
Meter m 200x8
```

Fix:

```gogo
widget Meter $value=0, $min=0, $max=100 {
    Layers { slot progress automatic=length by $value in $min..$max { Rectangle color=blue } }
}
Meter m 200x8
```

## G5106 — a position slot takes its width from its content

`width=fill` content inside an unsized `automatic=position` slot has
nothing to fill and vanishes; size the slot line (`slot thumb
width=20`) or the content.

Wrong:

```gogo error=G5106
widget Dot $value=0, $min=0, $max=100 {
    Layers {
        slot track width=fill, height=8 {
            slot thumb automatic=position by $value in $min..$max { Rectangle width=fill, color=white }
        }
    }
}
Dot d 200x8
```

## G5107 — `automatic=` driver coupling

The driver set is closed (`position`, `length`, `presence`, `arc`,
`angle`; the last two take their aperture in parentheses:
`automatic=arc(from=-135, sweep=270)`); `by` couples it to a value or
state and `in a..b` gives the value's range — each form's message names
what is missing or extra.

Something must move the slot, so `automatic=` needs a widget that holds
a value or has states: `$value` on the `widget` line for the value
kinds (`widget Gauge $value=0, $min=0, $max=1`), a `state` or
`state_builtin` line for `presence`.

## G6001 — undefined `$ref`

No theme value or widget parameter of that name is in scope. The
message lists or suggests what is.

Wrong:

```gogo error=G6001
Label title text="Hello", font_color=$acent
```

## G6002 — `$value` defined twice

One name, one definition per scope (per variant in theme blocks).

## G6003 — not a palette color

A palette override's target is not a palette word.

## G6004 — a palette override needs a color

`theme { red = … }` takes a color — hex, another palette word (a
link: `red = green` moves `red` AND its aliases), but never a theme
`$value`.

## G6005 — a circular palette override chain

`red = green` and `green = red` chase each other; break the loop.

## G6006 — a palette override under a variant other than `dark`

Only `dark` has a second color column (`theme dark { surface = … }`
beats the dark half). A variant-scoped color is a `$value` — those are
already variant-gated.

## G6007 — a text theme named like a theme variant

A variant's block picks a text theme by name: `theme dark { text_theme =
Night }`. A text theme called `dark`, or called like any `theme <name> {
}` block of the build, would make that line read as the variant or as
the text theme. Name a text theme for its look.

Wrong:

```gogo error=G6007
text_theme dark {
    h1 font_color=#E0E0E0
}

View page {
    Label notes
}
```

Fix:

```gogo
text_theme Night {
    h1 font_color=#E0E0E0
}

theme dark {
    text_theme = Night
}

View page {
    Label notes
}
```

## G6008 — a `text_theme=` that picks nothing

`text_theme=` names a text theme the build has: a `text_theme <Name> {
… }` block of the file, or of a file it `uses`. A name with no block, a
value that is no name (`text_theme="Reader"`), or a pick in a `when`
gives the text gogo's looks with no word of why. A `when` cannot pick
one: the looks are read when the text is built, and a state does not
build it again.

Wrong:

```gogo error=G6008
text_theme Reader {
    h1 font_size=28
}

View page {
    Label notes text_theme=Raeder
}
```

Fix:

```gogo
text_theme Reader {
    h1 font_size=28
}

View page {
    Label notes text_theme=Reader
}
```

## G6009 — a text theme's line out of shape

A text theme's lines name the parts of a text: `h1` to `h6`, `code`,
`link`, `quote`, `code_block`, `quote_bar`, `rule`, `list`, `picture`,
`table` and `task`. Each takes its own words: a heading's, code's, a link's and
a quote's are a `Run`'s (`font`, `font_size`, `font_color`,
`background`, `bold`, `italic`, `underline`); `code_block` takes
`background`, `corner_radius`, `padding` and `font_size`; `quote_bar`
and `rule` take `color`, and `width` or `height`; `list` takes `indent` and `bullet`;
`picture` takes `max_width`, `max_height`, `corner_radius` and
`halign`; `table` takes `border_color`, `header_background` and
`padding`; `task` takes `size`. The
`text_theme` line itself takes `spacing=`, and the `.Name` of a text theme it
starts from. A part that
does not exist, a word its part does not read, a part or a word written
twice, or a value its part cannot read (`padding=8x4`, a
`bullet=` that is no text) is refused: it would give no text a look. A
bullet with a translation key is refused too: a bullet is a mark, shown
as written in every language.

Wrong (a heading's letters are `font_color=`; `color=` is a shape's fill):

```gogo error=G6009
text_theme Reader {
    h2 color=#2060FF
}

View page {
    Label notes text_theme=Reader
}
```

Fix:

```gogo
text_theme Reader {
    h2 font_color=#2060FF
}

View page {
    Label notes text_theme=Reader
}
```

## G6010 — a text theme starts from a name that is no text theme, or from itself

`text_theme Night .Base` starts a text theme from another's words. Base is a
text theme of the build, written above or below. Two that start from each other
(`text_theme A .B`, `text_theme B .A`) have no words to start from: that is
reported once.

Wrong:

```gogo error=G6010
text_theme Reader {
    h1 font_size=28
}

text_theme Night .Raeder {
    h1 font_color=#E0E0E0
}

View page {
    Label notes text_theme=Night
}
```

Fix:

```gogo
text_theme Reader {
    h1 font_size=28
}

text_theme Night .Reader {
    h1 font_color=#E0E0E0
}

View page {
    Label notes text_theme=Night
}
```

## G6011 — a text theme with no name, or declared twice

A Label or a Document picks a text theme by its name, so a block has
one, and one block holds a name. A second look that starts from it is a
block of its own: `text_theme Night .Reader { … }`.

Wrong:

```gogo error=G6011
text_theme Reader {
    h1 font_size=28
}

text_theme Reader {
    h2 font_size=22
}

View page {
    Label notes text_theme=Reader
}
```

Fix:

```gogo
text_theme Reader {
    h1 font_size=28
    h2 font_size=22
}

View page {
    Label notes text_theme=Reader
}
```


## G6012 — a `font_family` block out of shape

`$name = font_family { … }` holds a row for each font file of a family:
a weight's name (`thin`, `extra_light`, `light`, `regular`, `medium`,
`semibold`, `bold`, `extra_bold`, `black`), or that name with `_italic`,
or `italic` for the regular italic. A row's value is a font file, as
`font="…"` takes it. Refused: any other word, a value that is no file, a
weight written twice, and a block with no row.

```gogo error=G6012
$body = font_family {
    heavy = "res://fonts/Body-Bold.ttf"
}
View v { Label text="Hello", font=$body }
```

Name the weight:

```gogo
$body = font_family {
    regular = "res://fonts/Body-Regular.ttf"
    bold = "res://fonts/Body-Bold.ttf"
}
View v { Label text="Hello", font=$body, font_weight=bold }
```

## G7003 — a file has one root

One `View` (a screen) or `Panel` (a fragment) at top level; everything
else lives inside it.

Wrong:

```gogo error=G7003
Column menu {
    Button a text="One"
}
```

Fix:

```gogo
View menuPage {
    Column menu {
        Button a text="One"
    }
}
```

## G7011 — unknown node type

No kind or widget wears this word. The message suggests the
nearest. A box the program's code draws is a `Surface`.

## G7012 — `View` is the screen root only

Inside the tree — and as a widget's body — use `Layers` (free
placement) or `Panel` (a styled box).

## G7014 — a child inside a shape

A Rectangle, a Circle, an Arc, a Gradient and an Image draw themselves
and hold nothing. A child written in a shape's block would be placed
over the shape, and a shape with no size of its own would not grow to
hold it. Put the two side by side in a `Layers` (they stack), or use a
`Panel`, which draws a plate and holds content. A shape's block still
takes its `when` and `transition` lines.

A `Surface` holds nothing either: the program's code draws all of it.
What goes over a Surface is a node after it in the same `Layers`.

Wrong:

```gogo error=G7014
View page {
    Rectangle badge 80x24, color=red {
        Label text="New"
    }
}
```

Fix:

```gogo
View page {
    Panel badge 80x24, background=red {
        Label text="New"
    }
}
```

## G7015 — a Surface without `draw=`

A `Surface` is a box the program's code draws, and its line says how:
`draw=picture` (the code hands over one picture), `draw=commands` (the
code writes gogo draw commands) or `draw=gpu` (the code makes GPU draw
calls of its own). There is no default, so nobody gets one kind of
drawing by forgetting to ask for another.

Wrong:

```gogo error=G7015
View page {
    Surface board width=fill, height=fill
}
```

Fix:

```gogo
View page {
    Surface board draw=commands, width=fill, height=fill
}
```

The same code answers `draw=` written in a `when` block. The build gives
the Surface's name in the code a type by its `draw=` (`PictureSurface`,
`CommandSurface`, `GpuSurface`), so the word is fixed when the page is
built: write it on the Surface's own line.

## G7016 — a word of another `draw=` on a Surface

`fit=`, `window=` and `sampling=` place a picture: they belong to a
`draw=picture` Surface. `clip_contents=` cuts draw commands at the
Surface's edge: it belongs to a `draw=commands` one. A `draw=gpu` Surface
takes none of the four: the code draws all of it. `depth=` gives the
code's own GPU draw calls a depth buffer: it belongs to a `draw=gpu`
Surface. Written beside another `draw=`, the word would build and change
nothing.

Wrong:

```gogo error=G7016
View page {
    Surface board draw=commands, fit=cover, width=fill, height=fill
}
```

Fix:

```gogo
View page {
    Surface board draw=commands, width=fill, height=fill
}
```

## G7018 — `depth=` in a `when`, or not written out

One `Surface` that says `depth=true` gives every frame of the program a
depth buffer, and a program with none never makes one. So whether there
is one is fixed when the program is built: the renderer's pipelines are
made for it at start. A `when` changes a word while the program runs,
which is too late. For the same reason the word is written out as `true`
or `false`: a name (`depth=$deep`) or a row's field is refused with this
code too.

Wrong:

```gogo error=G7018
View page {
    Surface world draw=gpu, width=fill, height=fill {
        when screen.landscape depth=true
    }
}
```

Fix: write it on the Surface's own line. Code that wants no depth test
in some state draws with a pipeline that does not test.

```gogo
View page {
    Surface world draw=gpu, depth=true, width=fill, height=fill
}
```

A turn that an anim or the code writes while the program runs is not
seen at build time: a debug build stops at the frame, with the Surface's
name.

## G7019 — a Popup as the file's root

A `Popup` opens beside the node it is written in: gogo places it against
that node's rectangle. A Popup that is the file's root is written in no
node.

Wrong:

```gogo error=G7019
Popup menu side=top {
    Button about text="About"
}
```

Fix: write it inside the node that opens it.

```gogo
View page {
    Check more {
        Label text="More"
        Popup menu side=top, visibility=gone {
            Button about text="About"
        }
        when selected menu.visibility = visible
    }
}
```

## G7020 — a Popup with no `side=`, or a word that names no side

A `Popup` says the side of its parent's rectangle it opens on: `top`,
`bottom`, `left` or `right`. There is no default: a menu that opens over
the wrong side covers what the user was reading. `align=` says where it
sits along that side (`start`, `center`, `end`) and may be left out: it
is centered then.

Wrong:

```gogo error=G7020
View page {
    Check more {
        Label text="More"
        Popup menu visibility=gone {
            Button about text="About"
        }
    }
}
```

Fix: name the side.

```gogo
View page {
    Check more {
        Label text="More"
        Popup menu side=top, visibility=gone {
            Button about text="About"
        }
    }
}
```

## G7021 — a `page` block or a `backdrop` line out of shape

A `page` block says what a page is made of, bottom first: `backdrop`,
then the page's one root. `backdrop` says the page is drawn on the host
program's backdrop page (a painting, a game's world). It is one word on
a line of its own, the first line of the block, written once. It is
outside the root on purpose: a root that slides does not move the
backdrop, and a line inside the root would read as if it did. It
takes `in=<box>`, the box of the page the backdrop shows in (G7025),
and `page="<file>"` with `on:<signal>=<Handler>` words, the backdrop
page's signals this page hears (G7024). `page=` names a page's file in
the same folder, in quotes, and is written only with an `on:` word:
with none, nothing reads it.

`page` takes no name and no properties, and a file has one `page` block.
A file with a bare root needs no block.

A page that sits in another page as a child page says what it tells
that page with `signal` lines, above its root:
`page { signal start_pressed  View root { … } }`.

Wrong:

```gogo error=G7021
View tools {
    backdrop
    Button pen text="Pen"
}
```

Fix: put the root in a `page` block, with `backdrop` above it.

```gogo
page {
    backdrop
    View tools {
        Button pen text="Pen"
    }
}
```

## G7022 — an AdBanner with a height written

An `AdBanner` is the box an ad banner sits on. Its height is the ad's:
the ad service says how tall a banner is for the box's width, and the
box takes that. So `height=`, `min_height=`, `max_height=` and a size
pair have nothing to say on it, on its line or through a style.

Wrong:

```gogo error=G7022
View home {
    AdBanner adRow width=fill, height=50
}
```

Fix: write the width alone. `width=fill` or a number asks for a banner
that wide; with no width the box is the standard banner.

```gogo
View home {
    AdBanner adRow width=fill
}
```

## G7023 — a `ChildPage` line out of shape

A `ChildPage` is an empty box. The program's code sets another page
into it, a child page, and that page fills the box. So the box holds no
nodes of its own.

`page=` names the file of the page the box takes, in quotes: a page's
file in the same folder as this one. The build then lets the code set
only that page into the box. For that the box has a name, and is
written in a page's own file. A widget is placed on many pages and a
row of a `repeat` is made many times: a box there takes no `page=`, and
takes any page.

Wrong:

```gogo error=G7023
View home {
    ChildPage welcome page=welcome
}
```

Fix: the file's name, in quotes.

```gogo
View home {
    ChildPage welcome page="welcome.gogo"
}
```

## G7024 — an `on:` word on a `ChildPage` or a `backdrop` line that wires no signal

A child page tells its parent page what the user did through its
signals. Its file declares them in its `page` block
(`signal start_pressed`), and the `ChildPage` line that names the file
wires each one to a handler of the parent page:
`on:start_pressed=StartPressed`.

So the word after `on:` is a signal the named page declares, the line
names that page with `page=`, and the signal goes to a handler's name.
An action (`play(…)`, `go(…)`) and `emit(…)` do not stand there.

Wrong:

```gogo error=G7024
View home {
    ChildPage welcome page="welcome.gogo", on:closed=WelcomeClosed
}
```

Fix: a signal `welcome.gogo` declares.

```gogo
View home {
    ChildPage welcome page="welcome.gogo", on:start_pressed=StartPressed
}
```

A `backdrop` line hears the backdrop page's signals the same way. The
program's code picks the backdrop page, so the line names its file with
`page=`: an `on:` word with no `page=` is this error too.

Wrong:

```gogo error=G7024
page {
    backdrop on:marked=BoardMarked
    View home {
        Button tools text="Tools"
    }
}
```

Fix: name the backdrop page's file.

```gogo
page {
    backdrop page="board_page.gogo", on:marked=BoardMarked
    View home {
        Button tools text="Tools"
    }
}
```

## G7025 — `backdrop in=` that names no box of the page's own file

`backdrop in=<box>` shows the host program's backdrop page in one box
of the page, not the whole window. The program lays its backdrop page
out in that box's rectangle, so the box is one rectangle the page's own
file writes: a named box anywhere under the page's root.

A part of a widget is written in the widget's file, so it is not found
here. A node of a `repeat`'s row is not one box: every row has it.

Wrong:

```gogo error=G7025
page {
    backdrop in=picture
    View editor {
        Layers canvas width=fill, height=fill
    }
}
```

Fix: the name of the box, as the file writes it.

```gogo
page {
    backdrop in=canvas
    View editor {
        Layers canvas width=fill, height=fill
    }
}
```

## G7026 — a `Splitter` that cannot work

A `Splitter` is the bar between two panes of a Row or a Column. It moves
the pane whose size is a number; the other takes what is left. So one of
the two is `fill`, each side has a pane right beside the bar, and each
pane says its size.

Wrong:

```gogo error=G7026
Row width=fill, height=fill {
    Panel files width=260 { }
    Splitter
    Panel preview width=400 { }
}
```

Fix: `fill` on the pane that takes the rest. Between two `fill` panes the
bar trades their shares.

```gogo
Row width=fill, height=fill {
    Panel files width=260 { }
    Splitter
    Panel preview width=fill { }
}
```

## G7027 — a pane a `Splitter` sizes has no name (warning)

`save_layout` saves the size of a pane by the pane's name in the file. A
pane with none keeps the size the person gave it while the program runs,
and loses it at the next start.

Warned of:

```gogo warning=G7027
Row width=fill, height=fill {
    Panel width=260 { }
    Splitter
    Panel preview width=fill { }
}
```

Fix: a name on the pane whose size the bar moves.

```gogo
Row width=fill, height=fill {
    Panel files width=260 { }
    Splitter
    Panel preview width=fill { }
}
```

## G7028 — a `Dock` or a `Pane` that cannot work

A `Dock` holds panes a person arranges. Its body says three things: what
a pane's tab shows (`template Tab`), how the strips and the bars look
(`template TabBar`, `template Splitter`, both may be left out), and where
the panes are at the start (`layout Row { … }` or `layout Column { … }`).
A fourth may be added: the title bar of a window a pane is dragged into
(`template TitleBar`, which says `show_under_system_title_bar_macos_linux=`).
A `PaneTabs` line says where that window's tabs sit in the bar: once, with
no name and no block, and in that template alone.
`template TabBar` may hold what stands after the last tab, such as a Button;
the tabs are those of the panes, so no `Tab`, `layout` or `repeat` goes there.
What a pane shows goes inside its `Pane`. The message says which line
breaks this, and what to write there.

Wrong:

```gogo error=G7028
Dock work width=fill, height=fill {
    template Tab $title="" { Label text=$title }
    Pane files title="Files", width=260 { }
    Pane preview title="Preview" { }
}
```

Fix: the panes go in a `layout` block.

```gogo
Dock work width=fill, height=fill {
    template Tab $title="" { Label text=$title }
    layout Row {
        Pane files title="Files", width=260 { }
        Pane preview title="Preview" { }
    }
}
```

A `Dock` in a row of a `repeat` is not built yet and is refused with this
code too. So is one in a widget's copy that has no name: code and a saved
layout find the Dock by that name. Write `MyWidget left`, not `MyWidget`.

## G7029 — a `Toolbar` that does not say where its extra tools go

A Toolbar whose tools do not fit its width needs somewhere to put the
rest. Its own line says where, on every Toolbar: `overflow=more` keeps
them in a list a "…" button at its end opens, `overflow=wrap` puts them
on a new line. The word is refused in a style and in a `when`: it says
which boxes the build makes, and those do not change with a state. A
Toolbar with `overflow=more` takes the width it is given, so `width=hug`
is refused beside it.

A Toolbar with `overflow=more` also says how its "…" button looks, in
one line of its body: `template More`, with a Button's words. The code
refuses a Toolbar with `overflow=more` and no such line, a second one,
another `template`, a `$param` on it, `toggle=` on it (the button turns on
and off with its list by itself), and `template More` in a Toolbar that
wraps (it has no button).

Wrong:

```gogo error=G7029
View page {
    Toolbar tools width=fill {
        Button cut text="Cut"
        Button copy text="Copy"
    }
}
```

Fix: say where the tools go.

```gogo
View page {
    Toolbar tools width=fill, overflow=more {
        template More text="…"
        Button cut text="Cut"
        Button copy text="Copy"
    }
}
```

## G7030 — a `Divider` out of a Row, a Column or a Toolbar, or a size written across it

A Divider is a line between the boxes of a stack, and the stack says which
way it runs: down in a Row or a Toolbar, across in a Column. Out of a
stack (in a `Layers`, a `Panel`, a `Grid`) it has no way to run; a line
placed there by its margins is a `Rectangle`. Its thickness is
`thickness=`, so a size across it does not build: `width=` in a Row,
`height=` in a Column, a `min_` or a `max_` of it, or a size such as
`2x16`. Its length is the other word.

Wrong:

```gogo error=G7030
View page {
    Row tools height=32 {
        Button cut text="Cut"
        Divider width=2, height=16
        Button copy text="Copy"
    }
}
```

Fix: say how thick it is with `thickness=`.

```gogo
View page {
    Row tools height=32 {
        Button cut text="Cut"
        Divider thickness=2, height=16
        Button copy text="Copy"
    }
}
```

## G7031 — a `Menu` that cannot work

A `Menu` is what a right click opens on the node it is written in. It
holds `MenuItem`s, `Divider`s between them, and a `repeat` of
`MenuItem`s: anything else is a `Popup`'s. A `MenuItem` is one line of a
Menu: words (`text=`) and what it does (`on:activate=`), with nothing
inside. One node has one Menu, for a right click opens one; a Menu that
is the file's root is written in no node.

Wrong:

```gogo error=G7031
View page {
    Panel card width=200, height=80 {
        Menu {
            MenuItem text="Rename"
        }
    }
}
```

Fix: say what each item does.

```gogo
View page {
    Panel card width=200, height=80 {
        Menu {
            MenuItem text="Rename", on:activate=RenameCard
        }
    }
}
```

A Menu in a `widget` raises a signal (`on:activate=emit(rename)`), and
each line that places the widget names what it does. Wrong: a line that
leaves the signal out.

```gogo error=G7031
widget CardMenu {
    signal rename
    Menu {
        MenuItem text="Rename", on:activate=emit(rename)
    }
}
View page {
    Panel card width=200, height=80 {
        CardMenu
    }
}
```

Fix: name its handler on that line.

```gogo
widget CardMenu {
    signal rename
    Menu {
        MenuItem text="Rename", on:activate=emit(rename)
    }
}
View page {
    Panel card width=200, height=80 {
        CardMenu on:rename=RenameCard
    }
}
```

## G7032 — `keys=` that names no key, or one that is taken

`keys=` on a `MenuItem` is what its Menu shows at the right of the words,
and what does the same with the Menu closed. It names one key, with
`Ctrl`, `Shift` and `Alt` before it: `F2`, `Delete`, `"Ctrl+Shift+N"`.
Refused: a word that is no key, a letter with nothing held (it is typed),
Ctrl+C, Ctrl+X and Ctrl+V (they copy and paste everywhere), the same keys
on two items of one Menu, and `keys=` in a `when`.

Wrong:

```gogo error=G7032
View page {
    Panel card width=200, height=80 {
        Menu {
            MenuItem text="Delete", keys=Del, on:activate=DeleteCard
        }
    }
}
```

Fix: the key's whole name.

```gogo
View page {
    Panel card width=200, height=80 {
        Menu {
            MenuItem text="Delete", keys=Delete, on:activate=DeleteCard
        }
    }
}
```

## G7033 — a `DropDown` that cannot work

A `DropDown` is a `choice` in the room of one: it shows the words of the
row that is picked, and a press opens the list of all of them. So it
holds its rows, a `Radio` each with its words (`text=`) and no body,
`Divider`s between them, and a `repeat` of `Radio`s. Its name names the
enum its pick comes as, as a `choice`'s does. Without `on:change=` each
row says what it does with an `on:activate=`, and then the DropDown
needs no name.

Wrong:

```gogo error=G7033
View page {
    DropDown size value=small, on:change=SizePicked {
        Radio small { Label text="Small" }
        Radio large { Label text="Large" }
    }
}
```

Fix: write the words on the row.

```gogo
View page {
    DropDown size value=small, on:change=SizePicked {
        Radio small text="Small"
        Radio large text="Large"
    }
}
```

## G7034 — a `TitleBar` or a `WindowButton` that cannot work

A `TitleBar` is the row of a page that is its window's title bar, and a
`WindowButton` a button in it that minimizes, maximizes or closes the
window. The program that shows the page finds both where the file writes
them. So a page has one TitleBar, written outside every `repeat`; it
says whether it shows on macOS and Linux, where the system draws the window's title bar
(`show_under_system_title_bar_macos_linux=true` or `false`); each WindowButton stands in
the TitleBar and says what it does (`action=minimize`, `maximize` or
`close`). Both words stand on the box's own line: not in a style, not in
a `when`.

Wrong:

```gogo error=G7034
View page {
    Column width=fill, height=fill {
        TitleBar bar width=fill, height=36 {
            Label title text="Settings", width=fill
            WindowButton close text="×"
        }
    }
}
```

Fix: write what the bar does under the system's title bar, and what the
button does.

```gogo
View page {
    Column width=fill, height=fill {
        TitleBar bar width=fill, height=36, show_under_system_title_bar_macos_linux=false {
            Label title text="Settings", width=fill
            WindowButton close action=close, text="×"
        }
    }
}
```

## G8001 — a translation key carries different English

One key, one English string, across the whole build — the message
names the file that used it first. Also refused: a key on a theme
value (`$title = "…"/appTitle`) — keys live on displayed text, where
the translation actually shows. `/_` is not a key and never counts
(two `/_` strings may differ; a theme value may say `/_`).

Wrong:

```gogo error=G8001
Label a text="Save"/save
Label b text="Save it"/save
```

## G8002 — displayed text with no translation key

Only when the host asks for it (`CompileOptions::require_keys`, off by
default). Every string a page shows needs a key, so no English-only
text ships in a translated app:

```gogo partial
Label text="Privacy"                    // error[G8002]
Label text="Privacy"/settingsPrivacy    // a term
Label text="Leon Shaw"/_                // stays English on purpose
```

A whole file that stays English (a dev page, release notes) starts with
the line `allow untranslated`. Not checked: paths (`res://…`), `areas=`
rows, and text with no letter
(`"100%"`, `"1/1"`). A string in a `uses` file is reported with that
file's name, and only that file's `allow untranslated` covers it.

## G8003 — `allow` takes one word

`allow untranslated` is the only form, and it is a line at the top of a
file — not a node inside a body.

## G8004 — a translation key not in this build (hot reload)

Same rule as G2021 for `/key`: a reload shows text through the key table
the app was built with, so a key it never baked has no string in any
language. Rebuild once to add the key. Changing the English of an
existing key needs a rebuild too: the reload refuses it as G8001, because
the table still holds the old string.

## G9002 — repeat/slot clause shape

`as $binding` names the item binding (sigil and all, no dots), `as`
comes before `by`, and each clause is written once. `by` is optional: a
repeat without it is a counted one, filled by the host's `set_count`.
A repeat has a name (`repeat tasks …`): the name is how code hands it
its rows, so one without a name could never show any.

Wrong:

```gogo error=G9002
Column { repeat tasks as task by $task.id { Label text="x" } }   // `as $task`
```

## G9003 — `by` keys the item binding

`by $item.<field>` (or `by $item` for plain values) — a field path on
the binding, nothing else.

Wrong:

```gogo error=G9003
Column { repeat tasks as $task by $other.id { Label text="x" } }
```

## G9004 — the item binding shadows a `$` value

`as $accent` next to a theme `$accent` would make every use ambiguous;
rename the binding.

Wrong:

```gogo error=G9004
$item = 3
Column { repeat tasks by $item.id { Label text="x" } }
```

Fix:

```gogo
$item = 3
Column { repeat tasks as $task by $task.id { Label text="x" } }
```

## G9007 — `empty { }` block rules

The zero-items view holds ONE child (wrap several in a Column or
Layers) and takes nothing on its own line. A repeat has one, written
first, before the row. Outside a repeat or a List an `empty { }` is
refused: nothing would ever hide it.

Wrong:

```gogo error=G9007
Column {
    repeat tasks by $item.id {
        empty { Label text="none"; Label text="yet" }
        Label text="x"
    }
}
```

Fix:

```gogo
Column {
    repeat tasks by $item.id {
        empty { Column { Label text="none"; Label text="yet" } }
        Label text="x"
    }
}
```

## G9008 — a dotted `$name` in a definition

A `$` definition or a widget parameter whose name holds a dot
(`$brush.size = 3`, `widget W $a.b=1`). `$x.field` reads a repeat item;
theme values and params are flat. (Reading a dotted `$ref` outside a
repeat is G6001.)

Wrong:

```gogo error=G9008
$brush.size = 3
Label t text="x"
```

## G9010 — a List holds exactly one `repeat`

None: statics alone are a `Column`'s job. Two: the List's selection and
rows are one roster.

Wrong:

```gogo error=G9010
List picker {
    empty { }
    repeat today by $item.id { ListItem { Label text="x" } }
    repeat later by $item.id { ListItem { Label text="y" } }
}
```

## G9011 — a List row's root is a `ListItem`

The one tap-and-select surface per row; wrap other content in one
(`ListItem { Label … }`), and give the row ONE root.

Wrong:

```gogo error=G9011
List picker {
    empty { }
    repeat tasks by $item.id { Label text=$item.title }
}
```

Fix:

```gogo
List picker {
    empty { }
    repeat tasks by $item.id { ListItem { Label text=$item.title } }
}
```

## G9013 — `ListItem` belongs at a List repeat's root

Anywhere else — a static child, a plain repeat, nested in another
row, inside `empty { }` — a `Panel` is the box you want. A List also
has no slots.

Wrong:

```gogo error=G9013
Column { ListItem { Label text="not in a list" } }
```

## G9014 — a `when selected` below the row's root never fires (warning)

The List checks the `ListItem`; style the root, or watch it
(`the row's own state`). A Toggle's own `when selected` inside a row is
its own business and stays quiet.

Warns:

```gogo warning=G9014
List picker {
    empty { }
    repeat tasks by $item.id {
        ListItem { Label title text=$item.title { when selected font_color=red } }
    }
}
```

Fix:

```gogo
List picker {
    empty { }
    repeat tasks by $item.id {
        ListItem { when selected background=accent; Label title text=$item.title }
    }
}
```

## G9015 — a viewport List or a Document its ancestors provably starve (warning)

A Scroll, or an anchored/hug stack chain, hands the viewport List its
minimum — near zero — and the rows vanish. Write `height=` on the List
(a sized box) or `height=hug` (a content-sized menu; the page then
scrolls as one).

Warns:

```gogo warning=G9015
Column menu valign=center {
    List picker { empty { }; repeat tasks by $item.id { ListItem { Label text=$item.title } } }
}
```

Fix:

```gogo
Column menu valign=center {
    List picker height=hug { empty { }; repeat tasks by $item.id { ListItem { Label text=$item.title } } }
}
```

A Document starves the same way: its least size is its statics' (the
nodes written inside it), so its text has no room. Give it a `height=`,
`height=fill` in a sized parent, or `height=hug` with its cap
(`max_height=`, G1018) to be as tall as its words; it scrolls by
itself.

Warns:

```gogo warning=G9015
Column reader valign=center {
    Document readme
}
```

Fix:

```gogo
Column reader valign=center {
    Document readme height=400, text=rich"# Read me"
}
```

## G9016 — a List declares one `empty { }`

The zero-items view lives at the LIST level, once — beside the repeat,
not inside it. Bare is fine: `empty { }`.

Wrong:

```gogo error=G9016
List picker { repeat tasks by $item.id { ListItem { Label text=$item.title } } }
```

## G9017 — `layout` block rules

`layout <Kind> { … }` picks the rows' container inside a `List`: the
kind set is closed (Row, Flow, Tiles, Column), the block holds the
rows' `repeat` only (statics stay on the List body), and a Row strip
caps with `max_width=`, not `max_height=`.

Wrong:

```gogo error=G9017
Column { layout Flow { Label a text="x" } }
```

The same code covers a List's `layout` written after the page is built
(`picker.layout = Column` in a `when`): the List must have a `layout`
block, the word is never written on the List's own line, and a write
that turns a strip into a column (or a column into a strip) needs a size
for the axis the List then scrolls on.

Wrong: the List scrolls down after the write, and no `height` is
written for it.

```gogo error=G9017
arrangement side

View v {
    List picker {
        empty { }
        layout Row {
            repeat tabs by $item.id { ListItem { Label text=$item.title } }
        }
    }
}

when side { picker.layout = Column }
```

Right: `picker.height = fill` beside the write, or `height=` on the
List's line.

## G9022 — `row_height=` rules

`row_height=` on a List or a Tree says how tall its rows are, and the
List then makes rows for the items in view only. Every row's height must
be known with no row made:

- Each type of row has one: on its `template` line, or the List's for
  the types with none. Some types with a height and some without is
  refused.
- It is a number above 0, written in the file: no `when` writes it.
- The rows lie one above the other: no `layout` block but `layout
  Column`, and no `when` that lays the List out another way.
- The `repeat` has `by`: a row is known by its item's key.
- No row writes a height of its own. A taller row is a type of its own.
- No row holds a widget with a `code` line. A row is used again for
  another item as the List scrolls, and the widget's code would go on
  with what it kept for the item before.

As a warning: a `Check`, `Radio`, `Toggle`, `Slider` or `Input` in such
a row whose value comes from no field of the item. What a person sets
there is lost as the row is scrolled out of view.

Wrong: the notes say how tall they are, the other rows do not.

```gogo error=G9022
List files width=fill, height=fill {
    template ListItem for_type=note, row_height=40, $title="" { Label text=$title }
    template ListItem $title="" { Label text=$title }
    empty { }
    repeat rows by $item.path { ListItem type=$item.type, title=$item.title }
}
```

Right: the List says it for every type with no height of its own.

```gogo
List files width=fill, height=fill, row_height=24 {
    template ListItem for_type=note, row_height=40, $title="" { Label text=$title }
    template ListItem $title="" { Label text=$title }
    empty { }
    repeat rows by $item.path { ListItem type=$item.type, title=$item.title }
}
```

## G9023 — `template CodeBlock` and `template Bullet` rules

A Document has two kinds of template: `template CodeBlock`, the boxes that
each block of code of its text shows, and `template Bullet`, the boxes that an
item of a list has in place of its bullet.

- The line says what the template is for, and no more. For code,
  `for_type=sh` is the word a text has after the three backticks. A word
  with a sign stands in quotes: `for_type="c++"`. For a bullet,
  `for_type=worked` is the name an item starts with: `- [worked] Build it`.
  It takes small letters, digits and `_`, and is not `x`: `- [x]` is a task
  that is done.
- `width=72` on the line of a `template Bullet` is how wide the bullet is, a
  number in epx: no `fill`, no `hug`, no `$` name. The item's words start
  right of it.
- One template for each `for_type=`. `sh`, `bash` and `zsh` are one
  language.
- One of each kind with no `for_type=`, for the code or the bullets the
  others leave.
- `on:change=` on the line of a `template CodeBlock` says who hears of a block
  that comes into view or has another text. It takes no other `on:`.
- It holds boxes. A look goes on a box in it, and so does a `when`; the
  looks of the block of code itself are the text theme's `code_block`.
- `CodeLines` is where the code's lines go. A `template CodeBlock` has one, or
  none to show other boxes in their place, and no other place takes it.
- It takes no `$` names: no line places a block of code or a bullet, so
  none can give them a value. A handler in the template gets the block or
  the item.
- At most 8 `template CodeBlock` and 64 `template Bullet` in one Document,
  and none in a Document in a `repeat`'s row.

Wrong: the padding is no word of the template's line.

```gogo error=G9023
Document talk width=fill, height=fill {
    template CodeBlock for_type=sh, padding=4 {
        Row {
            CodeLines
            Button copy text="Copy", on:activate=CopyCode
        }
    }
}
```

Right: the room around the boxes is a box's.

```gogo
Document talk width=fill, height=fill, text=rich"""
        ```sh
        cargo test
        ```
    """ {
    template CodeBlock for_type=sh {
        Row padding=4 {
            CodeLines
            Button copy text="Copy", on:activate=CopyCode
        }
    }
}
```

## G9021 — `Tree` rules

A `Tree` is a List whose rows sit at levels, and its own rules are
these. Its rows lie top to bottom, so it takes no `layout` block, and a
`template TreeItem` takes no `for_layout=`. Its `repeat` needs `by`: a
row is known by its key (the rows that are open are kept by it, and a
handler carries it). For the same reason a `TreeItem` line written out
in the Tree's body needs a name: its name is its key. A `level=` a file
writes out is a whole number from 0. `when opened` and `when leaf`
answer a `TreeItem` and no other node. A `Tree` in a repeat's row is not built yet. (A Tree's other rules are a List's, under the List's codes: one
`repeat` or rows written out, G9010; one root a row, G9011; one
`empty { }` beside a `repeat` and none without one, G9016.)

As a warning: `when open` or `when expanded` in a Tree's row, in a file
that has an arrangement of that name. It builds, and follows the
arrangement; a row that is open is `when opened`.

Wrong: the `repeat` names no key, so the Tree cannot tell which row is
open after the rows are handed again.

```gogo error=G9021
Tree files width=fill, height=fill {
    empty { }
    repeat rows { TreeItem { Label text="a file" } }
}
```

Right:

```gogo
Tree files width=fill, height=fill {
    empty { }
    repeat rows by $item.path {
        TreeItem level=$item.level, leaf=$item.is_file { Label text=$item.path }
    }
}
```

## G9020 — `Tabs` rules

A `Tabs` holds its `template` lines and one `layout` block, and the
block holds the tabs: `Tab` lines written out, each with a name, and at
most one `repeat … by` whose row is one named `Tab`. The `layout` block
is required: it says whether the tabs are a strip (`layout Row`) or lie
down a side (`layout Column`). A `Tabs` needs a name, and so does each
`Tab`: the build names the enum of the tabs from them (`Tabs tabs` with
`Tab home` gives `Tab::Home`). One tab is picked at the start, so at
most one says `selected=true`, and the `repeat`'s `Tab` never does. A
`Tabs` has no `empty { }`. A `Tab` is written nowhere but in a Tabs'
`layout` block. A `Tabs` in a repeat's row is not built yet, and one in a
widget's body needs a name on each copy of the widget (`Sections top`),
for code finds it by that name.

Wrong: the tabs are written in the Tabs' body, so nothing says how they
lie.

```gogo error=G9020
Tabs tabs {
    Tab home { Label text="Home" }
    Tab files { Label text="Files" }
}
```

Right:

```gogo
Tabs tabs width=fill, height=hug {
    layout Row spacing=2 {
        Tab home { Label text="Home" }
        Tab files { Label text="Files" }
    }
}
```

## G9019 — `template` rules

A `template ListItem` line holds the body a List's rows with none take.
It is written in the List's body; it names the kind of the List's rows;
its line takes what rows it is for, first (`for_layout=`, one of Row,
Column, Flow, Tiles, or `for_type=`, a word of your own), how tall they
are (`row_height=`) and `$params`, and nothing else; it holds one node,
with `when` lines beside it. A List has one template a layout, and at most one with no
`for_layout=`, which serves the layouts the others leave. When a row
leans on a template, each layout the List can have needs one: the layout
its block writes, and each one a `when` writes. A `$param` is not named
as a word the row takes itself, and the node of a template a layout
takes no `visibility=` (the List shows and hides it). A template a
layout has no word without a name in its `when` lines: such a word is
the row's, and the row is one box for every layout, so it goes on the
row's own line.

With a `template … for_type=folder`, a row says its type
(`type=$item.type`, or `type=folder` when the file writes the row out).
There is one template a type and at most one with no `for_type=`, for
the types the others leave. A List has templates for layouts or for
types, not for both, and a Tabs has none for types. A row that says a
type no template is for, or says none where every template is for one,
is refused.

Wrong: the List starts as a column, and its one template is for a strip.

```gogo error=G9019
List picker {
    template ListItem for_layout=Row, $title="" { Label text=$title }
    empty { }
    repeat tasks by $item.id { ListItem title=$item.title }
}
```

Right: `for_layout=Column`, or no `for_layout=` at all.

## G9018 — a `repeat` inside another repeat's row

Code fills a repeat by its name, once for the page. Inside another
repeat's row every outer row would hold a repeat with that one name, and
none of them could be given rows. Put the data into one repeat: a header
item and its member items in one list, each kind of row drawn by what
its fields say.

Wrong:

```gogo error=G9018
Column {
    repeat groups by $item.id {
        Column {
            Label text=$item.title
            repeat members by $item.id { Label text=$item.name }
        }
    }
}
```

## G9101 — `set_items` refused whole (runtime)

The repeat is not keyed, or one item cannot fill the row: a field the
row reads is missing, or holds another type than its property takes (a
whole number in `text=`, text in `color=`, a word the property does not
have) — the assignment is refused WHOLE and the last good rows stand.
The message names the item, the field and the property. `set_item`
refuses its one item for the same reasons.

## G9102 — item key shape (runtime)

Keys are strings or whole numbers, never floats, never mixed types in
one assignment.

## G9103 — duplicate item key (runtime)

Two items carry one key; every row keys uniquely. The message names
both positions.

## G9104 — `selected` write refused (runtime)

`select=off` has no selection to write; `select=one` takes at most one
key; duplicate keys are refused. The last good selection stands.

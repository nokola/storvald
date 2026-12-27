# Accessibility

What gogo does today for a person who uses the keyboard or a screen reader,
what it does not do yet, and the two things an author adds.

## What works today

- **Visible focus** — every button shows a focus ring for key-driven
  focus, and ONLY then: a tap moves focus without showing it, so no ring is
  left standing after every touch. `when focused` replaces the ring with
  your own look; `when focus_within` lights the container while a
  descendant holds focus (the settings-row pattern). Text fields indicate
  on any focus — the caret is coming.
- **The keyboard reaches everything a tap reaches** — Tab and Shift-Tab
  walk the page in file order (a control inside a Panel before the
  control written after that Panel; a list's rows where the list is
  written), the arrows move to the nearest control in
  their direction, Enter/Space activate. A focused Slider steps with the
  arrows and Home/End; a focused Toggle takes them as its two sides.
  `keyboard_target=off` takes a control out of that walk (a touch-only
  app bar).
- **Lists have a keyboard cursor** — the arrows walk the rows, Enter
  selects and activates, and a List scrolls just enough to keep the
  focused row in view.
- **A screen reader reads the page and uses it**, on Windows and macOS, in a
  program on TurboDot: each control with its name, its state and its value,
  each row with its place in the list, a Document's headings and links, a
  field's lines and caret. What it presses, your handlers hear as a tap.

## What is not there yet

- **No screen reader on Linux and Android.**
- **A long text is read as far as it shows.** Of a Document and a List a
  reader gets what is in view and a little around it; it reads on after a
  scroll.
- **What comes by itself is not said** unless your code says it: a toast, a
  reply that grows. In a program on TurboDot, `host.platform.announce("Saved")`.
- **No reduce-motion switch** and no speed setting for animations.
- **No lint for small touch targets.** `touch_target=off` is accepted and
  nothing warns. A small control gets a finger's room with
  `touch_margin=`: `Button close 20x20, touch_margin=12` draws 20 wide
  and takes a finger 44 wide.

## What you add

**1. A name where there are no words.** A reader calls a control by the first
of these it finds:

1. its `accessibility_name=`;
2. its `text=`;
3. the words of the Labels in it: a row of a list, a button with a picture
   and a Label;
4. for a Slider, a Toggle, a Check, a DropDown and an Input, the words right
   before it in its Row or Column; for a Toggle and a Check with none there,
   the Label right after it;
5. an Input's `placeholder_text=`.

For a widget with a `behavior`, 4 comes before 3: the words in it say where it
stands. One with two words in it, `On | Off`, is read by the word it stands
on.

So a button with a picture alone needs a name:

```gogo
Row spacing=8 {
    Button undoButton 44x44, text="↶", accessibility_name="Undo"
    Button redoButton 44x44, text="↷", accessibility_name="Redo"
}
```

The name takes a translation key like any displayed string
(`accessibility_name="Undo"/undoKey`). A picture is read only when it has a
name.

To see what a reader gets, print `program.access_outline()`: a button
without a name is a line `Button`.

**2. Keep an indicator when you restyle focus.** Replacing the default
ring is fine — replacing it with nothing strands keyboard users. Make
the `when focused` look clearly distinct from resting (a shade plus motion
reads better than a faint tint):

```gogo
style MenuEntry min_height=44 {
    transition duration=0.1, easing=cubic_out
    when focused background=alpha(accent, 0.3), scale=1.05
    when disabled opacity=0.4
}
Button startButton .MenuEntry text="Start"
```

## Worked example — a game settings menu

Rows highlight while a control inside them has key focus (`focus_within`). A
reader calls the slider "Music volume" and the toggle "Mute effects", by the
Labels before them:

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
}
```

See also: the `focused` and `focus_within` cards (the visible-focus rules
in full), `keyboard_target`, `touch_target` and `touch_margin`.

Where the boxes go that a page puts into a widget.

```gogo
widget Card {
    Panel background=panel, corner_radius=6, padding=12 {
        slot
    }
}

Card { Label text="I fill the slot", font_size=14 }
```

A widget can have more than one, with names: `slot header { Label text="untitled" }`. What is in the braces shows when the page puts nothing there. The page fills it with a `slot header { … }` of its own, and its other boxes go into the `slot` with no name.

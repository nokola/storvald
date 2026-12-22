<!-- also: state screen.portrait, state screen.landscape, state screen.portraitSmall, state screen.portraitMedium, state screen.portraitLarge, state screen.landscapeSmall, state screen.lotsOfSpace -->
How the page is on another screen. You can ask two things:

- **Which way it stands**: `when screen.portrait`, higher than wide, or `when screen.landscape`.
- **How much room there is**: `when screen.portraitSmall`, `portraitMedium`, `portraitLarge`, `landscapeSmall` or `lotsOfSpace`.

```gogo
when screen.landscape {
    optionsPane.halign = left    // in place of what its own line says
    optionsPane.width = 280      // all else stays as its line says
    optionsPane.margin_left = 60
    hintLabel.opacity = 0.5
}

Layers stage {
    Panel optionsPane margin_left=60, margin_right=60, valign=top, height=200
    Label hintLabel text="rotate me", halign=center, valign=bottom
}
```

- **For "is it sideways?"** ask which way it stands: `lotsOfSpace` is a large tablet held either way.
- **Both hold at once**, so one property can hang on one of them only. To ask for the two together: `when screen.landscape screen.lotsOfSpace`, which way first.
- **Together with an arrangement**: `when expanded screen.landscapeSmall`, the arrangement first.
- **Where two blocks set the same thing**, the one with more conditions counts, else the later one in the file.
- **What can change**: how a box looks, the size of any box, its `halign=` and `valign=`, the margins of a box in a `Layers` or a `View`, and where a box is (`seat`). A `min_width=` on the box holds in it too.
- **It changes at once**, as the window does. No `transition` applies.
- **In a style or a box** it works too: `when screen.landscape opacity=0.5`.

TurboDot tells gogo the screen's size. Another program does it with `Runtime::set_screen`.

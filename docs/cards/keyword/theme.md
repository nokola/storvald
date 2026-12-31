What the boxes of a page share. It has these forms:

- **`theme { … }`** at the top of a file: `$values`, colors, and how each kind of box looks. A `$value` can stand outside of it too.
- **`theme dark { … }`**: other values, for as long as the code picks `dark` (`Runtime::set_theme_variant`).
- **`theme { accent = #8C5BFF }`**: the color that switches, sliders and marks have. Code can give all pages another while the app runs: `host.nav.set_accent(color)`.
- **`theme font_size=15`** in a box: the size of every text in it that has none of its own.

```gogo
$accent = #E51400
theme dark {
    $accent = #FF6B4A     // while the page is dark
    red = #FF5C49         // gogo's own color names too
}

View root {
    theme font_size=15    // each Label in the page with no size of its own
    Column spacing=6 {
        Label themed text="reads the subtree default"
        Rectangle stripe color=$accent, size=140x10
    }
}
```

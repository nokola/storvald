<!-- also: property italic -->
`font_weight=` says how heavy a box's own letters are, `italic=true` makes them lean.

```gogo
$body = font_family {
    light = "res://fonts/Body-Light.ttf"
    regular = "res://fonts/Body-Regular.ttf"
    italic = "res://fonts/Body-Italic.ttf"
    bold = "res://fonts/Body-Bold.ttf"
}

theme {
    font = $body
}

View page {
    Column spacing=6 {
        Label title text="Brushes", font_weight=light, font_size=32
        Label name text="Soft round", font_weight=bold
        Label note text="Not saved yet", italic=true
    }
}
```

The weights: `thin`, `extra_light`, `light`, `regular`, `medium`, `semibold`, `bold`, `extra_bold`, `black`. They are the numbers 100 to 900, and a number is taken too: `font_weight=450`.

- **A family gives the file.** A `font_family` names one font file for each weight, and `italic` or `<weight>_italic` for the leaning ones. A box whose `font=` is the family draws in the file of its weight, or the nearest one the family has.
- **One file** (`font="res://fonts/Body.ttf"`) has one weight. From `semibold` up its letters are drawn thicker, or are the file's own bold where the file is a variable font. A lighter weight changes nothing.
- **No file for it.** A weight from `semibold` up with no file that heavy is the heaviest file, drawn thicker. `italic=true` with no italic file is the upright file, leaned.
- In a `when` they change nothing but the letters. The box keeps the room of its bold words, so a tab that turns bold moves no other.

The words are the box's own: a Label in a Button writes its own. A few words of a text are bold with stars: `text=rich"A **big** one"`. Where the font is a family they are in its bold file, whoever writes the text: the page's file, Markdown or code.

<!-- also: property italic -->
`bold=true` makes a box's own words bold, `italic=true` makes them lean. In a `when` they change nothing but the letters: the box keeps the room of its bold words, so a tab that turns bold moves no other.

```gogo
Column spacing=6 {
    Label title text="Brushes", bold=true
    Label note text="Not saved yet", italic=true
}
```

The words are the box's own: a Label in a bold Button writes its own. A few words of a text are bold with stars: `text=rich"A **big** one"`.

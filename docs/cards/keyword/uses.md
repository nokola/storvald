Takes the values, styles, widgets and anims of another file. The path starts at this file's folder.

```gogo partial
uses "styles/theme.gogo"
uses "widgets.gogo"
```

A style or a widget written again later takes the place of the first one. A `$value`, an anim or an arrangement can be written once only.

With no quotes the line names a part of gogo itself. There is one:

```gogo partial
uses gogo.page_transitions
```

The page is built with all thirteen of gogo's own page transitions, for code that picks one while the program runs. A page whose `View` names one needs no line.

When the person presses the tab that is picked already: to go back to the start of what it shows, or to scroll it to the top.

```gogo
Tabs tabs width=fill, height=hug, on:reselect=TabPressedAgain {
    template Tab $title="" {
        Label words text=$title, padding=8
    }
    layout Row {
        Tab home title="Home"
        Tab search title="Search"
    }
}
```

A press on another tab raises `change`.

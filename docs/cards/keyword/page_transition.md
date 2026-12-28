<!-- also: line forward_enter, line forward_exit, line back_exit, line back_enter, property page_transition -->
How a page comes onto the screen and leaves it. The block has a name and four slots, and the page's `View` names the block.

```gogo
page_transition slide {
    forward_enter {
        translate.x from=60, to=0, duration=0.3, easing=cubic_out
        and opacity from=0, to=1, duration=0.24
    }
    forward_exit { }
    back_exit {
        translate.x to=60, duration=0.2, easing=cubic_in
        and opacity to=0, duration=0.2
    }
    back_enter {
        translate.x from=-30, to=0, duration=0.2, easing=cubic_out
    }
}

View page page_transition=slide {
    Label words text="Settings", halign=center, valign=center
}
```

- `forward_enter` plays when the page opens, `forward_exit` when another page opens over it, `back_exit` when Back takes it away, `back_enter` when the page over it has left.
- Write all four. A slot that does nothing is `forward_exit { }`.
- A step names no node and moves the whole page. `each page_item { }` moves each box marked `page_item=true`.
- `each page_strip columns=8 { }` in the place of `each page_item` cuts a picture of the page into eight strips side by side and moves each; `rows=6` cuts it into six, one under another.
- `wait_for_completion=true` on an exit slot: the other page comes in once this one is gone.
- gogo has thirteen of its own, which a `View` names with no block and no `uses`: `turnstile`, `feather`, `continuum`, `ripple`, `swivel`, `tiles`, `zipper`, `domino`, `flap`, `burst`, `revolve`, `blinds`, `louvers`. A block of yours with the same name is used in its place.
- Code gives a page any of gogo's own while the program runs: `host.ui.set_page_transition(OwnPageTransition::Tiles)`.
- To read one of gogo's own, hold Ctrl and click its name, or press F12 on it. "Copy into my project" under it makes it yours to change.
- Put the block and a style that names it in one file, and every page that `uses` the file moves the same way.

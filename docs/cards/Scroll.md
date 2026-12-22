Scrolls one box that is larger than itself. Give the `Scroll` a size and let what is in it grow. A finger drags it, the mouse's wheel turns it. A drag that starts on a button scrolls, and does not press the button.

```gogo
Scroll height=100, width=hug {
    Column spacing=8 {
        Label text="a long list..."
        // ...
    }
}
```

- **Which way**: down. `allow=horizontal` scrolls sideways, `allow=both` both ways.
- **The way it does not scroll**, what is in it is as wide as the `Scroll`: a text with `wrap=true` goes on in the next line there, and a long line is cut at the edge.
- **Its bars**: `bars=auto`, the default, shows them over the content, while the mouse is on it or it scrolls. `reserve` keeps room for them beside it, `always` and `never` do as they say. It scrolls with `never` too.
- **As high as what is in it, up to a limit**: `height=hug` with `max_height=`. With `height=hug` alone it never scrolls.

```gogo
Scroll menu width=hug, height=hug, max_height=300, bars=never {
    Column spacing=4 {
        Button newGame text="New Game"
        Button cont text="Continue"
    }
}
```

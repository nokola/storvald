Touch-pannable scrolling (a pan cancels the child's press). One child; size the Scroll, let the content grow. With no `allow=` a Scroll pans down only: its width is a box's width like any other, and a `hug` height fits the content, so nothing is left to scroll. `allow=vertical|horizontal|both` names the pan axes outright (listed axes scroll, the rest are off): a strip that pans sideways is `allow=horizontal`. A menu hugs its width and pans down:

```gogo
Scroll height=100, width=hug {
    Column spacing=8 {
        Label text="a long list..."
        // ...
    }
}
```

On an axis that does not pan, sideways by default, the content is held to the Scroll: a `fill` column is the Scroll's width, wrap text wraps there, and one line too long to wrap is cut at the edge on its own instead of widening every row with it.

`bars=auto|never|always|reserve` says when the scroll bar shows — `auto` (default) over the content, coming and going with the mouse and the scroll; `never` hides it but the axis still pans (the handheld look); `reserve` comes and goes beside the content, in room held for it; `always` is always there. The mouse drags a bar; a finger drags the content.

A capped hug axis scrolls PAST its cap: `height=hug, max_height=300` follows the content up to 300 epx, then the axis scrolls — the `List` doctrine, on Scroll. The Scroll's own minimum stops at the cap, so it works under containers too:

```gogo
Scroll menu width=hug, height=hug, max_height=300, bars=never {
    Column spacing=4 {
        Button newGame text="New Game"
        Button cont text="Continue"
    }
}
```

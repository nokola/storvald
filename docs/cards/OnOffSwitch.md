A switch with its two words in it, for a page of settings: the page's `accent` color stands under "On" only, so a glance tells which are on.

```gogo
Row spacing=12 {
    Label text="Music", valign=center
    OnOffSwitch music value=1, on:changed=MusicChanged
}
// in code: Handler::MusicChanged(true)
```

- **`value=1`** starts it on.
- **`on:changed=`** comes once it rests on its other side.
- **Code** turns it with `host.ui.set_checked(NAMES.music.root, true)`, and reads it with `is_checked`.
- A tap flips it, a drag settles on the nearer side. Enter and Space flip it too.
- `slot.thumb.background=` and `slot.track.background=` are its colors, `when selected` how it looks on.
- In another language "On" and "Off" are the keys `switchOn` and `switchOff`.

For a plain switch with your own words beside it: `Toggle`. OnOffSwitch is written in gogo, and needs no `uses`. A widget of your own called `OnOffSwitch` is used in its place.

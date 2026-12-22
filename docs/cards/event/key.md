When a key is pressed while the box has the keyboard. A `Surface` with this line hears every key, as a game or a terminal does. An `Input` tells of Enter at every press, and of the keys it has no use for: Up, Down, Page Up, Page Down.

```gogo
Column spacing=8 {
    Input find width=200, on:edit=FindTyped, on:key=FindKey
    Surface game 200x120, draw=commands, interactive=true, on:key=GameKey
}
```

The event has the key and the ones held with it (`EventKind::Key { key, mods }`).

When the mouse wheel turns over a box. The box needs `interactive=true`, and takes the turn before a Scroll around it does.

```gogo
Surface map 240x160, draw=commands, interactive=true, on:wheel=MapTurned
```

The event says how many notches (above 0: away from the person), where, and what is held.

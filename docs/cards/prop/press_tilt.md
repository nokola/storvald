With `press_tilt=true` a box that takes a press leans away under the finger while it is held, as a tile of Windows Phone does: pressed at its right edge, that edge goes back. It lies back flat when the finger lifts.

```gogo
style Tile width=150, height=150, corner_radius=0, press_tilt=true

Button mail .Tile text="Mail"
```

- It plays by itself and moves nothing else on the page. A wide box leans less than a small one.
- `tap_pulse=true` is the swing after a tap. A box may say both.

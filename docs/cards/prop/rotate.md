How far a box is turned, in degrees, clockwise, around its middle. The boxes beside it stay.

```gogo
anim spin repeat=forever {
    dial.rotate from=0, to=360, duration=1, easing=linear
}
Circle dial width=40, height=40, color=accent, on:show=play(spin)
```

`pivot=` names another point to turn around.

In an anim, `rotate.y` and `rotate.x` turn the box in 3D: `rotate.y` about the line that goes up and down through its pivot, as a door turns, and `rotate.x` about the line that goes across, as a flap does. The side that goes away draws smaller.

```gogo
anim open {
    door.rotate.y from=0, to=70, duration=0.4, easing=cubic_out
}
Panel door 60x90, background=accent, pivot=0x0.5, on:show=play(open)
```

A positive `rotate.y` takes the right side away, a positive `rotate.x` the top.

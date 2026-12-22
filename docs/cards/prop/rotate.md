How far a box is turned, in degrees, clockwise, around its middle. The boxes beside it stay.

```gogo
anim spin repeat=forever {
    dial.rotate from=0, to=360, duration=1, easing=linear
}
Circle dial width=40, height=40, color=accent, on:show=play(spin)
```

`pivot=` names another point to turn around.

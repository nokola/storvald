For a 3D world in a `Surface draw=gpu`: what your code draws nearer hides what is farther, in whatever order it draws.

```gogo
Layers width=fill, height=fill {
    Surface world draw=gpu, depth=true, width=fill, height=fill
    Label score text="0", halign=right, valign=top
}
```

- gogo's own boxes know no depth. The Label above is over the world, however near that is.
- One Surface with `depth=true`, on any page, gives every frame of the program a depth buffer. A program with none pays nothing. So write it on the Surface's line, not in a `when`.
- Your code starts with a depth of 1.0, the far end. Two such Surfaces don't see each other's depth.
- In such a program, every pipeline you draw with in a `draw=gpu` Surface names the depth buffer's format, with `depth=true` or without. Your code is given the format.

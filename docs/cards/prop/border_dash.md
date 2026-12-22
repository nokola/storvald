Makes a box's border dashes: the first number is how long a dash is, the second the room after it, and so on round the box. They count in thicknesses: `[4, 2]` on a border 2 thick is a dash of 8, then 4 of room. `[3]` is a dash and a gap alike.

```gogo
Panel drop 200x80, border_color=accent, border_thickness=2,
    border_dash=[4, 2]
```

It needs `border_thickness=` and `border_color=`: with no border there is nothing to cut.

<!-- also: property scale.x, property scale.y -->
How large a box is drawn, from its middle: 1 is its own size. `scale.x` and `scale.y` are for one way. The boxes beside it stay where they are.

```gogo
style Pressy {
    transition any -> held duration=0.05
    transition held -> any duration=0.2
    when held scale=0.97
}
Button okButton .Pressy text="OK"
```

`zoom=` makes a box larger and makes room for it. `pivot=` names another point to grow from.

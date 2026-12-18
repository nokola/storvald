RETIRED — the Godot addon's word: a widget's behavior was a GDScript file
there. A widget names its input behavior with `behavior` now:

```gogo partial
widget Knob $value=0, $min=0, $max=1 {
    behavior slider by $value in $min..$max   // or a behavior of your own
    ...
}
```

A `script` line is a build error pointing here (G0082); a widget that
takes its input in code has a `code` line and writes
`on:pointer=<Handler>` on a body node (plus `keys` for the groups it
wants).

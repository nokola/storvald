A part of a ring. `from=` is where it starts and `sweep=` how far it goes: degrees, clockwise, with 0 at the top. Without them it is a whole ring.

```gogo
Arc gauge 48x48, from=-90, sweep=180, thickness=3, color=red
```

It is as large as fits its box, and `thickness=` goes inward from there.

In a knob, draw the whole ring in a `slot` and let the slot show a part of it: `automatic=arc(from=…, sweep=…) by $value in $min..$max`. A ring that covers no more than the knob's range takes the same `from=` and `sweep=`.

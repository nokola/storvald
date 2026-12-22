<!-- also: property autorepeat_per_sec, property autorepeat_speed_up_sec -->
A Button that repeats while it is held: the "+" of a number, an arrow that scrolls. `autorepeat_after_sec=` is how long the press lasts before it repeats, `autorepeat_per_sec=` how often it repeats then. `on:autorepeat=` hears each time.

```gogo
Button plus text="+", 40x40, autorepeat_after_sec=0.5,
    autorepeat_per_sec=[5, 30], autorepeat_speed_up_sec=0.9,
    on:activate=StepUp, on:autorepeat=StepUp
```

`autorepeat_per_sec=10` keeps one pace. `[5, 30]` starts at 5 a second and goes up to 30, in the seconds that `autorepeat_speed_up_sec=` says.

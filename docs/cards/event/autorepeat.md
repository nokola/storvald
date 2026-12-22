Again and again while a Button is held, at the pace that `autorepeat_after_sec=` and `autorepeat_per_sec=` say.

```gogo
Button plus text="+", 40x40, autorepeat_after_sec=0.5, autorepeat_per_sec=10,
    on:activate=StepUp, on:autorepeat=StepUp
```

The press itself raises `activate` when it lifts: name the same handler for both.

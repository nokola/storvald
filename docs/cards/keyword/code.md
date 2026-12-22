The Rust struct behind each of these widgets, by its full path. The widget's `on:` lines then name handlers of that struct, not of the page, and the struct raises the widget's signals.

```gogo
widget Stepper {
    code crate::stepper::Stepper
    signal changed(i32)
    Row spacing=8 {
        Button minus text="-", 40x40, on:activate=StepDown
        Label value text="0", width=40
        Button plus text="+", 40x40, on:activate=StepUp
    }
}
View counterPage {
    Stepper count on:changed=CountChanged
}
```

The build writes `StepperHandler`, `StepperSignal` and `StepperNames` for it. The struct implements `Widget`: `new` with its names, `handle` for its handlers. A placement needs a name (`count`): the page keeps the struct in a field of that name.

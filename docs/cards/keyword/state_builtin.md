In a widget: which states gogo keeps for it. They are `hovered`, `focused`, `focus_within`, `disabled`, `held` and `selected`. A `when` on the widget can ask only for those that this line lists.

```gogo partial
widget Knob $value=0, $min=0, $max=1 {
    behavior slider by $value in $min..$max
    state_builtin hovered, focused, disabled
    ...
}
```

- `focused` also lets Tab and the arrow keys reach the widget.
- `held` holds while it is pressed or dragged.
- `selected`, in a widget with a `behavior`, holds while its value is past the middle.

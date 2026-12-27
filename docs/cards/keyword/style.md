A look with a name. A box takes it with `.Name`, and what the box says itself counts more.

```gogo
style ToolButton min_height=36 {
    transition any -> held duration=0.05, easing=cubic_out
    transition held -> any duration=0.2,  easing=cubic_out
    when held background=alpha(white, 0.13)
}

Button paintButton .ToolButton text="Paint"
```

It can hold `when`, how the box looks while it is pressed or picked, and `transition`, how long that change takes. With `extends=` it starts from another style.

The side of its box where a `Popup` opens: `top`, `bottom`, `left` or `right`. Each Popup needs it.

```gogo
View page {
    Button more {
        Label text="More"
        Popup hint side=right {
            Label text="More choices"
        }
    }
}
```

- It touches that side from outside: with `side=top` it stands on the box.
- One that would reach over the page's edge is moved back in, and may then cover a part of its box. It does not change sides.
- A `when` can write it: `when screen.landscape hint.side = left`.

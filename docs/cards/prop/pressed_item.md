On a `page_transition`: `pressed_item=last` holds the item the person pressed back until every other one has started to leave, as a pressed tile of Windows Phone does. `in_order` when not written: it leaves at its place in the block's `order=`.

```gogo
page_transition rows order=top_down, stagger_by=0.05, pressed_item=last {
    forward_enter { }
    forward_exit {
        each page_item { opacity to=0, duration=0.2 }
    }
    back_exit { }
    back_enter { }
}

View page page_transition=rows {
    Column spacing=8 {
        Button first page_item=true, text="Milk"
        Button second page_item=true, text="Bread"
        Button third page_item=true, text="Eggs"
    }
}
```

- A press on "Milk": "Bread" and "Eggs" fade first, "Milk" after them.
- It holds for `forward_exit` and `back_exit`. After a key no item was pressed, and none is held back.

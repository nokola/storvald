On a `page_transition`: which item starts first. `file` is the order they are written in.

```gogo
page_transition rows order=bottom_up, stagger_by=0.05 {
    forward_enter {
        each page_item { opacity from=0, to=1, duration=0.2 }
    }
    forward_exit { }
    back_exit { }
    back_enter { }
}

View page page_transition=rows {
    Column spacing=8 {
        Label first page_item=true, text="Milk"
        Label second page_item=true, text="Bread"
    }
}
```

The words: `file`, `top_down`, `bottom_up`, `left_right`, `diagonal`, `from_tap`, `random`. `from_tap` starts with the item nearest to where the person pressed, and is `top_down` after a key.

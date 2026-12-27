On a `page_transition`: how wide the camera sees the boxes the block turns with `rotate.x` and `rotate.y`, in degrees from 1 to 170. A wide one turns deep, a narrow one almost flat. 57 when not written, as on Windows Phone.

```gogo
page_transition deep_turn pivot_page=0x0.5, field_of_view=100 {
    forward_enter { rotate.y from=-80, to=0, duration=0.35, easing=expo_out }
    forward_exit { rotate.y to=50, duration=0.25, easing=expo_in }
    back_exit { rotate.y to=-80, duration=0.25, easing=expo_in }
    back_enter { rotate.y from=50, to=0, duration=0.35, easing=expo_out }
}

View page page_transition=deep_turn {
    Label title text="Settings"
}
```

- The camera is in front of the page's middle, as far away as makes the page's longer side fill its view: a wider view puts it nearer.
- A box that an anim turns outside a `page_transition` keeps 57 degrees.

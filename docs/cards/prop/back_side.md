On a `page_transition`: `hidden` draws no item that the camera sees from behind. `shown`, as with no word, draws it as a mirror image.

```gogo
page_transition cube pivot_page=0.5x0.5, pivot_depth=0.5, back_side=hidden {
    forward_enter { rotate.y from=-90, to=0, duration=0.5, easing=cubic_in_out }
    forward_exit { rotate.y to=90, duration=0.5, easing=cubic_in_out }
    back_exit { rotate.y to=-90, duration=0.5, easing=cubic_in_out }
    back_enter { rotate.y from=90, to=0, duration=0.5, easing=cubic_in_out }
}

View page page_transition=cube {
    Label title text="Settings"
}
```

- A box that turns about its own middle shows its back past 90 degrees. With [`pivot_depth=`](pivot_depth.md) it does so sooner: a camera in front of a cube sees a side face from behind.

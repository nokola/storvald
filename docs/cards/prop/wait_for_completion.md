On `forward_exit` and `back_exit` of a `page_transition`. `true`: the other page comes in once this one is gone. Without it both move at the same time.

```gogo
page_transition fade {
    forward_enter { opacity from=0, to=1, duration=0.2 }
    forward_exit wait_for_completion=true {
        opacity to=0, duration=0.2
    }
    back_exit wait_for_completion=true {
        opacity to=0, duration=0.2
    }
    back_enter { opacity from=0, to=1, duration=0.2 }
}

View page page_transition=fade {
    Label words text="Settings", halign=center, valign=center
}
```

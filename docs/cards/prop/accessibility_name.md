What a screen reader says for a box. Needed where there are no words: a button with a picture alone, a slider with no Label before it.

```gogo
Row spacing=8 {
    Button undo text="↶", 44x44, accessibility_name="Undo"
    Label title text="Volume", valign=center
    Slider volume width=120, value=40
}
```

A box with words is called by them, and a control after a Label by that Label: the slider here is "Volume" already. Say what it does ("Undo"), not what it looks like.

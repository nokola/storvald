In a `style`: the kind of box the style is for, first on its line. The build then checks each word of the style against that kind, and the style can change a control's parts.

```gogo
style Loud for=Button, background=accent, font_size=18 {
    when hovered opacity=0.9
}

Button start .Loud text="Start"
```

In a `widget`: `widget Swatch for=Button` makes the widget a Button with another inside, so it takes a press as one.

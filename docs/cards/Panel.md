A box with a look: `background=`, `corner_radius=`, and `border_color=` with `border_thickness=`. `padding=` keeps what is in it away from its edges. With none of these it draws nothing.

```gogo
Panel card background=#27282C, corner_radius=6, padding=12 {
    Label text="content with breathing room", font_size=14
}
```

A file can start with a `Panel` instead of a `View`. It then makes a part, such as a toast or a progress bar, not a whole page.

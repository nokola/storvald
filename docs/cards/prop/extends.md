What a `style` starts from: all of that style, with its `when` and `transition`. What the new one says itself counts more.

```gogo
style Base min_height=36, corner_radius=6
style Warn extends=Base, background=danger {
    when held background=alpha(danger, 0.7)
}
Button deleteButton .Warn text="Delete"
```

The other style can be in a file that this one `uses`, and can start from another one itself.

How your code fills a `Surface`. Each Surface needs it.

- **`draw=picture`**: your code gives one picture. It is drawn as an Image is, with `fit=`, `window=` and `sampling=`.
- **`draw=commands`**: your code gives gogo's own draw commands. gogo keeps them from frame to frame.
- **`draw=gpu`**: your code draws with the graphics card itself.

```gogo
Surface preview 240x80, draw=picture, fit=distort
Surface chart draw=commands, width=200, height=120
```

A `when` can't change it.

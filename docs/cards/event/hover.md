When the mouse moves over a box with no button down, and once more as it leaves. For code that draws under the mouse. The box needs `interactive=true`.

```gogo
Surface canvas 240x160, draw=commands, interactive=true, on:hover=MouseMoved
```

To change how a box looks under the mouse, no code is needed: `when hovered background=…`.

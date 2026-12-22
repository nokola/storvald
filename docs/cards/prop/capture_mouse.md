Gives a `Surface` the mouse for itself: the cursor is gone, and a move does not end at the edge of the screen. A game turns its camera that way.

```gogo
Surface world draw=gpu, depth=true, width=fill, height=fill,
    interactive=true, on:pointer=turn, on:hover=turn, on:wheel=zoom,
    capture_mouse=true
```

- Write true or false in the file, in a `when` or from code: true as play starts, false at a pause.
- It counts while the Surface's page is on top and the window has the keyboard. A page that opens over it has the cursor back by itself.
- The Surface then hears all that the mouse does: moves with `on:hover=`, moves with a button down and every button with `on:pointer=`, the wheel with `on:wheel=`.
- `dx` and `dy` of a move are the mouse's own steps, not sped up by the system. Multiply them by a number of your own.
- Nobody can press a button without a cursor: give them a key that ends it, such as Esc.
- One Surface of a page has it at a time, the first in the file that asks.

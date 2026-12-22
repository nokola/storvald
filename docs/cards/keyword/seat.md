A place that another box can move to: a bar that is below on a phone and beside on a tablet. `seat sideSeat` keeps the place. `savedStack.seat = sideSeat` in a `when` moves the box there. When the `when` ends, the box goes back.

```gogo
Row {
    Column mainColumn {
        Rectangle recents color=#444444FF, 36x180
        // savedStack is here most of the time
        Column savedStack {
            Rectangle saved color=#888888FF, 36x36
        }
    }
    seat sideSeat                    // its place on a wide screen
}

when screen.landscapeSmall {
    savedStack.seat = sideSeat
}
```

- Leave the seat empty, and write the box where it is most of the time.
- An empty seat takes no room, but in a `Row` with `spacing=` it counts as one box more. A size on its line (`seat socket width=200`) keeps that room.
- One box at a time can be in it.
- The `when` is one at the top of the file: a screen's size, an arrangement, or both. Of two that hold, the one with more conditions counts, else the later line.
- The box moves at once. With a `transition` for the arrangement it glides.

```gogo
arrangement previewAbove

when previewAbove {
    ball.seat = aboveSeat
}

Row strip {
    Column ballHome {
        Rectangle ball color=#888888FF, 40x40
    }
    seat aboveSeat
}
```

`home` is the box's own place. Write it in a `when` with more conditions than the one that moved the box away:

```gogo
arrangement open

when screen.landscapeSmall {
    band.seat = barSlot        // closed: the band is in the bar
}
when open screen.landscapeSmall {
    band.seat = home           // open: the band is at its own place
}

Column page {
    Column homeCol {
        Rectangle band color=#444444FF, 120x30
    }
    Row bar {
        seat barSlot
        Rectangle dots color=#666666FF, 20x20
    }
}
```

A `slot` is something else: there a page puts its boxes into a widget.

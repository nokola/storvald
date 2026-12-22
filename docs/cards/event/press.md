<!-- also: event release -->
When a press on a box starts (`on:press=`) and when it ends (`on:release=`), wherever it is let go. Each start has one end, also when a scroll takes the finger over.

```gogo
Button talk text="Hold to talk", on:press=StartTalking, on:release=StopTalking
```

For something done once a press, take `on:activate=`.

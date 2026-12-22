With `release=unused` the memory of an Image's picture is freed once no page has it any more, and it is read again when one does. For large pictures that show now and then. Without it a picture stays ready until the program ends.

```gogo
Image photo source="res://icon.svg", width=200, loading=lazy, release=unused
```

Every line that names the picture must say it: one without keeps the picture. For an atlas, write it on the `atlas` line. A box that hides or scrolls away frees nothing: its page still has the picture.

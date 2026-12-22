The file of an `Image`'s picture.

```gogo
Image logo source="res://icon.svg", width=48, height=48
```

- **`res://path`** is a file of the program. The build looks whether it is there, and puts it into the program.
- **`animals[12]`** or **`toolbar.play`** is one picture of an `atlas`.
- **`""`** is no picture.
- An **`.svg`** is sharp at every size. Its own size is the one in the file. One with a filter, words or a picture in it does not build. It needs TurboDot's `import` feature under `[build-dependencies]`.
- For a picture that your code makes, take a `Surface draw=picture`.

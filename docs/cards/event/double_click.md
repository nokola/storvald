When a box is pressed twice in a row. Each of the two presses raises `activate` first: let that do what is right for both, such as showing a file, and the double click the rest.

```gogo
Button file text="Hero", on:activate=ShowFile, on:double_click=KeepFile
```

No key raises it: give the keyboard another way to the same thing.

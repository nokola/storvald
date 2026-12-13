# Fonts

`Roboto Regular.ttf`, `Roboto Light.ttf`, `Roboto Medium.ttf` and
`Roboto Bold.ttf` are Google's Roboto, unchanged. Copyright 2011 Google
Inc. Licensed under the Apache License, Version 2.0: see `LICENSE-APACHE`
at the top of this repository.

`Roboto Mono Regular.ttf` is Google's Roboto Mono 3.001, unchanged
(`fonts/ttf/RobotoMono-Regular.ttf` of github.com/googlefonts/RobotoMono).
Copyright 2015 The Roboto Mono Project Authors. Licensed under the SIL
Open Font License, Version 1.1: see `OFL.txt` beside it. Its letters are
all one width: the tour shows code in it.

They are here for the tests of `crates/gogo-text` and for the example app.
gogo itself ships no font: a host hands `TextEngine::new` the bytes of its
own.

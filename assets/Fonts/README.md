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

`Sora Variable.ttf` is Sora, unchanged (`ofl/sora/Sora[wght].ttf` of
github.com/google/fonts). Copyright 2019 The Sora Project Authors.
`Geologica Variable.ttf` is Geologica, unchanged
(`ofl/geologica/Geologica[CRSV,SHRP,slnt,wght].ttf` of
github.com/google/fonts). Copyright 2020 The Geologica Project Authors.
Both are licensed under the SIL Open Font License, Version 1.1: see
`OFL.txt`. They are variable fonts: Sora has a weight axis, so its bold
is the file's own, and the tour shows it; Geologica has a slant axis
too, for the tests of a file's own italic.

They are here for the tests of `crates/gogo-text` and for the example app.
gogo itself ships no font: a host hands `TextEngine::new` the bytes of its
own.

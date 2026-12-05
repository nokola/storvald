# The loop's test page

The loop's own tests (`src/start.rs`) show `loop_test_page.gogo`. They
include `built.rs`, that page as `turbodot::build::pages_to_check_in`
builds it. The file is checked in because the crate has no build script.
`tests/loop_page.rs` fails when it is out of date; to write it again, run
`cargo test --test loop_page` in the crate's folder with
`TURBODOT_WRITE_LOOP_PAGE=1` set.

`Roboto Regular.ttf` is Google's Roboto, unchanged. Copyright 2011 Google
Inc. Licensed under the Apache License, Version 2.0: see `LICENSE-APACHE`
beside the crate's `Cargo.toml`.

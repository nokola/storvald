//! Compiles every page in `ui/` when the tour is built.

fn main() {
    turbodot::build::pages("ui");
}

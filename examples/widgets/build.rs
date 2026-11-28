//! Compiles every page in `ui/`. Each widget's file names its struct
//! (`code crate::stepper::Stepper`): the build then writes each page's
//! `Widgets` and the routing.

fn main() {
    turbodot::build::pages("ui");
}

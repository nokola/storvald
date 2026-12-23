//! Compiles the pages in `ui/`, and gives the Windows program its icon, name
//! and version, and no console window.

fn main() {
    turbodot::build::pages("ui");
    turbodot::build::windows_program(turbodot::build::WindowsProgram { name: "My Project", icon: "icon/my-project.ico" });
    // A release's number (`src/updates.rs`).
    println!("cargo:rerun-if-env-changed=MY_PROJECT_BUILD");
}

//! The example programs in `examples/` at the repository's root.

/// Each folder of `examples/` with a `Cargo.toml` has a file
/// `examples/<folder>.rs`, and a row in the README's table of examples.
///
/// Needed because `cargo run --example <folder>` finds an example only by
/// that file, and a newcomer reads the names in the README: an example with
/// neither starts only for someone who knows its package's name.
#[test]
fn each_example_starts_by_its_folders_name_and_is_in_the_readme() {
    let root: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");
    let readme: String = std::fs::read_to_string(format!("{root}/README.md")).expect("README.md is read");
    let mut found: usize = 0;
    let mut missing: Vec<String> = Vec::new();
    for entry in std::fs::read_dir(format!("{root}/examples")).expect("examples/ is read") {
        let folder: std::path::PathBuf = entry.expect("an entry of examples/").path();
        if !folder.join("Cargo.toml").is_file() {
            continue;
        }
        found += 1;
        let name: String = folder.file_name().expect("a folder's name").to_string_lossy().into_owned();
        if !folder.join("examples").join(format!("{name}.rs")).is_file() {
            missing.push(format!("examples/{name}/examples/{name}.rs"));
        }
        if !readme.lines().any(|line| line.starts_with(&format!("| `{name}` | "))) {
            missing.push(format!("a row \"| `{name}` | ... |\" under \"Run the examples\" in README.md"));
        }
    }
    assert!(found > 0, "no example found in {root}/examples");
    assert!(missing.is_empty(), "missing: {missing:#?}");
}

//! `BuildOptions::import_version`: which pictures a build imports again.

use std::cell::Cell;
use std::path::Path;

use gogo_ui::{BuildOptions, build_pages};

/// Red when a save of a page while its program runs live waits for the import of
/// every icon, or when a changed icon keeps its old shape. Or when what the build keeps
/// for itself has an ending that programs name, as `.txt`: Rinko makes all their code
/// again then.
#[test]
fn a_build_imports_what_changed_since_the_last_one() {
    let dir = std::env::temp_dir().join(format!("gogo_imported_files_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("ui")).unwrap();
    std::fs::write(dir.join("ui/page.gogo"), "View v {\n    Column all {\n        Image a source=\"res://a.svg\"\n        Image b source=\"res://b.svg\"\n        Image c source=\"res://c.png\"\n    }\n}\n").unwrap();
    for file in ["a.svg", "b.svg", "c.png"] {
        std::fs::write(dir.join(file), format!("first {file}")).unwrap();
    }
    let count: Cell<u32> = Cell::new(0);
    let import = |file: &Path| {
        let is_svg: bool = file.extension().is_some_and(|it| it == "svg");
        is_svg.then(|| {
            count.set(count.get() + 1);
            Ok([b"outlines of ", std::fs::read(file).unwrap().as_slice()].concat())
        })
    };
    let out = dir.join("pages.rs");
    let build = |import_version: Option<u64>| {
        count.set(0);
        build_pages(&dir.join("ui"), &out, BuildOptions { import: Some(&import), import_version, ..BuildOptions::new(&dir) }).unwrap();
        count.get()
    };
    let imported = |name: &str| std::fs::read_to_string(dir.join("gogo_imported").join(format!("{name}.imported"))).unwrap();

    assert_eq!((build(Some(1)), build(Some(1))), (2, 0));
    let built: String = std::fs::read_to_string(&out).unwrap();
    assert!(built.contains("a.svg.imported") && built.contains("b.svg.imported") && !built.contains("c.png.imported"), "{built}");
    std::fs::write(dir.join("b.svg"), "second b.svg").unwrap();
    assert_eq!((build(Some(1)), build(Some(1))), (1, 0));
    assert_eq!((imported("a.svg").as_str(), imported("b.svg").as_str()), ("outlines of first a.svg", "outlines of second b.svg"));
    assert_eq!((build(Some(2)), build(Some(2))), (2, 0), "other settings, or another importer");
    let mut kept: Vec<String> = std::fs::read_dir(dir.join("gogo_imported")).unwrap().map(|file| file.unwrap().file_name().into_string().unwrap()).collect();
    kept.sort();
    assert_eq!(kept, ["a.svg.imported", "b.svg.imported", "made-of.numbers"]);
    std::fs::remove_file(dir.join("gogo_imported/a.svg.imported")).unwrap();
    assert_eq!(build(Some(2)), 1);
    assert_eq!((build(None), build(None)), (2, 2), "nobody says when the import makes something else");
    let _ = std::fs::remove_dir_all(&dir);
}

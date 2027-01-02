//! `BuildOptions::embed_paths`: how a built file names each font and
//! picture it embeds through `include_bytes!`.

use std::path::PathBuf;

use gogo_ui::{BuildOptions, EmbedPaths, build_pages};

/// A scratch folder under the OS temp dir standing in for a crate: a page
/// in `ui/` naming a font and a picture in `assets/`.
fn crate_folder(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("gogo_embed_paths_{tag}_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("ui")).unwrap();
    std::fs::create_dir_all(dir.join("assets")).unwrap();
    std::fs::write(dir.join("assets").join("face.ttf"), b"font bytes stand-in").unwrap();
    std::fs::write(dir.join("assets").join("pic.png"), b"png bytes stand-in").unwrap();
    std::fs::write(dir.join("ui").join("page.gogo"), "theme {\n    font = \"res://assets/face.ttf\"\n}\n\nView v {\n    Image a source=\"res://assets/pic.png\"\n}\n").unwrap();
    dir
}

/// A built file to check in names each file from the folder of the crate
/// that includes it, so it reads the same on every PC: no part of the
/// scratch folder's own path is in it.
#[test]
fn from_crate_names_each_file_from_the_crate_folder() {
    let dir = crate_folder("from_crate");
    let out = dir.join("pages.rs");
    build_pages(&dir.join("ui"), &out, BuildOptions { embed_paths: EmbedPaths::FromCrate, ..BuildOptions::new(&dir) }).unwrap();
    let built = std::fs::read_to_string(&out).unwrap();
    assert!(built.contains(r#"("res://assets/face.ttf", include_bytes!(concat!(env!("CARGO_MANIFEST_DIR"), "/assets/face.ttf"))),"#), "{built}");
    assert!(built.contains(r#"("res://assets/pic.png", Some(include_bytes!(concat!(env!("CARGO_MANIFEST_DIR"), "/assets/pic.png")))),"#), "{built}");
    let folder_name: String = dir.file_name().unwrap().to_string_lossy().into_owned();
    assert!(!built.contains(&folder_name), "no path of the PC that built it: {built}");
    let _ = std::fs::remove_dir_all(&dir);
}

/// A text that names no font is in the program's first one, so that one is
/// the font of the pages' themes, and of a family its regular file. Of two
/// themes, the one more pages have. `default_font` picks another.
///
/// Red when the first by name is taken: with a bold file in the family, a
/// page with no font of its own (a preview, an example in the docs) shows all
/// its words bold.
#[test]
fn a_text_with_no_font_is_in_the_regular_file_of_the_pages_theme() {
    let dir = crate_folder("default_font");
    for font in ["Body-Bold.ttf", "Body-Regular.ttf", "Alone.ttf"] {
        std::fs::write(dir.join("assets").join(font), b"font bytes stand-in").unwrap();
    }
    std::fs::write(dir.join("ui").join("look.gogo"), "$body = font_family {\n    bold = \"res://assets/Body-Bold.ttf\"\n    regular = \"res://assets/Body-Regular.ttf\"\n}\ntheme {\n    font = $body\n}\n").unwrap();
    for page in ["first", "second"] {
        std::fs::write(dir.join("ui").join(format!("{page}.gogo")), format!("uses \"look.gogo\"\nView {page} {{\n    Label one text=\"One\", font=\"res://assets/Alone.ttf\"\n}}\n")).unwrap();
    }
    let out = dir.join("pages.rs");
    let first_font = |options: BuildOptions<'_>| -> String {
        build_pages(&dir.join("ui"), &out, options).unwrap();
        let built: String = std::fs::read_to_string(&out).unwrap();
        let fonts: &str = built.split_once("pub static FONTS: &[(&str, &[u8])] = &[\n").expect("the list of fonts").1;
        fonts.trim_start().strip_prefix("(\"res://assets/").and_then(|font| font.split_once('"')).expect("a font").0.to_string()
    };
    assert_eq!(first_font(BuildOptions::new(&dir)), "Body-Regular.ttf", "two pages have it, one has `face.ttf`");
    assert_eq!(first_font(BuildOptions { default_font: Some("Alone"), ..BuildOptions::new(&dir) }), "Alone.ttf");
    for page in ["first.gogo", "second.gogo", "look.gogo"] {
        std::fs::remove_file(dir.join("ui").join(page)).unwrap();
    }
    assert_eq!(first_font(BuildOptions::new(&dir)), "face.ttf");
    let _ = std::fs::remove_dir_all(&dir);
}

/// The default names each file by its full path, as a build script writes
/// it at every build; a missing file still fails the build either way.
#[test]
fn absolute_is_the_default_and_a_missing_file_fails_either_way() {
    let dir = crate_folder("absolute");
    let out = dir.join("pages.rs");
    assert_eq!(BuildOptions::new(&dir).embed_paths, EmbedPaths::Absolute);
    build_pages(&dir.join("ui"), &out, BuildOptions::new(&dir)).unwrap();
    let built = std::fs::read_to_string(&out).unwrap();
    let folder_name: String = dir.file_name().unwrap().to_string_lossy().into_owned();
    assert!(built.contains(&folder_name) && !built.contains("CARGO_MANIFEST_DIR"), "{built}");

    std::fs::remove_file(dir.join("assets").join("pic.png")).unwrap();
    for embed_paths in [EmbedPaths::Absolute, EmbedPaths::FromCrate] {
        let err = build_pages(&dir.join("ui"), &out, BuildOptions { embed_paths, ..BuildOptions::new(&dir) }).unwrap_err();
        let start: String = format!("{}:6: error: asset `res://assets/pic.png` not found: there is no file at ", dir.join("ui").join("page.gogo").display());
        assert!(err.starts_with(&start), "{embed_paths:?}: {err}");
    }
    let _ = std::fs::remove_dir_all(&dir);
}

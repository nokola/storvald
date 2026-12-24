//! What an editor has for a file that is no Rust, and that nobody saved yet: the
//! program gets it, and does with it what it likes.

use super::*;

/// A crate of the project that reads pages, as TurboDot does.
const PAGES: &str = r#"
pub fn typed() -> Vec<String> {
    let player = rinko_player::connect().expect("Rinko starts it");
    let line = |typed: rinko_player::FileText| format!("{} says {:?}", typed.path.replace('\\', "/"), typed.text);
    player.take_texts().into_iter().map(line).collect()
}
"#;

const SHOWS_PAGES: &str = r#"
fn main() {
    loop {
        pages::typed().iter().for_each(|line| println!("{line}"));
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
}
"#;

#[test]
fn what_is_typed_in_a_page_reaches_the_program_and_the_one_after_it() {
    let pages: PathBuf = Path::new(env!("CARGO_TARGET_TMPDIR")).join("texts/pages");
    std::fs::create_dir_all(pages.join("src")).unwrap();
    std::fs::write(pages.join("Cargo.toml"), format!("[package]\nname = \"pages\"\nversion = \"0.1.0\"\nedition = \"2024\"\n\n[dependencies]\nrinko-player = {{ path = {:?} }}\n", concat!(env!("CARGO_MANIFEST_DIR"), "/../rinko-player"))).unwrap();
    std::fs::write(pages.join("src/lib.rs"), PAGES).unwrap();

    let live = Live::start_with("texts", SHOWS_PAGES, "pages = { path = \"pages\" }\n\n[package.metadata.rinko]\ncompiled = [\"pages\"]\n");
    let ask = |ask: Ask| live.asks.send(ask).unwrap();
    ask(Ask::SetText { file: "ui/home.gogo".into(), text: "View home {}".into() });
    live.until_printed("texts/ui/home.gogo says Some(\"View home {}\")");
    ask(Ask::StartAgain);
    live.until_printed("texts/ui/home.gogo says Some(\"View home {}\")");
    ask(Ask::ForgetText { file: live.folder.join("ui").join("home.gogo") });
    live.until_printed("texts/ui/home.gogo says None");
}

//! The changelog at the repository's root. Not in the package, which has no
//! such file (`exclude`).

/// `CHANGELOG.md` says something under this version.
///
/// Needed because a release's page on GitHub shows that section
/// (`scripts/release-list.py`), and publishing stops without it: this says
/// so before the push.
#[test]
fn the_changelog_has_a_section_for_this_version() {
    let file: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../CHANGELOG.md");
    let text: String = std::fs::read_to_string(file).unwrap_or_else(|e| panic!("{file}: {e}"));
    let heading: String = format!("## {}", env!("CARGO_PKG_VERSION"));
    let mut section = text.lines().skip_while(|line| *line != heading).skip(1).take_while(|line| !line.starts_with("## "));
    assert!(section.any(|line| !line.trim().is_empty()), "{file} says nothing under \"{heading}\"");
}

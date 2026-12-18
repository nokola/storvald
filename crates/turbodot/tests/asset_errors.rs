//! The import's error codes (`turbodot::import::CODES`) against their
//! catalog, `docs/asset-errors.md`, both ways.
//!
//! Needed because a code is what a person searches for: a code the
//! import gives with no entry explains nothing, and an entry for a code
//! no longer given sends a reader after a mistake that does not happen.
//!
//! Reads `docs/` at the top of the repository, so it stays out of the
//! crates.io package.

#[test]
fn every_import_code_has_an_entry_and_every_entry_a_code() {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/asset-errors.md");
    let catalog: String = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    let entries: Vec<&str> = catalog.lines().filter_map(|line| line.strip_prefix("## ")).filter_map(|title| title.split_once(" — ").map(|(code, _)| code)).collect();
    for (code, _) in turbodot::import::CODES {
        assert!(entries.contains(code), "the import gives {code}, and docs/asset-errors.md has no `## {code} — …` entry");
    }
    for code in &entries {
        assert!(turbodot::import::CODES.iter().any(|(c, _)| c == code), "docs/asset-errors.md has an entry for {code}, which `turbodot::import::CODES` does not list");
    }
}

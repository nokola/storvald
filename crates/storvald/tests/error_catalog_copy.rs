//! gogo's error catalog and TurboDot's asset error catalog against the
//! copies the program carries.
//!
//! Not in the crates.io package (`exclude` in Cargo.toml): it reads
//! `docs/` at the top of the repository, which a package does not carry.

use std::path::PathBuf;

/// The catalog the preview shows an error's entry from
/// (`assets/gogo-errors.md`) is `docs/gogo-errors.md`, the same byte for
/// byte.
///
/// Needed because the same file is in two places: the program carries a
/// copy, and the docs are edited. Edited in the docs only, the preview
/// would explain an error by an older entry, or not at all for a new
/// code, and nothing else would say so.
///
/// The same for the asset errors (`assets/asset-errors.md`, the import's
/// `A` codes).
#[test]
fn the_carried_error_catalog_is_the_docs() {
    for file in ["gogo-errors.md", "asset-errors.md"] {
        let ours: PathBuf = PathBuf::from(format!("{}/assets/{file}", env!("CARGO_MANIFEST_DIR")));
        let docs: PathBuf = PathBuf::from(format!("{}/../../docs/{file}", env!("CARGO_MANIFEST_DIR")));
        let ours_bytes: Vec<u8> = std::fs::read(&ours).unwrap_or_else(|e| panic!("{}: {e}", ours.display()));
        let docs_bytes: Vec<u8> = std::fs::read(&docs).unwrap_or_else(|e| panic!("{}: {e}", docs.display()));
        assert!(ours_bytes == docs_bytes, "{} and {} differ; copy the second over the first", ours.display(), docs.display());
    }
}

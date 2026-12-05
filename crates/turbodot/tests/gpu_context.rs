//! Two rules in the engine's code (`src/`) that keep an app alive when a
//! phone refuses a surface or the GL context is busy:
//!
//!  - every surface `configure` goes through `configure_surface`: a bare
//!    one that the phone refuses leaves a surface whose next acquire
//!    panics, or the old size on screen after a rotation;
//!  - the GPU start thread is never handed the window: surfaces are made
//!    and configured on the main thread.
//!
//! Tests are exempt.

use std::fs;
use std::path::{Path, PathBuf};

fn rust_files(dir: &Path, out: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(dir).expect("read_dir").flatten() {
        let path: PathBuf = entry.path();
        if path.is_dir() {
            rust_files(&path, out);
        } else if path.extension().map(|x| x == "rs").unwrap_or(false) {
            out.push(path);
        }
    }
}

/// Each source line of this crate's `src/`, as (file relative to the
/// crate, 1-based line number, the line without its `//` comment).
fn code_lines() -> Vec<(String, usize, String)> {
    let root: &Path = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut files: Vec<PathBuf> = Vec::new();
    rust_files(&root.join("src"), &mut files);
    files.sort();
    let mut lines: Vec<(String, usize, String)> = Vec::new();
    for file in files {
        let rel: String = file.strip_prefix(root).expect("under the crate").to_string_lossy().replace('\\', "/");
        let text: String = fs::read_to_string(&file).expect("source");
        for (i, line) in text.lines().enumerate() {
            lines.push((rel.clone(), i + 1, line.split("//").next().unwrap_or("").to_string()));
        }
    }
    lines
}

#[test]
fn every_configure_goes_through_configure_surface() {
    let lines: Vec<(String, usize, String)> = code_lines();
    let helper: Option<usize> = lines.iter().position(|(_, _, code)| code.contains("fn configure_surface("));
    let helper: usize = helper.expect("the loop's `fn configure_surface` is gone — this lint points at nothing");
    let mut hits: Vec<String> = Vec::new();
    for (index, (rel, line, code)) in lines.iter().enumerate() {
        // The helper's own call sits within its first few lines.
        if code.contains(".configure(") && !(index > helper && index <= helper + 3) {
            hits.push(format!("{rel}:{line}: {}", code.trim()));
        }
    }
    assert!(
        hits.is_empty(),
        "a surface `configure` outside `configure_surface` — a refused one panics on the next acquire; call `configure_surface(device, surface, config)` and keep its answer in `needs_configure`\n{}",
        hits.join("\n")
    );
}

#[test]
fn the_gpu_start_thread_is_handed_no_window() {
    // The GPU start thread (`turbodot-gpu`) runs `create_gfx_core` and
    // `start_on_gl`. Given the window, it made or configured a surface
    // after the user had left the app: a GL surface made there refused the
    // GPU for the session, and a configure there crashed inside libEGL.
    // The main thread makes and configures surfaces
    // (`Gfx::attach_surface`).
    let lines: Vec<(String, usize, String)> = code_lines();
    let mut seen: usize = 0;
    let mut hits: Vec<String> = Vec::new();
    for (rel, line, code) in &lines {
        // Generic over the app's GPU-start hooks: `fn create_gfx_core<G: ..>(`.
        if ["fn create_gfx_core(", "fn create_gfx_core<", "fn start_on_gl(", "fn start_on_gl<"].iter().any(|f| code.contains(f)) {
            seen += 1;
            if code.contains("Window") {
                hits.push(format!("{rel}:{line}: {}", code.trim()));
            }
        }
    }
    assert_eq!(seen, 2, "the loop's `create_gfx_core` / `start_on_gl` were renamed or moved — this lint points at nothing");
    assert!(
        hits.is_empty(),
        "the GPU start thread takes the window — surfaces are made and configured on the main thread only; pass the size and a surface made on the main thread instead\n{}",
        hits.join("\n")
    );
}

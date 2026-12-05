//! winit's Android loop delivers no redraw while the activity is paused,
//! and under `ControlFlow::Poll` it then polls with a zero timeout: with
//! the app in the background its main thread kept a CPU core 100 % busy
//! (a OnePlus A0001) — a warm phone and a draining battery, and nothing on
//! screen says why. This lint makes a second road to `Poll` a red test.
//!
//! Rule: in this crate's `src/`, `ControlFlow::Poll` is written ONLY
//! inside `fn control_flow_between_frames` (`src/start.rs`), and every
//! `set_control_flow(` call takes its value from that function. Tests are
//! exempt.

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

const THE_ONE_FUNCTION: &str = "fn control_flow_between_frames(";

#[test]
fn the_event_loop_s_control_flow_comes_from_the_one_function() {
    let root: &Path = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut hits: Vec<String> = Vec::new();
    let mut function_seen: bool = false;
    let mut files: Vec<PathBuf> = Vec::new();
    rust_files(&root.join("src"), &mut files);
    for file in files {
        let rel: String = file.strip_prefix(root).expect("under the crate").to_string_lossy().replace('\\', "/");
        let text: String = fs::read_to_string(&file).expect("source");
        // Inside the one function: from its `fn` line to the first line
        // that is a lone closing brace at column 0.
        let mut inside: bool = false;
        let mut in_tests: bool = false;
        let mut is_after_cfg_test: bool = false;
        for (i, line) in text.lines().enumerate() {
            // A test module: the `mod` line under a `#[cfg(test)]` at
            // column 0, whatever its visibility (`pub(crate) mod tests`
            // shares its helpers with another file's tests).
            if is_after_cfg_test && line.contains("mod ") {
                in_tests = true;
            }
            is_after_cfg_test = line == "#[cfg(test)]";
            if line.starts_with(THE_ONE_FUNCTION) {
                inside = true;
                function_seen = true;
            } else if inside && line == "}" {
                inside = false;
            }
            let code: &str = line.split("//").next().unwrap_or("");
            if in_tests || inside {
                continue;
            }
            if code.contains("ControlFlow::Poll") {
                hits.push(format!("{rel}:{}: `ControlFlow::Poll` outside control_flow_between_frames: {}", i + 1, line.trim()));
            }
            if code.contains("set_control_flow(") && !code.contains("set_control_flow(control_flow_between_frames(") {
                hits.push(format!("{rel}:{}: a control flow not picked by control_flow_between_frames: {}", i + 1, line.trim()));
            }
        }
    }
    assert!(function_seen, "`{THE_ONE_FUNCTION}` not found: the lint guards nothing");
    assert!(hits.is_empty(), "the event loop's control flow must come from control_flow_between_frames, or a paused Android app keeps a CPU core busy:\n{}", hits.join("\n"));
}

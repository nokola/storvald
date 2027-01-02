//! The animations that play while Claude works, against the manifest beside
//! their files.

use serde_json::Value;
use storvald::claude_anims::{AT_WORK, COMPACTING, ClaudeAnim, LATE_AT_NIGHT};
use storvald::ui::IMAGES;

/// Every animation of `assets/claude_anim/manifest.json` is in the list of
/// `src/claude_anims.rs` it belongs to, in the manifest's order, with its words
/// and its length. Those that play once are in none.
///
/// Needed because the program reads no manifest: one added there alone would
/// never show, and nothing else would say so.
#[test]
fn the_lists_in_the_code_are_the_manifest() {
    let file: String = format!("{}/assets/claude_anim/manifest.json", env!("CARGO_MANIFEST_DIR"));
    let text: String = std::fs::read_to_string(&file).unwrap_or_else(|e| panic!("{file}: {e}"));
    let manifest: Vec<Value> = serde_json::from_str(&text).unwrap_or_else(|e| panic!("{file}: {e}"));
    let in_manifest = |belongs: fn(&Value) -> bool| -> Vec<String> {
        let says = |entry: &Value| format!("{}: {} {} s", entry["id"].as_str().expect("an id"), entry["caption"].as_str().expect("words"), entry["duration"].as_f64().expect("a length") as f32);
        manifest.iter().filter(|entry| entry["playback"] != "once" && belongs(entry)).map(says).collect()
    };
    let in_code = |anims: &[ClaudeAnim]| -> Vec<String> {
        let id = |anim: &ClaudeAnim| IMAGES[anim.picture.index()].0.rsplit('/').next().expect("a file").trim_end_matches(".svg").to_string();
        anims.iter().map(|anim| format!("{}: {} {} s", id(anim), anim.caption, anim.run.0)).collect()
    };
    assert_eq!(in_code(COMPACTING), in_manifest(|entry| entry["group"] == "Compacting"));
    assert_eq!(in_code(LATE_AT_NIGHT), in_manifest(|entry| entry["id"] == "nightcap"));
    assert_eq!(in_code(AT_WORK), in_manifest(|entry| entry["group"] != "Compacting" && entry["id"] != "nightcap"));
}

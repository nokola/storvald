//! The icon of a project's file: what the tree, the file's tab and the
//! Ctrl+P list show beside its name. The icons are Storvald's own SVGs
//! (`assets/icons/`), named by the build (`ui::assets::icons`).
//!
//! Needed in one place so the three show one icon for a file.

use turbodot::gogo::ImageKey;

use crate::tracker::Progress;
use crate::ui::assets::icons;

/// The icon of the file or folder named `name` (its last part, with its
/// extension). A folder's is the closed folder; its row shows the open
/// one while it is open. A todo file shows the checked box once all of
/// its items are done (`progress` at 100 %).
pub fn icon_of(name: &str, is_file: bool, progress: Option<&Progress>) -> ImageKey {
    if !is_file {
        return icons::FOLDER;
    }
    if name == crate::chat::FILE_NAME {
        return icons::CLAUDE;
    }
    let lower: String = name.to_ascii_lowercase();
    if let Some(progress) = progress {
        return if progress.percent() >= 100 { icons::TODO_DONE } else { icons::TODO };
    }
    if lower.starts_with("todo") && lower.ends_with(".md") {
        return icons::TODO;
    }
    if lower == ".env" || lower == "cargo.lock" {
        return icons::CONFIG;
    }
    let extension: &str = lower.rsplit_once('.').map_or("", |(stem, ext)| if stem.is_empty() { "" } else { ext });
    match extension {
        "gogo" => icons::GOGO,
        "rs" => icons::RUST,
        "md" | "markdown" => icons::MD,
        "js" | "mjs" | "cjs" | "jsx" => icons::JS,
        "ts" | "mts" | "tsx" => icons::TS,
        "txt" | "log" => icons::TXT,
        "json" | "jsonc" => icons::JSON,
        "toml" | "yaml" | "yml" | "ini" | "env" | "cfg" => icons::CONFIG,
        "png" | "jpg" | "jpeg" | "gif" | "webp" | "bmp" | "svg" | "aseprite" => icons::IMAGE,
        "wav" | "ogg" | "mp3" | "flac" => icons::AUDIO,
        "wgsl" | "glsl" | "hlsl" | "frag" | "vert" => icons::SHADER,
        _ => icons::OTHER,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_kind_of_file_has_its_icon() {
        assert_eq!(icon_of("src", false, None), icons::FOLDER);
        assert_eq!(icon_of("main.gogo", true, None), icons::GOGO);
        assert_eq!(icon_of("lib.rs", true, None), icons::RUST);
        assert_eq!(icon_of("README.MD", true, None), icons::MD);
        assert_eq!(icon_of("Cargo.toml", true, None), icons::CONFIG);
        assert_eq!(icon_of("Cargo.lock", true, None), icons::CONFIG);
        assert_eq!(icon_of(".gitignore", true, None), icons::OTHER);
        assert_eq!(icon_of("todo-assets.md", true, None), icons::TODO);
        assert_eq!(icon_of("hero.svg", true, None), icons::IMAGE);
        assert_eq!(icon_of("water.wgsl", true, None), icons::SHADER);
        assert_eq!(icon_of("LICENSE", true, None), icons::OTHER);
        assert_eq!(icon_of("chat.jsonl", true, None), icons::CLAUDE, "a chat is one with Claude");
    }
}

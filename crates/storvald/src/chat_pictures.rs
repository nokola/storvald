//! Pictures the person pasted into a chat's message: each a PNG file in the
//! session's folder (`pictures/`), so the chat shows it again at the next
//! start (docs/todo-claude.md/CL66).

use std::path::{Path, PathBuf};

use turbodot::Picture;

/// Their folder, in the session's.
const FOLDER: &str = "pictures";

/// The most pixels of a picture's longer side: Claude takes no larger one in
/// a chat with many of them.
const LONGEST: u32 = 2000;

/// The most bytes of a picture's file: Claude takes 5 MB as text, which is a
/// third longer than the bytes.
const MOST_BYTES: usize = 3_700_000;

/// Keeps `picture` in the session's folder `session_folder`, made smaller to
/// what Claude takes.
///
/// WARNING: takes up to a tenth of a second for a large screen's picture: call
/// it on a thread.
///
/// Returns its path in that folder, or why it could not be written.
pub fn keep(picture: Picture, session_folder: &Path) -> Result<String, String> {
    let mut picture: Picture = picture.shrunk_to(LONGEST);
    let mut png: Vec<u8> = picture.png();
    while png.len() > MOST_BYTES {
        let long: u32 = picture.width.max(picture.height);
        picture = picture.shrunk_to(long * 3 / 4);
        png = picture.png();
    }
    // The time in its name: no picture has the name of one that was deleted,
    // which the chat's text would show in its place.
    let now = jiff::ZonedDateTime::now();
    let path: String = format!("{FOLDER}/{}-{:03}.png", now.strftime("%Y-%m-%d-%H%M%S"), now.millisecond());
    let file: PathBuf = session_folder.join(&path);
    std::fs::create_dir_all(session_folder.join(FOLDER)).and_then(|()| std::fs::write(&file, png)).map_err(|why| format!("Couldn't keep the picture in {}: {why}", file.display()))?;
    Ok(path)
}

/// The pictures of the message a person writes. Those that were not sent are
/// deleted with it.
#[derive(Debug, Default)]
pub struct Pasted {
    session_folder: PathBuf,
    /// Their paths in the session's folder.
    paths: Vec<String>,
}

impl Pasted {
    pub fn new(session_folder: PathBuf) -> Pasted {
        Pasted { session_folder, paths: Vec::new() }
    }

    pub fn is_empty(&self) -> bool {
        self.paths.is_empty()
    }

    pub fn add(&mut self, path: String) {
        self.paths.push(path);
    }

    /// Takes the one at `at` out of the message, and deletes its file.
    pub fn remove(&mut self, at: usize) {
        if at < self.paths.len() {
            let _ = std::fs::remove_file(self.session_folder.join(self.paths.remove(at)));
        }
    }

    /// Their paths, for the message that is sent: they stay.
    pub fn take(&mut self) -> Vec<String> {
        std::mem::take(&mut self.paths)
    }

    /// All of them side by side as Markdown, each with a link that takes it
    /// out: `remove:0` for the first. The spaces between them are wide ones:
    /// Markdown makes one of several plain ones.
    pub fn markdown(&self) -> String {
        self.paths.iter().enumerate().map(|(at, path)| format!("{}\u{2002}[Remove](remove:{at})", in_markdown(&self.session_folder, path))).collect::<Vec<_>>().join("\u{2003}\u{2003}")
    }
}

impl Drop for Pasted {
    fn drop(&mut self) {
        while !self.paths.is_empty() {
            self.remove(0);
        }
    }
}

/// The picture at `path` in the session's folder, as Markdown shows it.
pub fn in_markdown(session_folder: &Path, path: &str) -> String {
    format!("![picture](<{}>)", session_folder.join(path).display().to_string().replace('\\', "/"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folder(name: &str) -> PathBuf {
        let folder: PathBuf = std::env::temp_dir().join(format!("storvald_pictures_{name}_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        folder
    }

    fn picture(width: u32, height: u32, byte: impl FnMut(u32) -> u8) -> Picture {
        Picture { width, height, pixels: turbodot::Buf_Straight_Srgb_4xU8_RGBA { Bytes: (0..width * height * 4).map(byte).collect() } }
    }

    fn size_of(file: &Path) -> (u32, u32) {
        let png: Vec<u8> = std::fs::read(file).expect("kept");
        let number = |at: usize| u32::from_be_bytes(png[at..at + 4].try_into().unwrap());
        assert!(png.len() <= MOST_BYTES);
        (number(16), number(20))
    }

    /// A picture larger than Claude takes, in pixels or in bytes, is made
    /// smaller; a small one stays as it is.
    #[test]
    fn a_picture_is_kept_as_large_as_claude_takes() {
        let folder: PathBuf = folder("kept");
        let kept = |picture: Picture| size_of(&folder.join(keep(picture, &folder).expect("written")));
        assert_eq!(kept(picture(30, 20, |_| 255)), (30, 20));
        assert_eq!(kept(picture(4000, 1000, |_| 255)), (2000, 500));
        // Noise no PNG makes smaller.
        let mut seed: u32 = 1;
        let noise = |_| {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (seed >> 24) as u8
        };
        let (width, height): (u32, u32) = kept(picture(1400, 1400, noise));
        assert!(width < 1400 && width == height, "{width} x {height}");
        std::fs::remove_dir_all(&folder).expect("deleted");
    }

    /// Red when a picture that was taken out, or whose message was never
    /// sent, stays on the disk, or a sent one is deleted.
    #[test]
    fn what_is_not_sent_is_deleted() {
        let folder: PathBuf = folder("sent");
        std::fs::create_dir_all(folder.join(FOLDER)).unwrap();
        let write = |name: &str| {
            let path: String = format!("{FOLDER}/{name}.png");
            std::fs::write(folder.join(&path), "").unwrap();
            path
        };
        let there = || -> Vec<String> { std::fs::read_dir(folder.join(FOLDER)).unwrap().map(|file| file.unwrap().file_name().to_string_lossy().into_owned()).collect() };
        let mut pasted: Pasted = Pasted::new(folder.clone());
        pasted.add(write("a"));
        pasted.add(write("b"));
        let whole: String = folder.display().to_string().replace('\\', "/");
        assert_eq!(pasted.markdown(), format!("![picture](<{whole}/pictures/a.png>)\u{2002}[Remove](remove:0)\u{2003}\u{2003}![picture](<{whole}/pictures/b.png>)\u{2002}[Remove](remove:1)"));
        pasted.remove(0);
        pasted.remove(7);
        assert_eq!(there(), ["b.png"]);
        assert_eq!(pasted.take(), ["pictures/b.png"]);
        pasted.add(write("c"));
        drop(pasted);
        assert_eq!(there(), ["b.png"]);
        std::fs::remove_dir_all(&folder).expect("deleted");
    }
}

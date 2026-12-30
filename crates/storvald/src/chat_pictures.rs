//! Pictures the person gave a chat's message, pasted or dropped: each a PNG
//! file in the session's folder (`pictures/`), so the chat shows it again at
//! the next start (docs/todo-claude.md/CL66).

use std::borrow::Cow;
use std::fs::File;
use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};

use turbodot::{Buf_Straight_Srgb_4xU8_RGBA, Picture};

use crate::cannot::{cannot, name_at};
use crate::settings::write_whole;

/// Their folder, in the session's.
const FOLDER: &str = "pictures";

/// The file in the session's folder that says which of them go with the message
/// that is written now (`Pasted`): a list of their paths. There is none while
/// none does.
const PASTED_FILE_NAME: &str = "draft_pictures.json";

/// The most pixels of a picture's longer side: Claude takes no larger one in
/// a chat with many of them.
const LONGEST: u32 = 2000;

/// The most bytes of a picture's file: Claude takes 5 MB as text, which is a
/// third longer than the bytes.
const MOST_BYTES: usize = 3_700_000;

/// The most bytes of a file that is read as a picture.
const MOST_READ: u64 = 100 * 1024 * 1024;

/// What a link to a picture of the chat starts with: its path in the session's
/// folder follows. A press shows it large.
pub const LINK: &str = "picture:";

/// The picture in `file`, or why there is none, in words for the person.
///
/// WARNING: reads the disk, and decodes the picture: call it on a thread.
pub fn read(file: &Path) -> Result<Picture, String> {
    let name: Cow<'_, str> = name_at(file);
    let failed = |why: &str| cannot(format!("add `{name}`"), why);
    match std::fs::metadata(file) {
        Err(why) => return Err(failed(&why.to_string())),
        Ok(is) if is.is_dir() => return Err(cannot(format!("add folder `{name}`"), "Drop pictures instead.")),
        Ok(is) if is.len() > MOST_READ => return Err(failed("The picture is larger than 100 MB.")),
        Ok(_) => {}
    }
    let bytes: Vec<u8> = std::fs::read(file).map_err(|why| failed(&why.to_string()))?;
    let (size, pixels) = turbodot::pictures::decode_picture(&bytes).map_err(|_| failed("Use a PNG, JPEG, WebP or BMP picture."))?;
    Ok(Picture { width: size.w, height: size.h, pixels: Buf_Straight_Srgb_4xU8_RGBA { Bytes: pixels.into_boxed_slice() } })
}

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
    let name: String = format!("{FOLDER}/{}-{:03}", now.strftime("%Y-%m-%d-%H%M%S"), now.millisecond());
    let failed = |file: &Path, why: std::io::Error| cannot(format!("save picture `{}`", file.display()), why);
    let folder: PathBuf = session_folder.join(FOLDER);
    std::fs::create_dir_all(&folder).map_err(|why| failed(&folder, why))?;
    // Pictures dropped together are kept in one moment, by a thread each: a
    // name another one took would show that picture twice, and lose this one.
    for nth in 1_u32.. {
        let path: String = if nth == 1 { format!("{name}.png") } else { format!("{name}-{nth}.png") };
        let file: PathBuf = session_folder.join(&path);
        match File::create_new(&file) {
            Ok(mut new) => return new.write_all(&png).map(|()| path).map_err(|why| failed(&file, why)),
            Err(why) if why.kind() == ErrorKind::AlreadyExists => {}
            Err(why) => return Err(failed(&file, why)),
        }
    }
    unreachable!("a number is free")
}

/// The pictures of the message a person writes, kept with it until it is sent
/// (`PASTED_FILE_NAME`).
///
/// Needed on the disk because Storvald may end meanwhile: for an update, with
/// the PC, or by force. The next start had the words in the box and none of the
/// pictures.
#[derive(Debug, Default)]
pub struct Pasted {
    session_folder: PathBuf,
    /// Their paths in the session's folder.
    paths: Vec<String>,
}

impl Pasted {
    /// Those that an earlier page of the chat kept in `session_folder`. One
    /// whose file is gone is not among them.
    pub fn kept_in(session_folder: PathBuf) -> Pasted {
        let text: Vec<u8> = std::fs::read(session_folder.join(PASTED_FILE_NAME)).unwrap_or_default();
        let kept: Vec<String> = serde_json::from_slice(&text).unwrap_or_default();
        let paths: Vec<String> = kept.into_iter().filter(|path| session_folder.join(path).is_file()).collect();
        Pasted { session_folder, paths }
    }

    /// Writes which they are, for the next page of the chat.
    ///
    /// Gotcha: a disk that is full keeps the list as it was. The pictures show
    /// and go with the message all the same.
    fn keep(&self) {
        let file: PathBuf = self.session_folder.join(PASTED_FILE_NAME);
        // An error: see above; or the file is gone already.
        let _ = if self.paths.is_empty() { std::fs::remove_file(file).map_err(|why| why.to_string()) } else { write_whole(&file, &self.paths) };
    }

    pub fn is_empty(&self) -> bool {
        self.paths.is_empty()
    }

    pub fn add(&mut self, path: String) {
        self.paths.push(path);
        self.keep();
    }

    /// Takes the one at `at` out of the message, and deletes its file.
    pub fn remove(&mut self, at: usize) {
        if at < self.paths.len() {
            let _ = std::fs::remove_file(self.session_folder.join(self.paths.remove(at)));
            self.keep();
        }
    }

    /// Their paths, for the message that is sent.
    pub fn paths(&self) -> &[String] {
        &self.paths
    }

    /// The message was sent, and has them: the next one starts with none.
    /// Their files stay.
    pub fn forget(&mut self) {
        self.paths.clear();
        self.keep();
    }

    /// All of them side by side as Markdown, each with a link that takes it
    /// out: `remove:0` for the first. The spaces between them are wide ones:
    /// Markdown makes one of several plain ones.
    pub fn markdown(&self) -> String {
        self.paths.iter().enumerate().map(|(at, path)| format!("{}\u{2002}[Remove](remove:{at})", in_markdown(&self.session_folder, path))).collect::<Vec<_>>().join("\u{2003}\u{2003}")
    }
}

/// The picture at `path` in the session's folder, as Markdown shows it, with a
/// link that shows it large (`LINK`).
pub fn in_markdown(session_folder: &Path, path: &str) -> String {
    format!("[![picture](<{}>)](<{LINK}{path}>)", session_folder.join(path).display().to_string().replace('\\', "/"))
}

/// The path in the session's folder that `address`, a link in a chat, shows
/// large. `None`: it is another link, or leads out of the folder.
pub fn shown_large(address: &str) -> Option<&str> {
    let path: &str = address.strip_prefix(LINK)?;
    path.strip_prefix(FOLDER)?.strip_prefix('/').filter(|name| !name.contains(['/', '\\', ':'])).map(|_| path)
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
        Picture { width, height, pixels: Buf_Straight_Srgb_4xU8_RGBA { Bytes: (0..width * height * 4).map(byte).collect() } }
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

    /// A picture's file is read whatever its name says; what is none says so by
    /// its own name.
    #[test]
    fn a_file_that_is_no_picture_says_so() {
        let folder: PathBuf = folder("read");
        std::fs::create_dir_all(folder.join("levels")).unwrap();
        std::fs::write(folder.join("boss.dat"), picture(3, 2, |_| 200).png()).unwrap();
        std::fs::write(folder.join("notes.txt"), "notes").unwrap();
        let read = |name: &str| read(&folder.join(name)).map(|picture| (picture.width, picture.height, picture.at(2, 1)));
        assert_eq!(read("boss.dat"), Ok((3, 2, [200; 4])));
        assert_eq!(read("notes.txt"), Err("Cannot add `notes.txt`. Use a PNG, JPEG, WebP or BMP picture.".to_string()));
        assert_eq!(read("levels"), Err("Cannot add folder `levels`. Drop pictures instead.".to_string()));
        assert!(read("gone.png").is_err_and(|why| why.starts_with("Cannot add `gone.png`. ")));
        std::fs::remove_dir_all(&folder).expect("deleted");
    }

    #[test]
    fn a_link_shows_no_file_outside_the_folder() {
        assert_eq!(shown_large("picture:pictures/a.png"), Some("pictures/a.png"));
        for other in ["pictures/a.png", "picture:a.png", "picture:pictures/../../secret.png", "picture:C:/a.png", "https://a.b"] {
            assert_eq!(shown_large(other), None, "{other}");
        }
    }

    /// Red when a picture that was taken out stays on the disk, a sent one is
    /// deleted or shows over the next message, or one that waits is lost with
    /// its page.
    #[test]
    fn a_picture_waits_until_it_is_sent_or_taken_out() {
        let folder: PathBuf = folder("sent");
        std::fs::create_dir_all(folder.join(FOLDER)).unwrap();
        let write = |name: &str| {
            let path: String = format!("{FOLDER}/{name}.png");
            std::fs::write(folder.join(&path), "").unwrap();
            path
        };
        let there = || -> Vec<String> { std::fs::read_dir(folder.join(FOLDER)).unwrap().map(|file| file.unwrap().file_name().to_string_lossy().into_owned()).collect() };
        let mut pasted: Pasted = Pasted::kept_in(folder.clone());
        pasted.add(write("a"));
        pasted.add(write("b"));
        let whole: String = folder.display().to_string().replace('\\', "/");
        assert_eq!(pasted.markdown(), format!("[![picture](<{whole}/pictures/a.png>)](<picture:pictures/a.png>)\u{2002}[Remove](remove:0)\u{2003}\u{2003}[![picture](<{whole}/pictures/b.png>)](<picture:pictures/b.png>)\u{2002}[Remove](remove:1)"));
        pasted.remove(0);
        pasted.remove(7);
        assert_eq!(there(), ["b.png"]);
        assert_eq!(Pasted::kept_in(folder.clone()).paths(), ["pictures/b.png"], "the next page has it");
        pasted.forget();
        assert_eq!((there(), Pasted::kept_in(folder.clone()).paths().len()), (vec!["b.png".to_string()], 0));
        pasted.add(write("c"));
        pasted.add(write("d"));
        drop(pasted);
        std::fs::remove_file(folder.join("pictures/c.png")).expect("deleted by the person");
        assert_eq!(Pasted::kept_in(folder.clone()).paths(), ["pictures/d.png"]);
        std::fs::remove_dir_all(&folder).expect("deleted");
    }

    /// Several pictures dropped at once are kept by a thread each, in one
    /// moment: each has a file of its own.
    ///
    /// Red when a message shows one of two pictures twice, and Claude never
    /// gets the other.
    #[test]
    fn pictures_kept_in_one_moment_are_all_there() {
        let folder: PathBuf = folder("at_once");
        let start = std::sync::Barrier::new(16);
        let kept: Vec<(u8, String)> = std::thread::scope(|threads| {
            let of = |color: u8| {
                let (start, folder) = (&start, &folder);
                threads.spawn(move || {
                    let picture: Picture = picture(1, 1, |at| if at == 0 { color } else { 255 });
                    start.wait();
                    (color, keep(picture, folder).expect("written"))
                })
            };
            let started: Vec<_> = (0..16).map(of).collect();
            started.into_iter().map(|thread| thread.join().expect("it ends")).collect()
        });
        for (color, path) in kept {
            assert_eq!(read(&folder.join(&path)).expect("a picture").pixels.Bytes[0], color, "`{path}`");
        }
        std::fs::remove_dir_all(&folder).expect("deleted");
    }
}

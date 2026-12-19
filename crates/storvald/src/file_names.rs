//! Files and folders made, renamed and deleted from the side pane: what may
//! be a name, what the disk is asked, and the paths of the open files after
//! it. The page's part is `project_page/file_menu.rs`.

use std::path::Path;

use turbodot::gogo::{SavedBox, SavedLayout, SavedPart};

use crate::project_files::{folder_of, is_in};
use crate::text_file::in_words;

/// What Windows takes for a device, with any ending: `nul.txt` too.
const DEVICES: [&str; 22] = ["con", "prn", "aux", "nul", "com1", "com2", "com3", "com4", "com5", "com6", "com7", "com8", "com9", "lpt1", "lpt2", "lpt3", "lpt4", "lpt5", "lpt6", "lpt7", "lpt8", "lpt9"];

/// Whether a file is made, or a folder.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Made {
    File,
    Folder,
}

impl Made {
    pub fn word(self) -> &'static str {
        match self {
            Made::File => "file",
            Made::Folder => "folder",
        }
    }
}

/// The path that `name`, typed for something in the folder `folder`, stands
/// for, both from the project's folder: `new/plan.md` in `docs` is
/// `docs/new/plan.md`.
///
/// What Windows does not allow is refused everywhere: a project goes from one
/// PC to another, and `a:b` there is no file but a stream of `a` that no list
/// shows.
///
/// Returns why the name cannot be, in words for the person.
pub fn path_named(folder: &str, name: &str) -> Result<String, String> {
    let name: String = name.trim().replace('\\', "/");
    let name: &str = name.trim_end_matches('/');
    if name.is_empty() {
        return Err("Type a name.".to_string());
    }
    for part in name.split('/') {
        let stem: String = part.split('.').next().unwrap_or_default().to_lowercase();
        if part.is_empty() || part == "." || part == ".." {
            return Err("Between two `/` goes the name of a folder.".to_string());
        }
        if let Some(letter) = part.chars().find(|letter| letter.is_control() || ":*?\"<>|".contains(*letter)) {
            return Err(if letter.is_control() { "A name is one line of letters.".to_string() } else { format!("A name cannot have {letter} in it.") });
        }
        if part.ends_with(['.', ' ']) {
            return Err("A name cannot end with a point or a space.".to_string());
        }
        if DEVICES.contains(&stem.as_str()) {
            return Err(format!("Windows keeps the name {part} for itself."));
        }
    }
    Ok(if folder.is_empty() { name.to_string() } else { format!("{folder}/{name}") })
}

/// Whether nothing is at `path` in the project in `project`; else the words
/// for the person.
pub fn is_free(project: &Path, path: &str) -> Result<(), String> {
    if project.join(path).symlink_metadata().is_ok() { Err(taken(path)) } else { Ok(()) }
}

/// The whole path of what is at `path` in the project in `project`, as the PC
/// writes it: with `\\` on Windows.
pub fn on_disk(project: &Path, path: &str) -> String {
    let whole: String = project.join(path).display().to_string();
    if cfg!(windows) { whole.replace('/', "\\") } else { whole }
}

/// Makes an empty file or a folder at `path` in the project in `project`, and
/// the folders it lies in that are not there.
///
/// Returns why it could not be made: what is there already stays as it is.
pub fn make(project: &Path, path: &str, made: Made) -> Result<(), String> {
    is_free(project, path)?;
    let place = project.join(path);
    let done: std::io::Result<()> = match made {
        Made::Folder => std::fs::create_dir_all(&place),
        Made::File => place.parent().map_or(Ok(()), std::fs::create_dir_all).and_then(|()| std::fs::File::create_new(&place).map(drop)),
    };
    done.map_err(|why| format!("Storvald can't make it: {}.", in_words(&why)))
}

/// Gives the file or the folder at `from` the path `to`, both in the project
/// in `project`. Folders that are not there are made.
///
/// Returns why it stays as it is.
pub fn rename(project: &Path, from: &str, to: &str) -> Result<(), String> {
    if from == to {
        return Ok(());
    }
    if is_in(to, from) {
        return Err("A folder cannot go into itself.".to_string());
    }
    let (old, new) = (project.join(from), project.join(to));
    // `Notes.md` for `notes.md` is the same file where capitals mean nothing.
    let is_itself: bool = from.to_lowercase() == to.to_lowercase() && std::fs::canonicalize(&new).ok() == std::fs::canonicalize(&old).ok();
    if new.symlink_metadata().is_ok() && !is_itself {
        return Err(taken(to));
    }
    let done: std::io::Result<()> = new.parent().map_or(Ok(()), std::fs::create_dir_all).and_then(|()| std::fs::rename(&old, &new));
    done.map_err(|why| format!("Storvald can't rename it: {}.", in_words(&why)))
}

fn taken(path: &str) -> String {
    format!("{} is there already.", path.rsplit('/').next().unwrap_or(path))
}

/// What the path `path` is once `from` is called `to`; `None` when it does not
/// lie there.
pub fn renamed(path: &str, from: &str, to: &str) -> Option<String> {
    is_in(path, from).then(|| format!("{to}{}", &path[from.len()..]))
}

/// `layout` once `from` is called `to`: each open file's pane where it was.
pub fn renamed_in_layout(layout: &SavedLayout, from: &str, to: &str) -> SavedLayout {
    /// What a pane of an open file is called there, before its path.
    const FILE: &str = "file:";
    fn rename_in(boxes: &mut [SavedBox], from: &str, to: &str) {
        for group in boxes {
            for tab in group.tabs.iter_mut().chain(&mut group.hidden) {
                if let Some(path) = tab.strip_prefix(FILE).and_then(|path| renamed(path, from, to)) {
                    *tab = format!("{FILE}{path}");
                }
            }
            rename_in(&mut group.row, from, to);
            rename_in(&mut group.column, from, to);
        }
    }
    let mut layout: SavedLayout = layout.clone();
    for part in layout.parts.values_mut() {
        if let SavedPart::Row(boxes) | SavedPart::Column(boxes) = part {
            rename_in(boxes, from, to);
        }
    }
    layout
}

/// How much of the name of the file at `path` is picked to type over when it
/// is renamed: all but its ending, in letters.
pub fn stem_len(path: &str) -> usize {
    let name: &str = path[folder_of(path).len()..].trim_start_matches('/');
    name.rfind('.').filter(|at| *at > 0).map_or(name, |at| &name[..at]).chars().count()
}

/// Whether what is deleted at `place` goes into a recycle bin.
///
/// Windows has one on each drive that is built in, until the person turns it
/// off there ("Don't move files to the Recycle Bin"), and none on a stick, a
/// memory card or a drive of another PC.
#[cfg(windows)]
pub fn has_bin(place: &Path) -> bool {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Storage::FileSystem::{GetDriveTypeW, GetVolumeNameForVolumeMountPointW, GetVolumePathNameW};
    /// `DRIVE_FIXED` of winbase.h.
    const BUILT_IN: u32 = 3;
    let place: Vec<u16> = place.as_os_str().encode_wide().chain([0]).collect();
    let (mut root, mut drive): ([u16; 260], [u16; 60]) = ([0; 260], [0; 60]);
    // SAFETY: the names that go in end with a 0, and the two that are written
    // are as long as is said.
    let is_built_in: bool = unsafe { GetVolumePathNameW(place.as_ptr(), root.as_mut_ptr(), root.len() as u32) != 0 && GetDriveTypeW(root.as_ptr()) == BUILT_IN && GetVolumeNameForVolumeMountPointW(root.as_ptr(), drive.as_mut_ptr(), drive.len() as u32) != 0 };
    let drive: String = String::from_utf16_lossy(&drive);
    is_built_in && is_bin_on(drive.trim_end_matches('\0'), number_in_registry)
}

/// Where Windows keeps a setting: for the whole PC, or for who is signed in.
#[cfg(windows)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Of {
    Pc,
    Person,
}

/// Whether the bin of the drive `drive` (`\\?\Volume{…}\`, as Windows names
/// it) is on. `read` gives the number a setting has.
///
/// Needed because Windows says nothing when it deletes for good on a drive
/// whose bin is off: the question would promise a file that is gone.
#[cfg(windows)]
fn is_bin_on(drive: &str, read: impl Fn(Of, &str, &str) -> Option<u32>) -> bool {
    const EXPLORER: &str = "Software\\Microsoft\\Windows\\CurrentVersion";
    let Some(id) = drive.find('{').and_then(|from| drive[from..].find('}').map(|to| &drive[from..=from + to])) else { return false };
    let is_set = |of: Of, key: &str, name: &str| read(of, &format!("{EXPLORER}\\{key}"), name).is_some_and(|number| number != 0);
    // What who runs the PC forbids, then what the bin's own settings say.
    let is_off: bool = [Of::Pc, Of::Person].into_iter().any(|of| is_set(of, "Policies\\Explorer", "NoRecycleFiles"));
    !is_off && !is_set(Of::Person, &format!("Explorer\\BitBucket\\Volume\\{id}"), "NukeOnDelete")
}

/// The number `name` at `key` in Windows' registry. `None`: there is none.
#[cfg(windows)]
fn number_in_registry(of: Of, key: &str, name: &str) -> Option<u32> {
    use windows_sys::Win32::System::Registry::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, RRF_RT_REG_DWORD, RegGetValueW};
    let wide = |text: &str| text.encode_utf16().chain([0]).collect::<Vec<u16>>();
    let (key, name): (Vec<u16>, Vec<u16>) = (wide(key), wide(name));
    let root = if of == Of::Pc { HKEY_LOCAL_MACHINE } else { HKEY_CURRENT_USER };
    let (mut number, mut len): (u32, u32) = (0, size_of::<u32>() as u32);
    // SAFETY: both names end with a 0, and `number` has the `len` bytes said.
    let code: u32 = unsafe { RegGetValueW(root, key.as_ptr(), name.as_ptr(), RRF_RT_REG_DWORD, std::ptr::null_mut(), (&raw mut number).cast(), &mut len) };
    (code == 0).then_some(number)
}

#[cfg(not(windows))]
pub fn has_bin(_place: &Path) -> bool {
    true
}

/// Deletes the file or the folder at `place`, which no bin keeps.
///
/// Returns why it is still there, all of it or a part.
pub fn delete_for_good(place: &Path) -> Result<(), String> {
    let is_folder: bool = place.symlink_metadata().is_ok_and(|is| is.is_dir());
    if is_folder { std::fs::remove_dir_all(place) } else { std::fs::remove_file(place) }.map_err(|why| format!("Storvald can't delete it: {}.", in_words(&why)))
}

/// Puts the file or the folder at `place` into the PC's recycle bin.
///
/// Windows asks first, in a window of its own, when it has to delete for good
/// after all: a file too large for the bin.
///
/// Returns why it stays where it is; "" when the person said no to Windows.
#[cfg(windows)]
pub fn put_in_bin(place: &Path) -> Result<(), String> {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::UI::Shell::{FO_DELETE, FOF_ALLOWUNDO, FOF_NOCONFIRMATION, FOF_NOERRORUI, FOF_SILENT, FOF_WANTNUKEWARNING, SHFILEOPSTRUCTW, SHFileOperationW};
    // Its slashes as Windows writes them: the shell takes no other. The list
    // of names ends with an empty one.
    let from: Vec<u16> = place.as_os_str().encode_wide().map(|letter| if letter == u16::from(b'/') { u16::from(b'\\') } else { letter }).chain([0, 0]).collect();
    let mut asked: SHFILEOPSTRUCTW = SHFILEOPSTRUCTW { hwnd: 0, wFunc: FO_DELETE, pFrom: from.as_ptr(), pTo: std::ptr::null(), fFlags: (FOF_ALLOWUNDO | FOF_NOCONFIRMATION | FOF_WANTNUKEWARNING | FOF_NOERRORUI | FOF_SILENT) as u16, fAnyOperationsAborted: 0, hNameMappings: std::ptr::null_mut(), lpszProgressTitle: std::ptr::null() };
    // SAFETY: `asked` and the names it points to live until the call returns.
    let code: i32 = unsafe { SHFileOperationW(&mut asked) };
    match code {
        0 if asked.fAnyOperationsAborted == 0 => Ok(()),
        0 => Err(String::new()),
        _ => Err("Storvald can't delete it: another program may have it open.".to_string()),
    }
}

#[cfg(not(windows))]
pub fn put_in_bin(place: &Path) -> Result<(), String> {
    trash::delete(place).map_err(|why| format!("Storvald can't delete it: {why}."))
}

/// What the PC calls its bin.
pub const BIN: &str = if cfg!(windows) { "Recycle Bin" } else { "Trash" };

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn test_folder(name: &str) -> PathBuf {
        let folder: PathBuf = std::env::temp_dir().join(format!("storvald_names_{name}_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(&folder).unwrap();
        folder
    }

    /// Red when a name that Windows cannot have is asked of the disk, or one
    /// with folders in it goes elsewhere.
    #[test]
    fn a_name_is_a_path_in_its_folder() {
        assert_eq!(path_named("", " notes.md "), Ok("notes.md".to_string()));
        assert_eq!(path_named("docs", "new\\plan.md"), Ok("docs/new/plan.md".to_string()));
        assert_eq!(path_named("docs", ".gitignore"), Ok("docs/.gitignore".to_string()));
        assert_eq!(path_named("", "new/"), Ok("new".to_string()));
        for name in ["", "  ", "a//b", "/a", "../a", "a/..", "a:b", "what?", "a.", "a ./b", "nul", "Con.txt", "a\tb", "C:/a"] {
            assert!(path_named("docs", name).is_err_and(|why| !why.is_empty()), "{name:?}");
        }
    }

    /// Red when something that is there is written over, a folder in a name is
    /// not made, or a name cannot change its capitals.
    #[test]
    fn what_is_there_stays() {
        let project: PathBuf = test_folder("disk");
        assert_eq!(make(&project, "docs/new/plan.md", Made::File), Ok(()));
        std::fs::write(project.join("docs/new/plan.md"), "words").unwrap();
        assert_eq!(make(&project, "docs/new/plan.md", Made::File), Err("plan.md is there already.".to_string()));
        assert_eq!(make(&project, "docs/new", Made::Folder), Err("new is there already.".to_string()));
        assert_eq!(make(&project, "b.md", Made::File), Ok(()));
        assert_eq!(rename(&project, "b.md", "docs/new/plan.md"), Err("plan.md is there already.".to_string()));
        assert_eq!(rename(&project, "docs/new/plan.md", "docs/new/Plan.md"), Ok(()));
        assert_eq!(rename(&project, "docs", "docs/old"), Err("A folder cannot go into itself.".to_string()));
        assert_eq!(rename(&project, "docs", "texts/old"), Ok(()));
        assert_eq!(std::fs::read(project.join("texts/old/new/Plan.md")).unwrap(), b"words");
        assert!(rename(&project, "none.md", "c.md").is_err_and(|why| !why.contains("os error")));
        let _ = std::fs::remove_dir_all(&project);
    }

    /// Red when an open file of a folder that was renamed loses its pane, or
    /// `docs-old` goes with `docs`.
    #[test]
    fn open_files_go_with_their_folder() {
        assert_eq!(renamed("docs/a.md", "docs", "texts"), Some("texts/a.md".to_string()));
        assert_eq!(renamed("docs", "docs", "texts"), Some("texts".to_string()));
        assert_eq!(renamed("docs-old/a.md", "docs", "texts"), None);
        let group = |tabs: &[&str]| SavedBox { tabs: tabs.iter().map(|tab| tab.to_string()).collect(), picked: Some(1), ..SavedBox::default() };
        let layout = |first: &str, second: &str| {
            let mut layout: SavedLayout = SavedLayout::default();
            layout.parts.insert("panes".to_string(), SavedPart::Row(vec![group(&["sidePane"]), SavedBox { column: vec![group(&["file:b.md", first]), group(&[second])], ..SavedBox::default() }]));
            layout
        };
        assert_eq!(renamed_in_layout(&layout("file:docs/a.md", "file:docs/x/c.rs"), "docs", "texts"), layout("file:texts/a.md", "file:texts/x/c.rs"));
    }

    /// Red when the temporary folder of a PC, on its own drive, is said to have
    /// no bin, or a path that is nowhere is said to have one.
    #[test]
    #[cfg(windows)]
    fn a_built_in_drive_has_a_bin() {
        // What the drive is on the PC of a test is not known: that it is asked
        // is.
        let temp: PathBuf = std::env::temp_dir();
        assert_eq!(has_bin(&temp), has_bin(&temp.join("not/there/yet.md")));
        assert_eq!(on_disk(Path::new("C:/games/moon"), "docs/a.md"), "C:\\games\\moon\\docs\\a.md");
    }

    /// Red when a drive whose bin the person turned off is said to have one: the
    /// question then promises a file that is gone.
    #[test]
    #[cfg(windows)]
    fn a_bin_that_is_turned_off_is_none() {
        const DRIVE: &str = "\\\\?\\Volume{12ab-34}\\";
        const OF_DRIVE: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\BitBucket\\Volume\\{12ab-34}";
        const OF_ALL: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Policies\\Explorer";
        let with = |settings: &[(Of, &str, &str, u32)]| is_bin_on(DRIVE, |of, key, name| settings.iter().find(|set| (set.0, set.1, set.2) == (of, key, name)).map(|set| set.3));
        assert!(with(&[]), "a drive whose bin nobody has opened");
        assert!(with(&[(Of::Person, OF_DRIVE, "NukeOnDelete", 0)]));
        assert!(!with(&[(Of::Person, OF_DRIVE, "NukeOnDelete", 1)]));
        assert!(with(&[(Of::Person, &OF_DRIVE.replace("12ab", "99ff"), "NukeOnDelete", 1)]), "another drive's");
        for of in [Of::Pc, Of::Person] {
            assert!(!with(&[(of, OF_ALL, "NoRecycleFiles", 1)]), "{of:?}");
        }
        assert!(!is_bin_on("", |_, _, _| None), "a drive Windows has no name for");
        // The registry itself is read: a number each PC has.
        assert!(number_in_registry(Of::Pc, "Software\\Microsoft\\Windows NT\\CurrentVersion", "CurrentMajorVersionNumber").is_some_and(|number| number >= 10));
        assert_eq!(number_in_registry(Of::Person, "Software\\Storvald\\None", "None"), None);
    }

    #[test]
    fn a_folder_is_deleted_for_good_with_what_it_holds() {
        let project: PathBuf = test_folder("good");
        assert_eq!(make(&project, "docs/a.md", Made::File), Ok(()));
        assert_eq!(delete_for_good(&project.join("docs")), Ok(()));
        assert!(!project.join("docs").exists());
        assert!(delete_for_good(&project.join("docs")).is_err_and(|why| !why.contains("os error")));
        let _ = std::fs::remove_dir_all(&project);
    }

    #[test]
    fn a_rename_types_over_the_name_and_keeps_the_ending() {
        assert_eq!(["docs/plan.md", "a.tar.gz", ".gitignore", "docs/é.md", "LICENSE"].map(stem_len), [4, 5, 10, 1, 7]);
    }
}

//! Shows a file in the PC's own file manager, picked in the folder it lies in:
//! Explorer, Finder, or what Linux has.

use std::path::Path;
use std::process::Command;

use crate::cannot::{cannot, name_at};

/// What this PC calls it.
#[cfg(windows)]
const FILE_MANAGER: &str = "Explorer";
#[cfg(target_os = "macos")]
const FILE_MANAGER: &str = "Finder";
#[cfg(not(any(windows, target_os = "macos")))]
const FILE_MANAGER: &str = "file manager";

/// The words of the menu's line: "Show in Explorer".
pub fn words() -> String {
    format!("Show in {FILE_MANAGER}")
}

/// Opens the file manager on the folder that the file or the folder at `place`
/// lies in, with that one picked.
///
/// Returns why not, for the person to read.
///
/// WARNING: on Linux it waits for the file manager's answer: call it on a
/// thread.
pub fn show(place: &Path) -> Result<(), String> {
    // Explorer opens another folder for one that is gone, and says nothing.
    place.symlink_metadata().and_then(|_| ask_file_manager(place)).map_err(|why| cannot(format!("show `{}` in {FILE_MANAGER}", name_at(place)), why))
}

#[cfg(windows)]
fn ask_file_manager(place: &Path) -> std::io::Result<()> {
    use std::os::windows::process::CommandExt;
    let explorer = std::env::var_os("SystemRoot").map_or_else(|| "explorer.exe".into(), |windows| Path::new(&windows).join("explorer.exe"));
    // `raw_arg`: Explorer wants the quotes around the path alone. It ends with
    // 1 also when all went well, so nobody asks how it ended.
    Command::new(explorer).raw_arg(selected(place)).spawn().map(drop)
}

/// What Explorer is told to pick `place`. It takes no `/` in a path.
#[cfg(any(windows, test))]
fn selected(place: &Path) -> String {
    format!("/select,\"{}\"", place.display().to_string().replace('/', "\\"))
}

#[cfg(target_os = "macos")]
fn ask_file_manager(place: &Path) -> std::io::Result<()> {
    ended_well(Command::new("open").arg("-R").arg(place))
}

/// Each desktop's file manager answers to one name on D-Bus. Where none does,
/// the folder opens with nothing picked.
#[cfg(not(any(windows, target_os = "macos")))]
fn ask_file_manager(place: &Path) -> std::io::Result<()> {
    let mut by_name: Command = Command::new("dbus-send");
    by_name.args(["--session", "--print-reply", "--reply-timeout=3000", "--dest=org.freedesktop.FileManager1", "/org/freedesktop/FileManager1", "org.freedesktop.FileManager1.ShowItems"]);
    by_name.arg(format!("array:string:{}", as_uri(place))).arg("string:");
    ended_well(&mut by_name).or_else(|_| ended_well(Command::new("xdg-open").arg(place.parent().unwrap_or(place))))
}

/// `place` as a `file://` address. Each byte but the plain ones is written as
/// `%2C`: `dbus-send` takes a comma for the end of a name.
#[cfg(any(not(any(windows, target_os = "macos")), test))]
fn as_uri(place: &Path) -> String {
    let mut uri: String = "file://".to_string();
    for byte in place.as_os_str().as_encoded_bytes() {
        if byte.is_ascii_alphanumeric() || b"/-_.~".contains(byte) { uri.push(char::from(*byte)) } else { uri.push_str(&format!("%{byte:02X}")) }
    }
    uri
}

/// Runs `command` to its end. An error too when it says that it failed.
#[cfg(not(windows))]
fn ended_well(command: &mut Command) -> std::io::Result<()> {
    let ended: std::process::Output = command.output()?;
    if ended.status.success() { Ok(()) } else { Err(std::io::Error::other(String::from_utf8_lossy(&ended.stderr).trim().to_string())) }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Red when a path with a space or a comma is cut on its way to the file
    /// manager, which then opens another folder.
    #[test]
    fn a_path_reaches_the_file_manager_whole() {
        assert_eq!(selected(Path::new("C:/games/Moon Lander/a, b.txt")), "/select,\"C:\\games\\Moon Lander\\a, b.txt\"");
        assert_eq!(as_uri(Path::new("/home/me/Moon Lander/a, \u{e4}.txt")), "file:///home/me/Moon%20Lander/a%2C%20%C3%A4.txt");
    }

    #[test]
    fn a_file_that_is_gone_is_said() {
        let gone: String = show(Path::new("no such folder/plan.txt")).expect_err("nothing is there");
        assert!(gone.starts_with("Cannot show `plan.txt` in "), "{gone}");
    }
}

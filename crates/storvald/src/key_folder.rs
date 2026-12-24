//! The folder the person keeps the signing keys of their programs' releases
//! in: `storvald key-folder`, and "Signing keys" in Settings.
//!
//! Needed because a key that is lost ends the updates of every copy out there,
//! so it must lie where a new Windows does not delete it, and only the person
//! knows such a place. Claude asks them at their first release, and Storvald
//! keeps the answer for the next program.
//!
//! In a file of its own, not among the settings: Claude writes it with a call
//! of the command while the window, which holds the settings, is open.

use std::path::{Path, PathBuf};

use crate::cannot::cannot;

/// The command that says the folder, or keeps another.
pub const KEY_FOLDER: &str = "key-folder";

/// How `key-folder` is written, for a call that is not.
pub const USAGE: &str = "storvald key-folder [<folder>]";

const FILE_NAME: &str = "key-folder.txt";

/// The folder, as it was kept in Storvald's own (`settings::data_folder`).
/// `None`: the person was not asked yet.
pub fn read(data_folder: &Path) -> Option<PathBuf> {
    let text: String = std::fs::read_to_string(data_folder.join(FILE_NAME)).ok()?;
    Some(text.trim()).filter(|text| !text.is_empty()).map(PathBuf::from)
}

/// Keeps `folder`, and makes it when it is not there.
///
/// Returns why not, in words for the person.
pub fn keep(data_folder: &Path, folder: &Path) -> Result<(), String> {
    if !folder.is_absolute() {
        return Err(format!("{} is no whole path", folder.display()));
    }
    std::fs::create_dir_all(folder).map_err(|why| cannot(format!("create folder `{}`", folder.display()), why))?;
    let file: PathBuf = data_folder.join(FILE_NAME);
    turbodot::write_whole(&file, folder.display().to_string()).map_err(|why| format!("{}: {why}", file.display()))
}

/// Answers `storvald key-folder [<folder>]`: keeps the folder named, if one is,
/// and says which one it is.
///
/// Returns what to print; or that there is none yet, and what to do.
pub fn answer(data_folder: &Path, folder: Option<&Path>) -> Result<String, String> {
    if let Some(folder) = folder {
        keep(data_folder, folder)?;
    }
    read(data_folder).map(|folder| folder.display().to_string()).ok_or_else(|| format!("No folder yet. Ask the person for one that survives reinstalling this PC (another drive, a USB stick, a synced folder), then: {USAGE}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_folder_that_is_kept_is_said_and_made() {
        let data: PathBuf = std::env::temp_dir().join(format!("storvald_keys_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&data);
        assert!(answer(&data, None).expect_err("none yet").contains("Ask the person"));
        assert!(answer(&data, Some(Path::new("keys"))).is_err(), "from which folder?");
        let keys: PathBuf = data.join("another drive").join("keys");
        assert_eq!(answer(&data, Some(&keys)), Ok(keys.display().to_string()));
        assert_eq!((answer(&data, None), keys.is_dir()), (Ok(keys.display().to_string()), true));
        let _ = std::fs::remove_dir_all(&data);
    }
}

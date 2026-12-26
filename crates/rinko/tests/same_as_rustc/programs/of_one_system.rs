//! What `std` has for one system alone.

use std::ffi::OsStr;
use std::process::Command;

#[cfg(windows)]
fn of_this_system() {
    use std::os::windows::ffi::OsStrExt;
    use std::os::windows::fs::{MetadataExt, OpenOptionsExt, symlink_dir};
    use std::os::windows::process::CommandExt;

    const IS_FOLDER: u32 = 16;
    const NO_WINDOW: u32 = 0x0800_0000;
    println!("{}", symlink_dir("", "no such folder/link").is_err());
    println!("{}", std::fs::metadata(".").unwrap().file_attributes() & IS_FOLDER);
    println!("{}", std::fs::OpenOptions::new().read(true).share_mode(0).open("no such file").is_err());
    let said = Command::new("cmd").raw_arg("/c echo moon").creation_flags(NO_WINDOW).output().unwrap().stdout;
    println!("{:?}", String::from_utf8(said).unwrap().trim());
    println!("{:?}", OsStr::new("mön").encode_wide().collect::<Vec<u16>>());
}

#[cfg(unix)]
fn of_this_system() {
    use std::os::unix::ffi::OsStrExt;
    use std::os::unix::fs::{MetadataExt, OpenOptionsExt, PermissionsExt, symlink};
    use std::os::unix::process::{CommandExt, ExitStatusExt};

    const IS_FOLDER: u32 = 0o040_000;
    println!("{}", symlink("", "no such folder/link").is_err());
    let folder = std::fs::metadata(".").unwrap();
    println!("{} {}", folder.mode() & IS_FOLDER, folder.permissions().mode() & 0o100);
    println!("{}", std::fs::OpenOptions::new().read(true).mode(0o600).open("no such file").is_err());
    let ended = Command::new("sh").arg0("moon").args(["-c", "echo $0"]).output().unwrap();
    println!("{:?} {:?}", String::from_utf8(ended.stdout), ended.status.signal());
    println!("{:?}", OsStr::new("mön").as_bytes());
}

fn main() {
    of_this_system();
}

//! The programs Storvald needs on the PC and does not carry: Git, Claude Code,
//! and Rust for its own builds. Where one is missing, the page that needs it
//! says so and has a button to get it (`ui/needed_line.gogo`,
//! docs/todo-storvald-masterplan.md/MP29).
//!
//! Storvald looks for them once its window shows, and again when the person
//! asks (`AppState::look_for_needed`).

use std::path::{Path, PathBuf};

use turbodot::prelude::*;

use crate::AppState;
use crate::ui::NeededLineNames;

/// A program Storvald needs on the PC.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Needed {
    /// For everything: Claude Code runs its commands in Git's shell on
    /// Windows, and a project's history is Git's.
    Git,
    /// For a session.
    ClaudeCode,
    /// For a project made with TurboDot, and one that runs live.
    Rust,
    /// Rust too, for "Local build" (`own_build`): the person builds Storvald.
    RustForStorvald,
}

impl Needed {
    /// The page its makers say how to install it on, for every system.
    ///
    /// Needed in place of an install command: that differs by system and goes
    /// stale inside the program, and the page has the right one.
    pub fn address(self) -> &'static str {
        match self {
            Needed::Git => "https://git-scm.com/downloads",
            Needed::ClaudeCode => "https://claude.com/product/claude-code",
            Needed::Rust | Needed::RustForStorvald => "https://rustup.rs",
        }
    }

    /// What its line says. `is_again`: the person had Storvald look once more.
    fn says(self, is_again: bool) -> &'static str {
        match (self, is_again) {
            (Needed::Git, false) => "Storvald needs Git.",
            (Needed::Git, true) => "Storvald still can't find Git.",
            (Needed::ClaudeCode, false) => "Sessions need Claude Code.",
            (Needed::ClaudeCode, true) => "Storvald still can't find Claude Code.",
            (Needed::Rust, false) => "Storvald needs Rust to build your app.",
            (Needed::RustForStorvald, false) => "A local build of Storvald needs Rust.",
            (Needed::Rust | Needed::RustForStorvald, true) => "Storvald still can't find Rust.",
        }
    }

    fn get(self) -> &'static str {
        match self {
            Needed::Git => "Get Git",
            Needed::ClaudeCode => "Get Claude Code",
            Needed::Rust | Needed::RustForStorvald => "Get Rust",
        }
    }
}

/// What the last look did not find.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Missing {
    pub git: bool,
    pub claude_code: bool,
    pub rust: bool,
    /// The person asked for this look.
    pub is_again: bool,
}

impl Missing {
    pub fn has(&self, needed: Needed) -> bool {
        match needed {
            Needed::Git => self.git,
            Needed::ClaudeCode => self.claude_code,
            Needed::Rust | Needed::RustForStorvald => self.rust,
        }
    }
}

/// Shows in `line` the first of `needed` that is missing. Nothing shows while
/// all are there, or before the first look ended.
pub fn show_line(host: &mut Host<AppState>, line: NeededLineNames, needed: &[Needed]) {
    let missing: Missing = host.app.missing;
    let first: Option<Needed> = first_missing(missing, needed);
    if let Some(first) = first {
        host.ui.set_text(line.says, first.says(missing.is_again));
        host.ui.set_text(line.get, first.get());
    }
    host.ui.set_visible(line.root, first.is_some());
}

/// Opens the page of the program that `show_line` shows for the same `needed`.
pub fn get(host: &mut Host<AppState>, needed: &[Needed]) {
    if let Some(first) = first_missing(host.app.missing, needed) {
        host.platform.open_url(first.address());
    }
}

fn first_missing(missing: Missing, needed: &[Needed]) -> Option<Needed> {
    needed.iter().copied().find(|needed| missing.has(*needed))
}

/// Where the first of `names` lies: in a folder of the `PATH`, or in one of
/// `others`, where its installer puts it.
pub fn program_on_pc(names: &[&str], others: impl IntoIterator<Item = PathBuf>) -> Option<PathBuf> {
    let on_path: Vec<PathBuf> = std::env::var_os("PATH").map(|path| std::env::split_paths(&path).collect()).unwrap_or_default();
    on_path.into_iter().chain(others).flat_map(|folder| names.iter().map(move |name| folder.join(name))).find(|program| program.is_file())
}

/// Where Git is on this PC. `None`: it is not there.
pub fn find_git() -> Option<PathBuf> {
    let of_installer = |variable: &str, folder: &str| std::env::var_os(variable).map(|parent| Path::new(&parent).join(folder));
    let others: Vec<PathBuf> = if cfg!(windows) { [of_installer("ProgramFiles", r"Git\cmd"), of_installer("LOCALAPPDATA", r"Programs\Git\cmd")].into_iter().flatten().collect() } else { Vec::new() };
    let git: PathBuf = program_on_pc(&[if cfg!(windows) { "git.exe" } else { "git" }], others)?;
    // Every Mac has a file of that name, which offers to install Git until
    // Apple's tools are there.
    let is_macs_stand_in: bool = cfg!(target_os = "macos") && git == Path::new("/usr/bin/git");
    let has_tools = || ["/Library/Developer/CommandLineTools", "/Applications/Xcode.app"].iter().any(|tools| Path::new(tools).exists());
    (!is_macs_stand_in || has_tools()).then_some(git)
}

/// Puts the folders that installers added to the PC's `PATH` since Storvald
/// started at the end of Storvald's own.
///
/// Needed on Windows, where a program keeps the `PATH` it started with: what
/// the person installed meanwhile would not be found until they start Storvald
/// again, nor would the programs Storvald starts find it.
pub fn follow_path_of_pc() {
    #[cfg(windows)]
    {
        let own: std::ffi::OsString = std::env::var_os("PATH").unwrap_or_default();
        if let Some(path) = with_new_folders(&own, &registry_paths()) {
            // SAFETY: on Windows, the one system this is compiled for, it may
            // be called with other threads running (its own documentation).
            unsafe { std::env::set_var("PATH", path) };
        }
    }
}

/// The path `own` with the folders of `of_pc` that it has not at its end.
/// `None`: it has them all.
pub fn with_new_folders(own: &std::ffi::OsStr, of_pc: &[std::ffi::OsString]) -> Option<std::ffi::OsString> {
    let known = |folder: &Path| folder.to_string_lossy().trim_end_matches(['\\', '/']).to_lowercase();
    let mut folders: Vec<PathBuf> = std::env::split_paths(own).collect();
    let mut seen: std::collections::HashSet<String> = folders.iter().map(|folder| known(folder)).collect();
    let before: usize = folders.len();
    folders.extend(of_pc.iter().flat_map(std::env::split_paths).filter(|folder| !folder.as_os_str().is_empty() && seen.insert(known(folder))));
    if folders.len() == before {
        return None;
    }
    // An error: a folder with a `"` in its name. The path stays as it is.
    std::env::join_paths(folders).ok()
}

/// The `PATH` a program started now gets from Windows: the PC's, then the
/// person's.
#[cfg(windows)]
fn registry_paths() -> [std::ffi::OsString; 2] {
    use std::os::windows::ffi::OsStringExt;
    use windows_sys::Win32::System::Registry::{HKEY, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, RRF_RT_REG_SZ, RegGetValueW};
    let wide = |text: &str| -> Vec<u16> { text.encode_utf16().chain([0]).collect() };
    let name: Vec<u16> = wide("Path");
    let read = |root: HKEY, key: &str| -> std::ffi::OsString {
        let key: Vec<u16> = wide(key);
        let mut bytes: u32 = 0;
        // SAFETY: both names end with a 0 and outlive the call. With no place
        // for the text it only says how long that is.
        let code: u32 = unsafe { RegGetValueW(root, key.as_ptr(), name.as_ptr(), RRF_RT_REG_SZ, std::ptr::null_mut(), std::ptr::null_mut(), &mut bytes) };
        if code != 0 {
            return std::ffi::OsString::new();
        }
        let mut text: Vec<u16> = vec![0; (bytes as usize).div_ceil(2)];
        // SAFETY: as above, and `text` holds the `bytes` the call may write.
        let code: u32 = unsafe { RegGetValueW(root, key.as_ptr(), name.as_ptr(), RRF_RT_REG_SZ, std::ptr::null_mut(), text.as_mut_ptr().cast(), &mut bytes) };
        let end: usize = if code == 0 { text.iter().position(|letter| *letter == 0).unwrap_or(text.len()) } else { 0 };
        std::ffi::OsString::from_wide(&text[..end])
    };
    [read(HKEY_LOCAL_MACHINE, r"SYSTEM\CurrentControlSet\Control\Session Manager\Environment"), read(HKEY_CURRENT_USER, "Environment")]
}

#[cfg(test)]
mod tests {
    use std::ffi::OsString;

    use super::*;

    /// The folders an installer added come after the ones Storvald started
    /// with, each once, however it is written.
    ///
    /// Red when a program installed while Storvald runs is not found, or when
    /// each look makes the path longer.
    #[test]
    fn new_folders_of_the_pcs_path_come_after_storvalds_own() {
        let join = |folders: &[&str]| -> OsString { std::env::join_paths(folders).expect("plain names") };
        let own: OsString = join(&["/one", "/Two/"]);
        let of_pc: [OsString; 2] = [join(&["/two", "/git/cmd"]), join(&["/one", "/git/cmd/", "/rust"])];
        let path: OsString = with_new_folders(&own, &of_pc).expect("two are new");
        assert_eq!(std::env::split_paths(&path).collect::<Vec<_>>(), ["/one", "/Two/", "/git/cmd", "/rust"].map(PathBuf::from));
        assert_eq!(with_new_folders(&path, &of_pc), None, "the next look adds none");
    }

    /// Windows itself says a path, with the variables in it filled in.
    #[cfg(windows)]
    #[test]
    fn windows_says_the_path_a_new_program_gets() {
        let [of_pc, _] = registry_paths();
        let folders: Vec<PathBuf> = std::env::split_paths(&of_pc).collect();
        assert!(folders.iter().any(|folder| folder.ends_with("System32") || folder.ends_with("system32")), "{folders:?}");
        assert!(!of_pc.to_string_lossy().contains('%'), "{of_pc:?}");
    }
}

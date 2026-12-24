//! Files that Rinko keeps from one start of a project to the next, in
//! `target/rinko/kept`. Everything in them can be made again: one that is
//! broken, or of another Rinko, counts as not there.

use std::fs;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::io;
use std::path::{Path, PathBuf};

use rayon::prelude::*;
use rinko_player::encode::{Encoded, message_from_bytes};

use super::files;
use super::metadata::Options;
use crate::written::Stamp;

/// What was kept as `kind` for these options. Looked for without asking cargo,
/// which takes a second.
pub fn read<T: Encoded>(options: &Options, kind: &str) -> Option<T> {
    let bytes: Vec<u8> = target_dirs(&options.folder).into_iter().find_map(|folder| fs::read(file_in(&folder.join("rinko"), options, kind)).ok())?;
    let (checked, bytes) = bytes.split_first_chunk::<8>()?;
    (u64::from_le_bytes(*checked) == number_of(bytes)).then(|| message_from_bytes(bytes).ok()).flatten()
}

/// `own_dir`: `Metadata::own_dir`.
pub fn write(own_dir: &Path, options: &Options, kind: &str, what: &impl Encoded) -> io::Result<()> {
    let mut bytes: Vec<u8> = vec![0; 8];
    what.write(&mut bytes);
    let checked: u64 = number_of(&bytes[8..]);
    bytes[..8].copy_from_slice(&checked.to_le_bytes());
    let to: PathBuf = file_in(own_dir, options, kind);
    fs::create_dir_all(to.parent().unwrap_or(own_dir))?;
    // In one step: two sessions of one project may end at once.
    let new: PathBuf = to.with_extension(format!("{kind}-{}", std::process::id()));
    fs::write(&new, bytes)?;
    fs::rename(&new, &to)
}

fn file_in(own_dir: &Path, options: &Options, kind: &str) -> PathBuf {
    own_dir.join("kept").join(format!("{:016x}.{kind}", asked(options)))
}

/// Files, each with a number for what was in it. `None`: it was not there.
pub type Seen = Vec<(String, Option<u64>)>;

pub fn see(files: impl IntoIterator<Item = PathBuf>) -> Seen {
    files.into_iter().map(|file| (text(&file), number_in(&file))).collect()
}

/// The first file that is not as it was.
pub fn changed(seen: &Seen) -> Option<&str> {
    seen.par_iter().find_first(|(file, number)| number_in(Path::new(file)) != *number).map(|(file, _)| file.as_str())
}

/// A number for what is in a file now.
fn number_in(file: &Path) -> Option<u64> {
    number_and_text(file).0
}

/// And its text, where it is one.
pub fn number_and_text(file: &Path) -> (Option<u64>, Option<String>) {
    match files::read_text(file) {
        Some(text) => (Some(number_of(text.as_bytes())), Some(text)),
        None => (fs::read(file).ok().map(|bytes| number_of(&bytes)), None),
    }
}

pub fn number_of(bytes: &[u8]) -> u64 {
    let mut number: DefaultHasher = DefaultHasher::new();
    number.write(bytes);
    number.finish()
}

pub fn text(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}

/// This Rinko, how it was asked, and what cargo and rustc go by that no file
/// says.
pub fn maker_of(options: &Options) -> u64 {
    const NAMES: [&str; 8] = ["CARGO_BUILD_", "CARGO_ENCODED_RUSTFLAGS", "CARGO_HOME", "CARGO_PROFILE_", "CARGO_TARGET_", "RUSTC", "RUSTFLAGS", "RUSTUP_TOOLCHAIN"];
    let mut environment: Vec<(String, String)> = std::env::vars_os().filter_map(|(name, value)| Some((name.into_string().ok()?, value.into_string().ok()?))).filter(|(name, _)| NAMES.iter().any(|start| name.starts_with(start))).collect();
    environment.sort_unstable();
    let rinko: Option<Stamp> = std::env::current_exe().ok().and_then(|rinko| Stamp::of(&rinko));
    let mut number: DefaultHasher = DefaultHasher::new();
    (rinko, asked(options), environment).hash(&mut number);
    number.finish()
}

fn asked(options: &Options) -> u64 {
    let Options { purpose, folder, program, packages, features, cargo_args } = options;
    let mut number: DefaultHasher = DefaultHasher::new();
    (purpose, std::path::absolute(folder).ok(), program, packages, features, cargo_args).hash(&mut number);
    number.finish()
}

/// The folder and those it is in.
pub fn folders_up(folder: &Path) -> Vec<PathBuf> {
    let folder: PathBuf = std::path::absolute(folder).unwrap_or_default();
    folder.ancestors().map(Path::to_path_buf).collect()
}

/// Where cargo looks for its settings, the nearest first.
pub fn cargo_configs(folder: &Path) -> Vec<PathBuf> {
    let home: Option<PathBuf> = std::env::var_os("CARGO_HOME").map(PathBuf::from).or_else(|| Some(std::env::home_dir()?.join(".cargo")));
    let folders = folders_up(folder).into_iter().map(|folder| folder.join(".cargo")).chain(home);
    folders.flat_map(|folder| ["config.toml", "config"].map(|name| folder.join(name))).collect()
}

/// Folders cargo can build this project in.
fn target_dirs(folder: &Path) -> Vec<PathBuf> {
    let from_environment = ["CARGO_TARGET_DIR", "CARGO_BUILD_TARGET_DIR"].into_iter().filter_map(std::env::var_os).map(|path| folder.join(path));
    let from_settings = cargo_configs(folder).into_iter().filter_map(|file| {
        // From the folder that `.cargo` is in.
        Some(file.parent()?.parent()?.join(target_dir_in(&fs::read_to_string(&file).ok()?)?))
    });
    from_environment.chain(from_settings).chain(folders_up(folder).into_iter().map(|folder| folder.join("target"))).collect()
}

/// `target-dir` of `[build]` in a file of cargo's settings.
fn target_dir_in(settings: &str) -> Option<String> {
    let mut table: &str = "";
    for line in settings.lines().map(str::trim) {
        if let Some(name) = line.strip_prefix('[') {
            table = name.trim_end_matches(']').trim();
        } else if let Some((name, value)) = line.split_once('=')
            && matches!((table, name.trim()), ("build", "target-dir") | ("", "build.target-dir"))
        {
            let value: &str = value.trim();
            let quote: char = value.chars().next().filter(|quote| matches!(quote, '"' | '\''))?;
            let path: &str = value[1..].split(quote).next()?;
            return Some(if quote == '"' { path.replace("\\\\", "\\") } else { path.to_string() });
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_written_is_read_until_a_bit_is_wrong() {
        let folder: PathBuf = std::env::temp_dir().join(format!("rinko-kept-{}", std::process::id()));
        fs::create_dir_all(&folder).unwrap();
        let options = Options { folder: folder.clone(), ..Options::default() };
        let own_dir: PathBuf = target_dirs(&folder)[0].join("rinko");
        assert_eq!(read::<String>(&options, "test"), None);
        write(&own_dir, &options, "test", &"a text".to_string()).unwrap();
        assert_eq!(read::<String>(&options, "test").as_deref(), Some("a text"));
        assert_eq!(read::<String>(&Options { features: vec!["more".into()], ..options.clone() }, "test"), None);

        let file: PathBuf = file_in(&own_dir, &options, "test");
        let mut bytes: Vec<u8> = fs::read(&file).unwrap();
        let last: usize = bytes.len() - 1;
        bytes[last] ^= 1;
        fs::write(&file, bytes).unwrap();
        assert_eq!(read::<String>(&options, "test"), None);
        fs::remove_file(&file).unwrap();
        fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn a_file_counts_as_changed_when_what_is_in_it_did() {
        let folder: PathBuf = std::env::temp_dir().join(format!("rinko-seen-{}", std::process::id()));
        fs::create_dir_all(&folder).unwrap();
        let (code, picture, missing): (PathBuf, PathBuf, PathBuf) = (folder.join("a.rs"), folder.join("a.png"), folder.join("no"));
        fs::write(&code, "fn main() {}\r\n").unwrap();
        fs::write(&picture, [0xff, 0]).unwrap();
        let seen: Seen = see([code.clone(), picture.clone(), missing.clone()]);
        fs::write(&code, "fn main() {}\n").unwrap();
        assert_eq!(changed(&seen), None, "a line's end is no change");
        fs::write(&picture, [0xff, 1]).unwrap();
        assert_eq!(changed(&seen), Some(text(&picture).as_str()));
        fs::write(&picture, [0xff, 0]).unwrap();
        fs::write(&missing, "").unwrap();
        assert_eq!(changed(&seen), Some(text(&missing).as_str()));
        fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn the_target_folder_is_read_from_cargos_settings() {
        assert_eq!(target_dir_in("[net]\nretry = 2\n[build]\njobs = 4\ntarget-dir = \"D:\\\\built\" # all of them\n").as_deref(), Some("D:\\built"));
        assert_eq!(target_dir_in("build.target-dir = '../built'\n").as_deref(), Some("../built"));
        assert_eq!(target_dir_in("[doc]\ntarget-dir = \"no\"\n"), None);
    }
}

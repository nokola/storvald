//! C code that a build script compiled for one of the project's own crates, made
//! into a library that the running program can load.
//!
//! Needed because `cc` and its like make archives: only a linker can put their
//! code into a program.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::time::{Duration, SystemTime};

use object::read::archive::ArchiveFile;
use object::read::coff::ImportFile;

#[cfg(target_vendor = "apple")]
use crate::world::LinkedKind;
use crate::world::Linked;
use crate::written::number_of;

/// What becomes one library.
pub struct Parts<'a> {
    /// How its file's name starts.
    pub name: &'a str,
    /// The archives, each with its bytes. All their code goes in, so that what
    /// its functions share is there once.
    pub archives: Vec<(&'a Path, &'a [u8])>,
    /// The other libraries that this code can call.
    pub others: Vec<&'a Linked>,
    /// Where the linker looks for those.
    pub folders: &'a [PathBuf],
    /// The same for macOS' frameworks.
    pub framework_folders: &'a [PathBuf],
}

/// How long the library of older code stays: the program that the next start
/// begins with can still name it.
const STAYS_FOR: Duration = Duration::from_secs(24 * 60 * 60);

impl Parts<'_> {
    /// The library, in `folder`. Makes it unless it is there. An error is what the
    /// linker says.
    pub fn library_in(&self, folder: &Path) -> Result<PathBuf, String> {
        let library: PathBuf = folder.join(format!("{}-{:016x}{}", self.name, self.number(), std::env::consts::DLL_SUFFIX));
        if library.is_file() {
            return Ok(library);
        }
        let in_words = |why: std::io::Error| why.to_string();
        fs::create_dir_all(folder).map_err(in_words)?;
        self.delete_old(folder);
        // Another Rinko can make the same one now.
        let unfinished: PathBuf = library.with_extension(format!("{}.part", std::process::id()));
        let mut command: Command = self.linker(&unfinished).map_err(in_words)?;
        let Output { status, stdout, stderr } = command.output().map_err(|why| format!("`{}` did not start: {why}", command.get_program().display()))?;
        if !status.success() {
            // Microsoft's linker says it on stdout.
            return Err(first_mistake(&[stdout, stderr].map(|said| String::from_utf8_lossy(&said).into_owned()).concat()));
        }
        fs::rename(&unfinished, &library).map_err(in_words)?;
        Ok(library)
    }

    /// The same for the same code, also when it is compiled again.
    ///
    /// Needed because a build script can run for something else, such as a
    /// picture: the C code keeps what it has in its values then.
    fn number(&self) -> u64 {
        let code: Vec<(&Path, Vec<[&[u8]; 2]>)> = self.archives.iter().map(|(file, bytes)| (*file, without_times(bytes))).collect();
        number_of(&(code, &self.others, self.folders, self.framework_folders))
    }

    fn delete_old(&self, folder: &Path) {
        let start: String = format!("{}-", self.name);
        let is_old = |file: &fs::DirEntry| file.metadata().and_then(|it| it.modified()).is_ok_and(|time| SystemTime::now().duration_since(time).is_ok_and(|age| age > STAYS_FOR));
        let files = fs::read_dir(folder).into_iter().flatten().filter_map(Result::ok);
        // Windows keeps one that a program has loaded. It goes another time.
        files.filter(|file| file.file_name().to_string_lossy().starts_with(&start) && is_old(file)).for_each(|file| _ = fs::remove_file(file.path()));
    }

    #[cfg(windows)]
    fn linker(&self, library: &Path) -> std::io::Result<Command> {
        // Windows finds only the functions in a library that this list names.
        let names: PathBuf = library.with_extension("def");
        let list: String = self.archives.iter().flat_map(|(_, bytes)| names_in(bytes)).map(|name| format!("    {name}\n")).collect();
        fs::write(&names, format!("EXPORTS\n{list}"))?;
        let mut command: Command = find_msvc_tools::find_tool(std::env::consts::ARCH, "link.exe").map_or_else(|| Command::new("link.exe"), |tool| tool.to_command());
        // `msvcrt`: the C library of a Rust program, for code that names none.
        command.args(["/NOLOGO", "/DLL", "/NOIMPLIB", "/NOEXP", "/DEFAULTLIB:msvcrt"]);
        command.arg(format!("/OUT:{}", library.display())).arg(format!("/DEF:{}", names.display()));
        command.args(self.archives.iter().map(|(file, _)| format!("/WHOLEARCHIVE:{}", file.display())));
        command.args(self.folders.iter().map(|folder| format!("/LIBPATH:{}", folder.display())));
        command.args(self.others.iter().map(|Linked { name, is_file_name, .. }| if *is_file_name { name.clone() } else { format!("{name}.lib") }));
        Ok(command)
    }

    #[cfg(target_vendor = "apple")]
    fn linker(&self, library: &Path) -> std::io::Result<Command> {
        let mut command = Command::new("cc");
        command.arg("-dynamiclib").arg("-o").arg(library);
        command.args(self.archives.iter().map(|(file, _)| format!("-Wl,-force_load,{}", file.display())));
        command.args(self.folders.iter().map(|folder| format!("-L{}", folder.display())));
        command.args(self.framework_folders.iter().map(|folder| format!("-F{}", folder.display())));
        for Linked { name, kind, is_file_name } in &self.others {
            match kind {
                LinkedKind::Framework => command.args(["-framework", name]),
                _ if *is_file_name => command.arg(name),
                _ => command.arg(format!("-l{name}")),
            };
        }
        Ok(command)
    }

    #[cfg(not(any(windows, target_vendor = "apple")))]
    fn linker(&self, library: &Path) -> std::io::Result<Command> {
        let mut command = Command::new("cc");
        // `defs`: the linker says what is nowhere, not the program when it runs.
        command.args(["-shared", "-Wl,-z,defs", "-o"]).arg(library);
        command.arg("-Wl,--whole-archive").args(self.archives.iter().map(|(file, _)| file)).arg("-Wl,--no-whole-archive");
        command.args(self.folders.iter().map(|folder| format!("-L{}", folder.display())));
        command.args(self.others.iter().map(|Linked { name, is_file_name, .. }| format!("-l{}{name}", if *is_file_name { ":" } else { "" })));
        // Every Rust program has these.
        command.args(["-lm", "-lpthread", "-ldl"]);
        Ok(command)
    }
}

/// All files in an archive, but for the time that Microsoft's compiler writes
/// behind the first 4 bytes of each.
fn without_times(archive: &[u8]) -> Vec<[&[u8]; 2]> {
    let Ok(file) = ArchiveFile::parse(archive) else { return vec![[archive, &[]]] };
    let files = file.members().filter_map(Result::ok).filter_map(|member| member.data(archive).ok());
    files.map(|bytes| if cfg!(windows) && bytes.len() >= 8 { [&bytes[..4], &bytes[8..]] } else { [bytes, &[]] }).collect()
}

/// The functions and values whose code or bytes are in an archive, by their C
/// names. Not what it says that DLLs have, and not what a compiler named.
pub fn names_in(archive: &[u8]) -> Vec<String> {
    let Ok(file) = ArchiveFile::parse(archive) else { return Vec::new() };
    let of_c = |name: &str| !name.is_empty() && name.bytes().all(|byte| byte.is_ascii_alphanumeric() || byte == b'_') && !name.contains("IMPORT_DESCRIPTOR");
    let is_here = |symbol: &object::read::archive::ArchiveSymbol<'_>| file.member(symbol.offset()).and_then(|member| member.data(archive)).is_ok_and(|bytes| ImportFile::parse(bytes).is_err());
    let symbols = file.symbols().ok().flatten().into_iter().flatten().filter_map(Result::ok);
    let mut names: Vec<String> = symbols.filter(is_here).filter_map(|symbol| String::from_utf8(symbol.name().to_vec()).ok()).filter(|name| of_c(name)).collect();
    names.sort_unstable();
    names.dedup();
    names
}

/// The line that says what is wrong, of all that a linker says, and the one after
/// it: there macOS' says the name.
fn first_mistake(said: &str) -> String {
    let lines: Vec<&str> = said.lines().map(str::trim).filter(|line| !line.is_empty()).collect();
    let says_it = |line: &&str| ["error", "undefined", "cannot find"].iter().any(|word| line.to_lowercase().contains(word));
    let at: usize = lines.iter().position(says_it).unwrap_or(0);
    lines[at..].iter().take(2).copied().collect::<Vec<&str>>().join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[cfg(windows)]
    fn the_same_code_compiled_again_is_the_same() {
        let archive = |object: &[u8; 12]| [format!("!<arch>\n{:<16}{:<12}{:<6}{:<6}{:<8}{:<10}`\n", "a.o/", 0, 0, 0, 644, object.len()).as_bytes(), object].concat();
        let number = |object: &[u8; 12]| Parts { name: "a", archives: vec![(Path::new("a.lib"), &archive(object))], others: Vec::new(), folders: &[], framework_folders: &[] }.number();
        assert_eq!(number(b"kindtimecode"), number(b"kindtickcode"));
        assert_ne!(number(b"kindtimecode"), number(b"kindtimemore"));
    }

    #[test]
    fn the_first_mistake_of_each_linker() {
        for (said, first) in [
            ("counts.lib(counts.o) : error LNK2019: unresolved external symbol called_back\r\nx.dll : fatal error LNK1120: 1 unresolved externals\r\n", "counts.lib(counts.o) : error LNK2019: unresolved external symbol called_back x.dll : fatal error LNK1120: 1 unresolved externals"),
            ("/usr/bin/ld: counts.o: in function `counts_up':\ncounts.c:(.text+0x5): undefined reference to `called_back'\n", "counts.c:(.text+0x5): undefined reference to `called_back'"),
            ("Undefined symbols for architecture arm64:\n  \"_called_back\", referenced from:\n      _counts_up in libcounts.a\n", "Undefined symbols for architecture arm64: \"_called_back\", referenced from:"),
        ] {
            assert_eq!(first_mistake(said), first);
        }
    }
}

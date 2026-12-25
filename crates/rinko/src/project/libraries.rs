//! Which file each C library is that the project's code calls. For a program
//! that is built, the linker finds that out.
//!
//! The player has the libraries that its crates call. Live code can name others
//! at any time: the player loads the files found here.

use std::collections::BTreeSet;
use std::fs::{self, File};
use std::io::Read as _;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};

use base_db::{Crate, FileId};
use hir_def::{HasModule, Lookup};
use object::read::archive::ArchiveFile;
use object::read::coff::ImportFile;
use rinko_player::libraries;
use rinko_player::name::Name;
use rustc_hash::FxHashMap;

use super::c_code::{self, Parts};
use super::metadata::Metadata;
use super::mistakes::MistakeKind;
use super::scripts::Script;
use crate::code::Foreign;
use crate::world::{Linked, LinkedAt, LinkedKind, World, linked_by, linked_in, start_of_item};

#[derive(Default)]
pub struct Libraries {
    /// Each crate with its package's folder.
    packages: Vec<(Crate, PathBuf)>,
    /// What each crate's build script links it to.
    of_scripts: FxHashMap<Crate, Vec<Linked>>,
    /// Where the linker looks before it looks where the system has them.
    folders: Vec<PathBuf>,
    /// The same for macOS' frameworks.
    framework_folders: Vec<PathBuf>,
    /// Where else a program that `cargo run` starts finds its DLLs.
    program_folders: Vec<PathBuf>,
    /// Where the libraries go that are made of C code.
    made_folder: PathBuf,
    /// Those that were found. Not the others: a person can put a file there at
    /// any time.
    found: Mutex<FxHashMap<Linked, Arc<Library>>>,
    dlls: Mutex<FxHashMap<String, Name>>,
    /// Those made of the C code in a package, by its folder.
    made: Mutex<FxHashMap<PathBuf, MadeLibrary>>,
}

/// The library that is made of the C code in a package.
#[derive(Clone, Default)]
struct MadeLibrary {
    /// With what is wrong: the last one that had nothing wrong.
    file: Option<Name>,
    wrong: Option<String>,
    /// Whether a build script has run since.
    is_old: bool,
}

/// What the linker finds for a name.
enum Library {
    /// Files to load. Several where one says that the library is in others.
    Loaded(Vec<Name>),
    /// Code that becomes part of a program, or a list that says which DLL has
    /// which function.
    Archive { file: PathBuf, bytes: Vec<u8> },
}

/// What code needs that calls functions of C libraries.
#[derive(Debug, Default)]
pub struct Needed {
    /// For `Function::libraries`.
    pub files: Vec<Name>,
    pub lacks: Vec<Lack>,
}

/// A library that live code calls and the program can't have.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Lack {
    /// Where the source names it: a file, and how many bytes come before it.
    pub place: (FileId, u32),
    pub text: String,
    pub kind: MistakeKind,
}

/// What a function needs of one library.
#[derive(Debug, PartialEq, Eq)]
enum Found {
    /// Nothing: the library does not have the function.
    Nothing,
    Load(Vec<Name>),
    /// The function's code is in this file.
    Code(PathBuf),
    /// The file that is not there.
    NoFile(String),
}

impl Libraries {
    /// `crates`: each with its package's folder.
    pub fn new(crates: impl Iterator<Item = (Crate, PathBuf)>, scripts: &FxHashMap<PathBuf, Script>, metadata: &Metadata) -> Libraries {
        let mut libraries = Libraries::default();
        for (krate, folder) in crates {
            if let Some(script) = scripts.get(&folder).filter(|script| !script.linked.is_empty()) {
                libraries.of_scripts.insert(krate, script.linked.iter().map(|words| Linked::of_script(words)).collect());
            }
            libraries.packages.push((krate, folder));
        }
        let named: BTreeSet<&String> = scripts.values().flat_map(|script| &script.link_folders).collect();
        for words in named {
            let (kind, folder) = words.split_once('=').unwrap_or(("", words));
            let to: &mut Vec<PathBuf> = if kind == "framework" { &mut libraries.framework_folders } else { &mut libraries.folders };
            to.push(metadata.workspace_root.join(folder));
        }
        if cfg!(windows) {
            // Microsoft's linker looks where cargo starts it.
            libraries.folders.push(metadata.workspace_root.clone());
        } else {
            libraries.folders.extend(std::env::var_os("LIBRARY_PATH").iter().flat_map(std::env::split_paths));
        }
        let built: PathBuf = metadata.target_dir.join("debug");
        libraries.program_folders = vec![metadata.folder().to_path_buf(), built.join("deps"), built];
        libraries.made_folder = metadata.rinko_folder().join("c");
        libraries
    }

    /// A build script ran: the files can be others now.
    pub fn look_again(&mut self) {
        self.found.get_mut().unwrap().clear();
        self.made.get_mut().unwrap().values_mut().for_each(|made| made.is_old = true);
    }

    /// What code needs that calls these functions, or has the addresses of these
    /// statics. `foreign`: without those the player has already.
    pub fn needed_for<'a>(&self, world: &World<'_>, foreign: impl Iterator<Item = &'a Foreign>) -> Needed {
        let db = world.db;
        let mut needed = Needed::default();
        for Foreign { name, block } in foreign {
            let krate: Crate = block.krate(db);
            // The program has all that Rust's own crates call.
            if krate.data(db).origin.is_lang() {
                continue;
            }
            let mut linked: Vec<LinkedAt> = linked_by(db, *block);
            if linked.is_empty() {
                linked.clone_from(linked_in(db, krate));
                let of_script = self.of_scripts.get(&krate).into_iter().flatten();
                linked.extend(of_script.map(|linked| LinkedAt { linked: linked.clone(), place: start_of_item(db, block.lookup(db).id.erase()) }));
            }
            for LinkedAt { linked, place } in linked {
                let (text, kind): (String, MistakeKind) = match self.find(&linked, name) {
                    Found::Nothing => continue,
                    Found::Code(_) if !world.is_live(krate) => continue,
                    Found::Load(files) => {
                        needed.files.extend(files);
                        continue;
                    }
                    Found::NoFile(file) => (no_library(&linked.name, &file), MistakeKind::Runs),
                    Found::Code(file) => {
                        let MadeLibrary { file: made, wrong, .. } = self.made_of(world, krate, &file);
                        needed.files.extend(made);
                        let Some(why) = wrong else { continue };
                        (format!("`{name}`: its code in `{}` can't be loaded. {why}", file.display()), MistakeKind::Limit)
                    }
                };
                if world.is_live(krate) {
                    needed.lacks.push(Lack { place, text, kind });
                }
            }
        }
        needed.files.sort_unstable();
        needed.files.dedup();
        needed.lacks.dedup();
        needed
    }

    /// The library that is made of all C code a crate's package is linked to, for
    /// its library and its programs: what one of them counts there the others can
    /// read. `archive`: one that has to be in it.
    fn made_of(&self, world: &World<'_>, krate: Crate, archive: &Path) -> MadeLibrary {
        let is_of_windows = |file: &Path| folders_of_windows().iter().any(|folder| file.starts_with(folder));
        if is_of_windows(archive) {
            return MadeLibrary { wrong: Some("That file came with Microsoft's compiler".into()), ..MadeLibrary::default() };
        }
        let Some(package): Option<&PathBuf> = self.packages.iter().find(|(known, _)| *known == krate).map(|(_, folder)| folder) else { return MadeLibrary::default() };
        // Held until the linker is done: the others need the same one.
        let mut made = self.made.lock().unwrap();
        let known: &mut MadeLibrary = made.entry(package.clone()).or_insert(MadeLibrary { is_old: true, ..MadeLibrary::default() });
        if !known.is_old {
            return known.clone();
        }
        let mut linked: Vec<&Linked> = Vec::new();
        for (krate, _) in self.packages.iter().filter(|(_, folder)| folder == package) {
            let all = linked_in(world.db, *krate).iter().map(|one| &one.linked).chain(self.of_scripts.get(krate).into_iter().flatten());
            all.for_each(|one| if !linked.contains(&one) { linked.push(one) });
        }
        let with_file: Vec<(&Linked, Arc<Library>)> = linked.into_iter().filter_map(|linked| Some((linked, self.library(linked)?))).collect();
        let (mut archives, mut others): (Vec<(&Path, &[u8])>, Vec<&Linked>) = (Vec::new(), Vec::new());
        for (linked, library) in &with_file {
            match &**library {
                Library::Archive { file, bytes } if !is_of_windows(file) && !c_code::names_in(bytes).is_empty() => {
                    if !archives.iter().any(|(known, _)| known == file) {
                        archives.push((file, bytes));
                    }
                }
                _ => others.push(linked),
            }
        }
        let name = package.file_name().unwrap_or_default().to_string_lossy();
        let parts = Parts { name: &name, archives, others, folders: &self.folders, framework_folders: &self.framework_folders };
        *known = match parts.library_in(&self.made_folder) {
            Ok(file) => MadeLibrary { file: Some(text_of(&file)), wrong: None, is_old: false },
            Err(why) => MadeLibrary { file: known.file, wrong: Some(why), is_old: false },
        };
        known.clone()
    }

    fn find(&self, linked: &Linked, function: &str) -> Found {
        let Some(library) = self.library(linked) else { return Found::NoFile(loaded_name(linked)) };
        match &*library {
            Library::Loaded(files) => Found::Load(files.clone()),
            Library::Archive { file, bytes } => match in_archive(bytes, function) {
                None => Found::Nothing,
                Some(None) => Found::Code(file.clone()),
                Some(Some(dll)) => self.dll(&dll, file.parent()).map_or(Found::NoFile(dll), |file| Found::Load(vec![file])),
            },
        }
    }

    fn library(&self, linked: &Linked) -> Option<Arc<Library>> {
        if let Some(known) = self.found.lock().unwrap().get(linked) {
            return Some(known.clone());
        }
        let found: Library = match () {
            () if cfg!(windows) => self.library_on_windows(linked)?,
            () if cfg!(target_vendor = "apple") => self.library_on_mac(linked)?,
            () => self.library_on_linux(linked)?,
        };
        let found: Arc<Library> = Arc::new(found);
        self.found.lock().unwrap().insert(linked.clone(), found.clone());
        Some(found)
    }

    /// `foo.lib` says which DLL has a function. It can have another name:
    /// `winspool.lib` names `winspool.drv`.
    fn library_on_windows(&self, linked: &Linked) -> Option<Library> {
        let archive_name: String = if linked.is_file_name { linked.name.clone() } else { format!("{}.lib", linked.name) };
        let in_folders = |folders: &[PathBuf]| folders.iter().find_map(|folder| archive(folder.join(&archive_name)));
        in_folders(&self.folders)
            // Before the many files of Windows' own: to find those takes a moment.
            .or_else(|| (linked.kind != LinkedKind::Static).then(|| self.dll(&loaded_name(linked), None)).flatten().map(|file| Library::Loaded(vec![file])))
            .or_else(|| in_folders(folders_of_windows()))
    }

    /// The file to load for a DLL's name. `beside`: the folder of the `.lib`
    /// that names it.
    fn dll(&self, name: &str, beside: Option<&Path>) -> Option<Name> {
        if let Some(known) = self.dlls.lock().unwrap().get(name) {
            return Some(*known);
        }
        let near = beside.into_iter().flat_map(|folder| [folder.to_path_buf(), folder.join("../bin")]);
        let file: Option<PathBuf> = near.chain(self.folders.iter().chain(&self.program_folders).cloned()).map(|folder| folder.join(name)).find(|file| file.is_file());
        let found: Name = match file {
            Some(file) => text_of(&file),
            None => libraries::is_found(name).then(|| name.into())?,
        };
        self.dlls.lock().unwrap().insert(name.to_string(), found);
        Some(found)
    }

    fn library_on_mac(&self, linked: &Linked) -> Option<Library> {
        let loaded: String = loaded_name(linked);
        let is_framework: bool = linked.kind == LinkedKind::Framework;
        let file: String = if is_framework { format!("{loaded}/{}", linked.name) } else { loaded };
        let is_loaded: bool = linked.kind != LinkedKind::Static;
        let folders: &[PathBuf] = if is_framework { &self.framework_folders } else { &self.folders };
        let in_folder = |folder: &PathBuf| {
            let shared: Option<PathBuf> = Some(folder.join(&file)).filter(|file| is_loaded && file.is_file());
            shared.map(|file| Library::Loaded(vec![text_of(&file)])).or_else(|| archive(folder.join(static_name(linked))))
        };
        // Most of the system's are no files: only the system knows them.
        let of_system = || {
            let folders: [&str; 2] = if is_framework { ["/System/Library/Frameworks", "/Library/Frameworks"] } else { ["/usr/lib", "/usr/local/lib"] };
            let files = folders.iter().map(|folder| format!("{folder}/{file}"));
            files.into_iter().find(|file| is_loaded && libraries::is_found(file)).map(|file| Library::Loaded(vec![file.into()]))
        };
        folders.iter().find_map(in_folder).or_else(of_system)
    }

    fn library_on_linux(&self, linked: &Linked) -> Option<Library> {
        self.folders.iter().cloned().chain(folders_of_linux()).find_map(|folder| {
            let shared = (linked.kind != LinkedKind::Static).then(|| self.shared_on_linux(&folder.join(loaded_name(linked)))).flatten();
            shared.map(Library::Loaded).or_else(|| archive(folder.join(static_name(linked))))
        })
    }

    /// The files to load for this one. `None`: it is not there, or for another
    /// kind of computer.
    fn shared_on_linux(&self, file: &Path) -> Option<Vec<Name>> {
        let start: Vec<u8> = first_bytes(file, 5)?;
        if start.starts_with(b"\x7fELF") {
            const FOR_64_BITS: u8 = 2;
            return (start.get(4) == Some(&FOR_64_BITS)).then(|| vec![text_of(file)]);
        }
        let script: String = fs::read_to_string(file).ok()?;
        let mut files: Vec<Name> = Vec::new();
        for named in named_in_script(&script) {
            match named.strip_prefix("-l") {
                Some(name) => {
                    let linked = Linked { name: name.to_string(), kind: LinkedKind::Any, is_file_name: false };
                    if let Library::Loaded(more) = self.library_on_linux(&linked)? {
                        files.extend(more);
                    }
                }
                None => files.push(text_of(&file.parent()?.join(named))),
            }
        }
        Some(files)
    }
}

fn no_library(name: &str, file: &str) -> String {
    format!("cannot find library `{name}`: there is no `{file}`. Your app panics when it calls a function of `{name}`")
}

/// What the file is called that a program loads.
fn loaded_name(Linked { name, kind, is_file_name }: &Linked) -> String {
    match kind {
        _ if *is_file_name => name.clone(),
        LinkedKind::Framework => format!("{name}.framework"),
        LinkedKind::Static => static_name(&Linked { name: name.clone(), kind: *kind, is_file_name: false }),
        LinkedKind::Any if cfg!(windows) => format!("{name}.dll"),
        LinkedKind::Any if cfg!(target_vendor = "apple") => format!("lib{name}.dylib"),
        LinkedKind::Any => format!("lib{name}.so"),
    }
}

/// What the file is called whose code becomes part of a program.
fn static_name(linked: &Linked) -> String {
    match linked.is_file_name {
        true => linked.name.clone(),
        false if cfg!(windows) => format!("{}.lib", linked.name),
        false => format!("lib{}.a", linked.name),
    }
}

/// As the system takes it: Windows wants no `/` in it, and no `..`.
fn text_of(file: &Path) -> Name {
    std::path::absolute(file).unwrap_or_else(|_| file.to_path_buf()).display().to_string().into()
}

/// `None`: the file is not there, or shorter.
fn first_bytes(file: &Path, count: usize) -> Option<Vec<u8>> {
    let mut bytes: Vec<u8> = vec![0; count];
    File::open(file).ok()?.read_exact(&mut bytes).ok()?;
    Some(bytes)
}

/// `None`: there is no such file, or it is something else.
fn archive(file: PathBuf) -> Option<Library> {
    let start: Vec<u8> = first_bytes(&file, object::archive::MAGIC.len())?;
    let bytes: Vec<u8> = (start == object::archive::MAGIC).then(|| fs::read(&file).ok()).flatten()?;
    Some(Library::Archive { file, bytes })
}

/// Whether an archive has a function. `Some(Some(…))`: it only says which DLL
/// does.
fn in_archive(bytes: &[u8], function: &str) -> Option<Option<String>> {
    let archive = ArchiveFile::parse(bytes).ok()?;
    let is_it = |name: &[u8]| name == function.as_bytes() || cfg!(target_vendor = "apple") && name.strip_prefix(b"_") == Some(function.as_bytes());
    let symbol = archive.symbols().ok()??.filter_map(Result::ok).find(|symbol| is_it(symbol.name()))?;
    let member: &[u8] = archive.member(symbol.offset()).ok()?.data(bytes).ok()?;
    Some(ImportFile::parse(member).ok().map(|import| String::from_utf8_lossy(import.dll()).into_owned()))
}

/// Where Microsoft's linker finds what comes with Windows' SDK.
fn folders_of_windows() -> &'static [PathBuf] {
    static FOLDERS: OnceLock<Vec<PathBuf>> = OnceLock::new();
    FOLDERS.get_or_init(|| {
        #[cfg(windows)]
        let of_tool = find_msvc_tools::find_tool(std::env::consts::ARCH, "link.exe").and_then(|tool| tool.env().into_iter().find(|(name, _)| name.eq_ignore_ascii_case("LIB")).map(|(_, value)| value.clone()));
        #[cfg(not(windows))]
        let of_tool = None;
        // In Microsoft's own terminal they are set already.
        let folders = of_tool.or_else(|| std::env::var_os("LIB"));
        // The list can end with a `;`.
        folders.iter().flat_map(std::env::split_paths).filter(|folder| !folder.as_os_str().is_empty()).collect()
    })
}

/// Where the linker looks on every Linux.
fn folders_of_linux() -> impl Iterator<Item = PathBuf> {
    let triple: String = format!("{}-linux-gnu", std::env::consts::ARCH);
    let folders = [format!("/usr/local/lib/{triple}"), format!("/lib/{triple}"), format!("/usr/lib/{triple}")];
    let inside = |folder: PathBuf| fs::read_dir(folder).into_iter().flatten().filter_map(Result::ok).map(|entry| entry.path());
    // GCC's own, such as `libstdc++.so` for C++.
    let of_gcc = inside("/usr/lib/gcc".into()).flat_map(inside);
    folders.into_iter().chain(["/usr/local/lib64", "/lib64", "/usr/lib64", "/usr/local/lib", "/lib", "/usr/lib"].map(String::from)).map(PathBuf::from).chain(of_gcc)
}

/// The files, and `-lname`, in a text that stands in for a library on Linux:
///
/// ```text
/// /* GNU ld script */
/// GROUP ( /lib/x86_64-linux-gnu/libm.so.6  AS_NEEDED ( /lib/x86_64-linux-gnu/libmvec.so.1 ) )
/// ```
fn named_in_script(script: &str) -> Vec<&str> {
    let without_comments = script.split("/*").enumerate().filter_map(|(at, part)| if at == 0 { Some(part) } else { part.split_once("*/").map(|(_, rest)| rest) });
    let words = without_comments.flat_map(|part| part.split(|letter: char| letter.is_whitespace() || matches!(letter, '(' | ')' | ',')));
    words.filter(|word| word.starts_with("-l") || word.contains(".so")).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn any(name: &str) -> Linked {
        Linked { name: name.into(), kind: LinkedKind::Any, is_file_name: false }
    }

    #[test]
    fn a_text_in_the_place_of_a_library_names_others() {
        let script: &str = "/* GNU ld script\n   Use the shared library, libm.so. */\nOUTPUT_FORMAT(elf64-x86-64)\nGROUP ( /lib/x86_64-linux-gnu/libm.so.6  AS_NEEDED ( /lib/x86_64-linux-gnu/libmvec.so.1 ) /usr/lib/x86_64-linux-gnu/libm_nonshared.a )\n";
        assert_eq!(named_in_script(script), ["/lib/x86_64-linux-gnu/libm.so.6", "/lib/x86_64-linux-gnu/libmvec.so.1"]);
        assert_eq!(named_in_script("INPUT(-lncursesw)"), ["-lncursesw"]);
    }

    /// One whose DLL has its name, one whose DLL has another, and one that is no
    /// DLL.
    #[test]
    #[cfg(windows)]
    fn the_dll_of_a_function_is_found() {
        let libraries = Libraries::default();
        let load = |file: &str| Found::Load(vec![file.into()]);
        assert_eq!(libraries.find(&any("user32"), "MessageBeep"), load("user32.dll"));
        assert_eq!(libraries.find(&Linked { is_file_name: true, ..any("USER32.dll") }, "MessageBeep"), load("USER32.dll"));
        assert_eq!(libraries.find(&any("winspool"), "GetDefaultPrinterW"), load("WINSPOOL.DRV"));
        assert_eq!(libraries.find(&any("winspool"), "no_such_function"), Found::Nothing);
        assert!(matches!(libraries.find(&any("uuid"), "IID_IUnknown"), Found::Code(file) if file.ends_with("uuid.lib")));
        assert_eq!(libraries.find(&any("no_such_library"), "MessageBeep"), Found::NoFile("no_such_library.dll".into()));
    }
}

//! Code for a computer that is not this one. Nothing of it runs.
//!
//! Needed because the standard library has source of its own for each kind of
//! processor: what a Mac's `HashMap` needs, no program on a PC gets to.

use std::path::{Path, PathBuf};

use hir::Crate;
use ide_db::RootDatabase;
use rinko::code::{Options, Target};
use rinko::project::{ProgramMaker, ProgramSource, WholeProgram};
use rinko::world::Compiled;

use super::project::{folder_of, manifest, write_all};
use super::source::load;

/// Those of `same_as_rustc` that get to what one computer has for itself: C
/// functions, maps, texts, threads, vectors.
const PROGRAMS: [&str; 3] = ["c_functions", "constants_among_arguments", "everyday"];

/// The statics of a player that nobody has built. It has no function: all of
/// `std` is made here too.
struct Statics;

impl Compiled for Statics {
    /// Statics alone have no small letter.
    fn symbol(&self, name: &str) -> Option<&str> {
        let is_static: bool = name.rsplit("::").next().is_some_and(|last| !last.contains(char::is_lowercase));
        (is_static || name.ends_with("{shim:tls#0}")).then_some("a_static")
    }

    fn crate_number(&self, _name: &str) -> Option<u64> {
        None
    }
}

#[test]
fn a_mac_gets_all_of_its_code() {
    let computer: &str = "aarch64-apple-darwin";
    let folder: PathBuf = folder_of("for-a-mac");
    let programs = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/same_as_rustc/programs");
    write_all(&folder, &[("Cargo.toml", &manifest("elsewhere", ""))]);
    for name in PROGRAMS {
        let text: String = std::fs::read_to_string(programs.join(name).with_extension("rs")).unwrap();
        write_all(&folder, &[(&format!("src/bin/{name}.rs"), &text)]);
    }
    let (db, _files): (RootDatabase, vfs::Vfs) = load(&folder, None, Some(computer));
    let target: Target = Target::of(computer.parse().unwrap(), Options { is_checked: true, has_stop_checks: true }).unwrap();
    let mut maker = ProgramMaker::default();
    for name in PROGRAMS {
        let krate: Crate = hir::attach_db(&db, || Crate::all(&db).into_iter().find(|krate| krate.display_name(&db).is_some_and(|it| it.to_string() == name))).expect(name);
        let source = ProgramSource { db: &db, krate: krate.into(), compiled: &Statics, target: &target };
        let made: WholeProgram = maker.make(&source, None).unwrap();
        println!("{name}: {} functions", made.code.functions.len());
        assert!(made.refused.is_empty(), "{name}:\n{}", made.refused.join("\n"));
    }
}

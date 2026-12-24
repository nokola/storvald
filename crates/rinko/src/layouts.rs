//! Whether Rinko lays types out in memory as the project's rustc does.
//!
//! Live code and compiled code hand each other values, so a type has to lie
//! the same way in both. Every Rust may do it another way. A Rinko that does
//! not know how says so, and runs nothing.

use std::collections::HashMap;
use std::fs;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::SystemTime;

use base_db::Crate;
use hir_def::{AdtId, FunctionId, VariantId};
use hir_ty::next_solver::{GenericArgs, Ty, TyKind};
use ide_db::RootDatabase;
use rustc_layout::{Size, TagEncoding, Variants};
use rustc_type_ir::inherent::IntoKind;

use crate::refusal::Refusal;
use crate::world::{Compiled, Instance, TypeLayout, What, World};
use crate::{player_build, written};

/// About 190 types and values: every kind of rule there is.
pub const TYPES: &str = include_str!("layouts/types.rs");

/// The check for one Rust, and where its result is kept.
pub struct Layouts {
    /// The player's own: several projects can be opened at once.
    folder: PathBuf,
    /// Another number for another Rust or another Rinko.
    made_of: u64,
    /// `1.100.1`
    rust: String,
}

impl Layouts {
    /// `rustc`: what `rustc -vV` says.
    pub fn new(folder: &Path, rustc: &str) -> Layouts {
        let mut made_of: DefaultHasher = DefaultHasher::new();
        // The lock file: it has the version of rustc's own calculator.
        let rinko = [include_str!("../Cargo.lock"), include_str!("layouts.rs"), include_str!("world/layout.rs"), include_str!("world/layout_plain.rs"), include_str!("world/layout_query.rs"), TYPES];
        (rustc, rinko).hash(&mut made_of);
        let rust: &str = rustc.lines().find_map(|line| line.strip_prefix("release: ")).unwrap_or("?");
        Layouts { folder: folder.to_owned(), made_of: made_of.finish(), rust: rust.to_owned() }
    }

    fn note(&self) -> PathBuf {
        self.folder.join("layouts-are-the-same.txt")
    }

    /// Writes the types down for rustc. `None`: they were compared before.
    pub fn ask(&self) -> Result<Option<PathBuf>, String> {
        if written::still_holds(&self.note(), self.made_of) {
            return Ok(None);
        }
        let file: PathBuf = self.folder.join("layouts.rs");
        fs::write(&file, TYPES).map_err(|why| format!("can't write `{}`: {why}", file.display()))?;
        Ok(Some(file))
    }

    /// `types`: the crate of `TYPES`. An error: a type lies in another way
    /// than Rinko thinks.
    pub fn compare(&self, db: &RootDatabase, types: Crate, compiled: &dyn Compiled, from_rustc: &str) -> Result<(), String> {
        let unlike: Vec<String> = hir::attach_db(db, || unlike(db, types, compiled, from_rustc));
        if !unlike.is_empty() {
            let rust: String = self.rust.split('.').take(2).collect::<Vec<_>>().join(".");
            return Err(format!("Rinko {} doesn't know Rust {rust} yet: install a newer Rinko, or use an older Rust for this project.\n{}", env!("CARGO_PKG_VERSION"), unlike.join("\n")));
        }
        written::note(&self.note(), self.made_of, &[], SystemTime::now()).map_err(|why| format!("can't write `{}`: {why}", self.note().display()))
    }
}

/// How the types in this file lie in memory, as the project's rustc has it:
/// a line for each.
pub fn ask_rustc(file: &Path) -> Result<String, String> {
    let folder: &Path = file.parent().unwrap_or(file);
    let program: PathBuf = file.with_extension(std::env::consts::EXE_EXTENSION);
    // In the project, so that a `rust-toolchain.toml` above counts.
    player_build::output_of(Command::new("rustc").current_dir(folder).args(["--edition=2024", "-Awarnings", "-Cdebuginfo=0", "-o"]).arg(&program).arg(file))?;
    player_build::output_of(&mut Command::new(&program))
}

/// The types that lie in another way here than in rustc's lines: up to five.
pub fn unlike(db: &RootDatabase, types: Crate, compiled: &dyn Compiled, from_rustc: &str) -> Vec<String> {
    let world: World<'_> = World::new(db, types, [], compiled);
    let functions: HashMap<String, FunctionId> = functions_of(db, types);
    let types_of = |function: &str| world.signature(&Instance { what: What::Function(*functions.get(function)?), args: GenericArgs::empty() }).ok();
    let mut listed: HashMap<&str, _> = [("size", "sizes"), ("fields", "fields"), ("variant", "variants")].map(|(kind, function)| (kind, types_of(function).map(|all| all.params).unwrap_or_default().into_iter())).into();

    let mut found: Vec<String> = Vec::new();
    for line in from_rustc.lines() {
        let words: Vec<&str> = line.split('\t').collect();
        let [kind, name, expected] = words[..3] else { unreachable!("three words at least") };
        let ty: Option<Ty<'_>> = match kind {
            "closure" => types_of(name).map(|all| all.returns),
            _ => listed.get_mut(kind).and_then(Iterator::next).and_then(|ty| if let TyKind::Ref(_, to, _) = ty.kind() { Some(to) } else { None }),
        };
        let bytes: Vec<u8> = words.get(3).map_or(Vec::new(), |bytes| bytes.split_whitespace().filter_map(|byte| byte.parse().ok()).collect());
        let own: Result<String, Refusal> = ty.ok_or_else(|| Refusal::anywhere("this type")).and_then(|ty| match kind {
            "fields" => places_in(&world, ty, expected),
            "variant" => Ok(format!("{} {}", size_of(&world.layout(ty)?), variant_in(&world, ty, &bytes)?)),
            _ => Ok(size_of(&world.layout(ty)?)),
        });
        let own: String = own.unwrap_or_else(|why| why.to_string());
        if own != expected {
            found.push(format!("    {kind} of `{name}`: {expected} in Rust, {own} here"));
        }
    }
    found.truncate(5);
    found
}

fn functions_of(db: &RootDatabase, krate: Crate) -> HashMap<String, FunctionId> {
    let all = hir::Crate::from(krate).root_module(db).declarations(db).into_iter();
    all.filter_map(|item| match item {
        hir::ModuleDef::Function(function) => Some((function.name(db).as_str().to_owned(), FunctionId::try_from(function).ok()?)),
        _ => None,
    })
    .collect()
}

fn size_of(layout: &TypeLayout<'_>) -> String {
    format!("{} {}", layout.size_bytes(), layout.align_bytes())
}

/// `small=4 big=0`: of the fields that `expected` has. rustc does not say
/// where a slice at a struct's end is.
fn places_in<'db>(world: &World<'db>, ty: Ty<'db>, expected: &str) -> Result<String, Refusal> {
    let names: Vec<String> = match ty.kind() {
        TyKind::Adt(adt, _) => {
            let id: VariantId = match adt.def_id() {
                AdtId::StructId(id) => id.into(),
                AdtId::UnionId(id) => id.into(),
                AdtId::EnumId(_) => return Err(Refusal::anywhere("the fields of an enum")),
            };
            id.fields(world.db).fields().iter().map(|(_, field)| field.name.as_str().to_owned()).collect()
        }
        TyKind::Tuple(items) => (0..items.len()).map(|at| at.to_string()).collect(),
        _ => Vec::new(),
    };
    let layout: TypeLayout<'db> = world.layout(ty)?;
    let is_asked = |name: &str| expected.split(' ').any(|one| one.split_once('=').is_some_and(|(asked, _)| asked == name));
    let asked = names.iter().enumerate().filter(|(_, name)| is_asked(name));
    Ok(asked.map(|(at, name)| format!("{name}={}", layout.field_offset_bytes(at as u32))).collect::<Vec<_>>().join(" "))
}

/// Which variant of its enum a value with these bytes is.
fn variant_in<'db>(world: &World<'db>, ty: Ty<'db>, bytes: &[u8]) -> Result<String, Refusal> {
    let none = || Refusal::anywhere("this enum");
    let variants = world.enum_variants(ty).ok_or_else(none)?;
    let layout: TypeLayout<'db> = world.layout(ty)?;
    let index: usize = match &layout.layout.variants {
        Variants::Empty => return Err(none()),
        Variants::Single { index } => index.0,
        Variants::Multiple { tag, tag_field, tag_encoding, .. } => {
            let (at, size): (usize, Size) = (layout.field_offset_bytes(tag_field.0 as u32) as usize, tag.size(world.data_layout()));
            let tag: &[u8] = bytes.get(at..at + size.bytes_usize()).ok_or_else(none)?;
            let number: u128 = tag.iter().rev().fold(0, |number, byte| number << 8 | u128::from(*byte));
            match tag_encoding {
                TagEncoding::Direct => {
                    let numbers: Vec<i128> = variants.iter().map(|variant| world.discriminant(*variant)).collect::<Result<_, _>>()?;
                    numbers.iter().position(|one| size.truncate(*one as u128) == number).ok_or_else(none)?
                }
                TagEncoding::Niche { untagged_variant, niche_variants, niche_start } => {
                    let first: usize = niche_variants.start.0;
                    let from_first: u128 = size.truncate(number.wrapping_sub(*niche_start));
                    if from_first <= (niche_variants.last.0 - first) as u128 { first + from_first as usize } else { untagged_variant.0 }
                }
            }
        }
    };
    Ok(world.enum_variant_name(*variants.get(index).ok_or_else(none)?))
}

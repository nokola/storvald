//! Values of a type that an edit changed: new ones are made of the old, and
//! the program goes on with them.
//!
//! Rinko writes Rust source for it, makes that like any other live code, and
//! the player runs it once, when the new code is in place. So a value is
//! moved, copied and dropped by the same rules as everywhere, and there is no
//! second way to read memory.
//!
//! How to read it: `changed` finds the types it is about, `obstacles` what
//! nobody can convert, `functions` writes the source with the help of
//! `names`, `containers` and `shared`. `Plan` is the result.
//!
//! Which values there are only their owner knows: the crate that runs the
//! program, such as one with a window. Its `Cargo.toml` names the function
//! that takes new values (`[package.metadata.rinko]`, `convert`).

mod changed;
mod containers;
mod functions;
mod names;
mod obstacles;
mod paths;
mod shared;
#[cfg(test)]
mod tests;

use std::fmt;

use base_db::Crate;
use hir_def::{AdtId, ModuleId, StaticId};
use hir_ty::next_solver::Ty;
use rinko_player::name::Name;
use rustc_hash::{FxHashMap, FxHashSet};
use vfs::FileId;

use super::made::Types;
use crate::code::Boxed;
use crate::world::{LiveType, Shape, World};
use changed::Changed;
use functions::{Functions, Source};
use names::{Side, names_module};

pub use names::OLD_MODULE;
pub use obstacles::in_functions;
pub use paths::Paths;

/// The project before and after an edit.
pub struct Edit<'a, 'db> {
    /// Of the source as it is now.
    pub world: &'a World<'db>,
    /// The types of the values that the running program has.
    pub before: &'a Types<'db>,
    /// The types of the newest code.
    pub now: &'a Types<'db>,
    /// The traits whose tables changed.
    pub traits: &'a [String],
    /// The project's own crates.
    pub live: &'a [Crate],
    pub takers: &'a [Taker],
    /// Types that a taker may hold, before the edit.
    pub held_before: &'a FxHashSet<AdtId>,
    /// Statics the program has and goes on with.
    pub statics: &'a [StaticId],
    pub boxed: &'a [&'a Boxed<'db>],
    /// Functions that may run now, with the types of their values.
    pub holds: &'a [(Name, &'a [Ty<'db>])],
    pub paths: &'a Paths,
}

/// A crate that holds values of the project's types from one moment to the
/// next, and takes new ones.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Taker {
    pub krate: Crate,
    /// Its function `unsafe fn(&str, fn(Old) -> New) -> bool`, from the crate
    /// on: `live::convert`.
    pub convert: String,
}

/// Why the old values can't be kept.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GiveUp {
    /// The field and its type, where one is the reason.
    place: Option<(String, String)>,
    /// The type of the value it is in, however deep: one that the crate which
    /// runs the program holds.
    held: Option<String>,
    what: String,
}

/// Source to add for a moment, and what to run of it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Plan {
    pub added: Vec<Added>,
    /// Functions to run, in this order: their crate and their name in
    /// `OLD_MODULE`.
    pub calls: Vec<(Crate, &'static str)>,
    copies: Vec<Copy>,
}

/// Text for a file, at this byte.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Added {
    pub file: FileId,
    pub at: u32,
    pub text: String,
}

/// The copy of an old type: it has to lie in memory as the old one did.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Copy {
    name: String,
    of: String,
    shape: Shape,
}

impl GiveUp {
    pub fn new(what: impl Into<String>) -> GiveUp {
        GiveUp { place: None, held: None, what: what.into() }
    }

    /// The innermost place counts.
    fn at(self, field: &str, of: &str) -> GiveUp {
        GiveUp { place: self.place.or_else(|| Some((field.to_string(), of.to_string()))), ..self }
    }
}

impl From<String> for GiveUp {
    fn from(what: String) -> GiveUp {
        GiveUp::new(what)
    }
}

impl fmt::Display for GiveUp {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.place {
            Some((field, of)) => write!(f, "`{field}` of `{of}`")?,
            None => return f.write_str(&self.what),
        }
        match self.held.as_ref().filter(|held| self.place.as_ref().is_some_and(|(_, of)| of != *held)) {
            Some(held) => write!(f, ", which the program holds in `{held}`: {}", self.what),
            None => write!(f, ": {}", self.what),
        }
    }
}

impl Plan {
    /// `None`: no value that changed can be there from one moment to the next.
    pub fn make<'db>(edit: &Edit<'_, 'db>) -> Result<Option<Plan>, GiveUp> {
        if edit.takers.is_empty() {
            return Err(GiveUp::new("no crate of the program takes new values (`convert` in its `[package.metadata.rinko]`)"));
        }
        let changed: Changed<'_, 'db> = Changed::of(edit);
        obstacles::look(edit, &changed)?;
        let held: FxHashSet<AdtId> = held_by(edit.world, edit.live, edit.takers);
        let mut functions = Functions::new(edit, &changed);
        // By name: a plan of one edit is the same each time.
        let mut roots: Vec<&LiveType<'db>> = changed.types().filter(|one| held.contains(&one.definition.id) || edit.held_before.contains(&one.definition.id)).collect();
        roots.sort_unstable_by(|a, b| a.name.cmp(&b.name));
        for root in roots {
            if changed.is_gone(root.definition.ty) {
                return Err(GiveUp::new(format!("`{}` is gone", root.name)));
            }
            call_for(edit, &mut functions, root).map_err(|why| GiveUp { held: Some(root.name.clone()), ..why })?;
        }
        match functions.names.copies.is_empty() {
            true => Ok(None),
            false => Plan::written(edit, &changed, functions).map(Some),
        }
    }

    fn written<'db>(edit: &Edit<'_, 'db>, changed: &Changed<'_, 'db>, mut functions: Functions<'_, 'db>) -> Result<Plan, GiveUp> {
        let copied: Vec<(Crate, String)> = functions.copies()?;
        let mut plan = Plan::default();
        for (ty, name) in &functions.names.copies {
            let of: &LiveType<'_> = changed.before(*ty).expect("a copy is of a known type");
            plan.copies.push(Copy { name: format!("{}::{OLD_MODULE}::{name}", edit.world.crate_name(of.definition.krate)), of: of.name.clone(), shape: of.shape.clone() });
        }
        for (krate, source) in edit.live.iter().zip(&functions.sources) {
            let copies: Vec<&str> = copied.iter().filter(|(of, _)| of == krate).map(|(_, text)| text.as_str()).collect();
            if copies.is_empty() && source.functions.is_empty() {
                continue;
            }
            let root: ModuleId = hir::Crate::from(*krate).root_module(edit.world.db).into();
            plan.add(edit, root, old_module(&copies, source))?;
        }
        for (module, lines) in functions.names.given.values() {
            plan.add(edit, *module, names_module(lines))?;
        }
        let with = |is_it: &dyn Fn(&Source) -> bool, name: &'static str| -> Vec<(Crate, &'static str)> { edit.live.iter().zip(&functions.sources).filter(|(_, source)| is_it(source)).map(|(krate, _)| (*krate, name)).collect() };
        plan.calls = with(&|source| !source.calls.is_empty(), "rinko_convert");
        plan.calls.extend(with(&|source| source.has_shared, "rinko_finish"));
        Ok(plan)
    }

    /// Adds text to the end of a module.
    fn add(&mut self, edit: &Edit<'_, '_>, to: ModuleId, text: String) -> Result<(), GiveUp> {
        let db = edit.world.db;
        let source = hir::Module::from(to).definition_source(db);
        let none = || GiveUp::new("a module that a macro wrote");
        let file: FileId = source.file_id.file_id().ok_or_else(none)?.file_id(db);
        let at: u32 = names::end_of(&source.value).ok_or_else(none)?;
        self.added.push(Added { file, at, text });
        Ok(())
    }

    /// Puts the added text into the files' own.
    pub fn write_into(&self, texts: &mut FxHashMap<FileId, String>) {
        let mut added: Vec<&Added> = self.added.iter().collect();
        // From the end, so that the other places stay right.
        added.sort_by_key(|one| std::cmp::Reverse(one.at));
        for one in added {
            if let Some(text) = texts.get_mut(&one.file) {
                text.insert_str(one.at as usize, &one.text);
            }
        }
    }

    /// Compares the copies with the old types themselves. `made`: the types of
    /// the code that was made with the added text.
    ///
    /// Needed so that nobody reads an old value by a wrong idea of it.
    pub fn check(&self, made: &Types<'_>) -> Result<(), GiveUp> {
        for copy in &self.copies {
            // Nothing reads one that is not there.
            let Some(found) = made.get(&copy.name) else { continue };
            if self.with_old_names(&found.shape) != copy.shape {
                return Err(GiveUp::new(format!("the old `{}` can't be written down", copy.of)));
            }
        }
        Ok(())
    }

    fn with_old_names(&self, shape: &Shape) -> Shape {
        let mut shape: Shape = shape.clone();
        for field in shape.variants.iter_mut().flat_map(|variant| &mut variant.fields) {
            // The longest first: `Enemy_1` is the start of `Enemy_12`.
            for copy in self.copies.iter().rev() {
                field.ty = field.ty.replace(&copy.name, &copy.of);
            }
        }
        shape
    }
}

/// The types of the project that a taker may hold: those with an `impl` of one
/// of its traits.
pub fn held_by(world: &World<'_>, live: &[Crate], takers: &[Taker]) -> FxHashSet<AdtId> {
    let db = world.db;
    let modules = live.iter().flat_map(|krate| hir::Crate::from(*krate).modules(db));
    let of_taker = modules.flat_map(|module| module.impl_defs(db)).filter(|one| one.trait_(db).is_some_and(|of| takers.iter().any(|taker| taker.krate == of.module(db).krate(db).into())));
    of_taker.filter_map(|one| one.self_ty(db).as_adt()).map(AdtId::from).collect()
}

/// Has the values of `root` that a taker holds converted.
fn call_for<'db>(edit: &Edit<'_, 'db>, functions: &mut Functions<'_, 'db>, root: &LiveType<'db>) -> Result<(), GiveUp> {
    let (ty, krate): (Ty<'db>, Crate) = (root.definition.ty, root.definition.krate);
    let name: String = functions.of_own_type(ty, ty, krate)?;
    let (old, new): (String, String) = (functions.names.text(ty, Side::Before, krate)?, functions.names.text(ty, Side::Now, krate)?);
    for taker in edit.takers {
        let taker: String = format!("{}::{}", functions.names.crate_path(taker.krate, krate)?, taker.convert);
        let call: String = format!("if !unsafe {{ {taker}::<{old}, {new}>({:?}, {name}) }} {{\n        panic!(\"`{}` could not be converted\");\n    }}", root.name, root.name);
        functions.source(krate).calls.push(call);
    }
    Ok(())
}

fn old_module(copies: &[&str], source: &Source) -> String {
    let mut parts: Vec<String> = copies.iter().map(|copy| copy.to_string()).collect();
    parts.extend(source.functions.iter().cloned());
    if source.has_shared {
        parts.push(shared::HELPERS.to_string());
    }
    if !source.calls.is_empty() {
        parts.push(format!("pub fn rinko_convert() {{\n    {}\n}}\n", source.calls.join("\n    ")));
    }
    let text: String = parts.join("\n").lines().map(|line| if line.is_empty() { "\n".to_string() } else { format!("    {line}\n") }).collect();
    format!("\n#[allow(warnings)]\npub mod {OLD_MODULE} {{\n{text}}}\n")
}

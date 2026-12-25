//! How source names a type: as it is now, or as it was before the edit.

use std::collections::{BTreeMap, BTreeSet};

use base_db::Crate;
use hir::{HasVisibility, ModuleDef};
use hir_def::hir::generics::{GenericParams, TypeOrConstParamData};
use hir_def::signatures::TypeAliasSignature;
use hir_def::{AdtId, HasModule, ModuleDefId, ModuleId, TraitId};
use hir_ty::db::HirDatabase;
use hir_ty::next_solver::{BoundExistentialPredicates, FnHeader, GenericArgs, Region, RegionKind, TermKind, Ty, TyKind};
use rustc_abi::ExternAbi;
use rustc_ast_ir::Mutability;
use rustc_type_ir::ExistentialPredicate;
use rustc_type_ir::inherent::{IntoKind, Safety as _};
use syntax::AstNode;

use super::Edit;
use super::changed::Changed;

/// The module Rinko adds to a crate: the old types, and what converts them.
pub const OLD_MODULE: &str = crate::build::WRITTEN_MODULE;

/// The module that names what `OLD_MODULE` could not name otherwise.
const NAMES_MODULE: &str = "rinko_names";

/// Which side of the edit a type is of.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    Before,
    Now,
}

/// Names types in the source of a crate's `OLD_MODULE`.
pub struct Names<'a, 'db> {
    edit: &'a Edit<'a, 'db>,
    changed: &'a Changed<'a, 'db>,
    /// The old types that source has named so far, each with its copy's name.
    pub copies: Vec<(Ty<'db>, String)>,
    /// By module, as source names it: what its `NAMES_MODULE` gives away.
    pub given: BTreeMap<String, (ModuleId, BTreeSet<String>)>,
}

impl<'a, 'db> Names<'a, 'db> {
    pub fn new(edit: &'a Edit<'a, 'db>, changed: &'a Changed<'a, 'db>) -> Names<'a, 'db> {
        Names { edit, changed, copies: Vec::new(), given: BTreeMap::new() }
    }

    /// The type as source of `from` writes it. An error says what can't be
    /// named.
    pub fn text(&mut self, ty: Ty<'db>, side: Side, from: Crate) -> Result<String, String> {
        let world = self.edit.world;
        Ok(match ty.kind() {
            TyKind::Adt(adt, args) => self.adt(ty, adt.def_id(), args, side, from)?,
            TyKind::Array(item, count) => format!("[{}; {}]", self.text(item, side, from)?, world.usize_of(count).map_err(|why| why.what)?),
            TyKind::Slice(item) => format!("[{}]", self.text(item, side, from)?),
            TyKind::RawPtr(to, mutability) => format!("*{} {}", if mutability == Mutability::Mut { "mut" } else { "const" }, self.text(to, side, from)?),
            TyKind::Ref(region, to, mutability) => format!("&{} {}{}", lifetime(region), if mutability == Mutability::Mut { "mut " } else { "" }, self.text(to, side, from)?),
            TyKind::Tuple(items) => match items.as_slice() {
                [one] => format!("({},)", self.text(*one, side, from)?),
                items => format!("({})", self.texts(items, side, from)?),
            },
            TyKind::FnPtr(types, header) => {
                let types = types.skip_binder();
                format!("{}fn({}){}", before_fn(header), self.texts(types.inputs(), side, from)?, self.returns(types.output(), side, from)?)
            }
            TyKind::Dynamic(bounds, _) => format!("(dyn {})", self.bounds(bounds, side, from)?),
            TyKind::Bool | TyKind::Char | TyKind::Str | TyKind::Never | TyKind::Int(_) | TyKind::Uint(_) | TyKind::Float(_) => world.type_name(ty),
            _ => return Err(format!("source has no name for `{}`", self.changed.name(world, ty))),
        })
    }

    fn texts(&mut self, types: &[Ty<'db>], side: Side, from: Crate) -> Result<String, String> {
        let texts: Vec<String> = types.iter().map(|ty| self.text(*ty, side, from)).collect::<Result<_, String>>()?;
        Ok(texts.join(", "))
    }

    fn returns(&mut self, ty: Ty<'db>, side: Side, from: Crate) -> Result<String, String> {
        Ok(match ty.is_unit() {
            true => String::new(),
            false => format!(" -> {}", self.text(ty, side, from)?),
        })
    }

    fn adt(&mut self, ty: Ty<'db>, id: AdtId, args: GenericArgs<'db>, side: Side, from: Crate) -> Result<String, String> {
        let world = self.edit.world;
        if side == Side::Before && self.changed.has_copy(ty) {
            return self.copy(ty, from);
        }
        let path: String = match world.is_live_adt(ty) {
            true => self.live_path(id, from)?,
            false => self.compiled_path(id.into(), from)?,
        };
        Ok(format!("{path}{}", self.args(args, side, from)?))
    }

    fn args(&mut self, args: GenericArgs<'db>, side: Side, from: Crate) -> Result<String, String> {
        let mut texts: Vec<String> = Vec::new();
        for arg in args.as_slice() {
            texts.push(match (arg.region(), arg.ty(), arg.konst()) {
                (Some(region), ..) => lifetime(region).to_string(),
                (_, Some(ty), _) => self.text(ty, side, from)?,
                (_, _, Some(value)) => self.edit.world.usize_of(value).map_err(|why| why.what)?.to_string(),
                _ => continue,
            });
        }
        Ok(if texts.is_empty() { String::new() } else { format!("<{}>", texts.join(", ")) })
    }

    fn bounds(&mut self, bounds: BoundExistentialPredicates<'db>, side: Side, from: Crate) -> Result<String, String> {
        let db = self.edit.world.db;
        let lang = self.edit.world.lang_items();
        let mut main: Option<(TraitId, GenericArgs<'db>)> = None;
        let mut named: Vec<(String, Ty<'db>)> = Vec::new();
        let mut others: Vec<String> = Vec::new();
        for bound in bounds.as_slice() {
            match bound.skip_binder() {
                ExistentialPredicate::Trait(it) => main = Some((it.def_id.0, it.args)),
                ExistentialPredicate::Projection(it) => {
                    let hir_ty::next_solver::SolverDefId::TypeAliasId(id) = it.def_id.into() else { return Err("a `dyn` type with a constant".into()) };
                    let TermKind::Ty(ty) = it.term.kind() else { return Err("a `dyn` type with a constant".into()) };
                    named.push((TypeAliasSignature::of(db, id).name.as_str().to_string(), ty));
                }
                ExistentialPredicate::AutoTrait(id) => others.push(self.compiled_path(id.0.into(), from)?),
            }
        }
        let Some((id, args)) = main else { return Ok(others.join(" + ")) };
        let path: String = match self.edit.live.contains(&id.krate(db)) {
            true => self.live_item(ModuleDef::Trait(id.into()), id.module(db), from)?,
            false => self.compiled_path(id.into(), from)?,
        };
        let is_fn: bool = [lang.Fn, lang.FnMut, lang.FnOnce].contains(&Some(id));
        let inputs: Option<&[Ty<'db>]> = args.as_slice().first().and_then(|arg| arg.ty()).and_then(|ty| ty.as_tuple()).map(|items| items.as_slice());
        let text: String = match inputs.filter(|_| is_fn) {
            Some(inputs) => {
                let returns: String = named.first().map_or(Ok(String::new()), |(_, ty)| self.returns(*ty, side, from))?;
                format!("{path}({}){returns}", self.texts(inputs, side, from)?)
            }
            None => {
                let mut parts: Vec<String> = Vec::new();
                for arg in args.as_slice().iter().filter_map(|arg| arg.ty()) {
                    parts.push(self.text(arg, side, from)?);
                }
                for (name, ty) in named {
                    parts.push(format!("{name} = {}", self.text(ty, side, from)?));
                }
                if parts.is_empty() { path } else { format!("{path}<{}>", parts.join(", ")) }
            }
        };
        others.insert(0, text);
        Ok(others.join(" + "))
    }

    /// The copy of an old type. Whoever asks for one gets it written.
    fn copy(&mut self, ty: Ty<'db>, from: Crate) -> Result<String, String> {
        let definition = &self.changed.before(ty).ok_or("a type that is gone")?.definition;
        let name: String = match self.copies.iter().find(|(known, _)| *known == ty) {
            Some((_, name)) => name.clone(),
            None => {
                let name: String = format!("{}_{}", definition.name, self.copies.len());
                self.copies.push((ty, name.clone()));
                name
            }
        };
        self.in_old_module(&name, definition.krate, from)
    }

    /// Something in the `OLD_MODULE` of the crate `of`.
    pub fn in_old_module(&self, name: &str, of: Crate, from: Crate) -> Result<String, String> {
        Ok(match of == from {
            true => name.to_string(),
            false => format!("{}::{OLD_MODULE}::{name}", self.crate_path(of, from)?),
        })
    }

    pub fn crate_path(&self, of: Crate, from: Crate) -> Result<String, String> {
        if of == from {
            return Ok("crate".into());
        }
        let db = self.edit.world.db;
        let found = from.data(db).dependencies.iter().find(|one| one.crate_id == of);
        found.map(|one| format!("::{}", one.name)).ok_or_else(|| format!("`{}` does not use `{}` itself", self.edit.world.crate_name(from), self.edit.world.crate_name(of)))
    }

    /// A struct, a union or an enum of the project, without its arguments.
    pub fn live_path(&mut self, id: AdtId, from: Crate) -> Result<String, String> {
        self.live_item(ModuleDef::Adt(id.into()), id.module(self.edit.world.db), from)
    }

    fn live_item(&mut self, item: ModuleDef, module: ModuleId, from: Crate) -> Result<String, String> {
        let db = self.edit.world.db;
        let krate: Crate = module.krate(db);
        let edition = krate.data(db).edition;
        let name: String = item.name(db).ok_or("an item without a name")?.display_no_db(edition).to_string();
        let mut path: String = self.crate_path(krate, from)?;
        if module.block(db).is_some() {
            return Err(format!("`{name}` is declared inside of a function"));
        }
        // From the crate's root down to the item's module.
        let mut chain: Vec<hir::Module> = hir::Module::from(module).path_to_root(db);
        chain.reverse();
        let words: Vec<String> = chain.iter().skip(1).filter_map(|module| Some(module.name(db)?.display_no_db(edition).to_string())).collect();

        let viewer: ModuleId = hir::Crate::from(from).root_module(db).into();
        let is_seen = |visibility: hir::Visibility| visibility.is_visible_from(db, viewer);
        if chain.iter().skip(1).all(|module| is_seen(module.visibility(db))) && is_seen(item.visibility(db)) {
            path.extend(words.iter().map(|word| format!("::{word}")));
            return Ok(format!("{path}::{name}"));
        }
        // A module can give another name to what is private in it.
        let given: String = match item {
            ModuleDef::Adt(adt) => alias(db, adt.into(), &name),
            _ => format!("pub use super::{name};"),
        };
        let mut within: String = self.edit.world.crate_name(krate);
        for (at, module) in chain.iter().enumerate() {
            let line: String = match words.get(at) {
                Some(word) => format!("pub use super::{word}::{NAMES_MODULE} as {word};"),
                None => given.clone(),
            };
            self.given.entry(within.clone()).or_insert_with(|| ((*module).into(), BTreeSet::new())).1.insert(line);
            within.extend(words.get(at).map(|word| format!("::{word}")));
        }
        path = format!("{path}::{NAMES_MODULE}");
        path.extend(words.iter().map(|word| format!("::{word}")));
        Ok(format!("{path}::{name}"))
    }

    /// Something of a crate that rustc compiled, by a path that `from` can use.
    fn compiled_path(&self, item: ModuleDefId, from: Crate) -> Result<String, String> {
        let db = self.edit.world.db;
        let found: Option<String> = self.edit.paths.find(db, item, from);
        found.ok_or_else(|| format!("`{}` has no public name", ModuleDef::from(item).name(db).map(|name| name.as_str().to_string()).unwrap_or_default()))
    }
}

/// `pub type Grid<A0> = super::Grid<A0>;`
fn alias(db: &dyn HirDatabase, id: AdtId, name: &str) -> String {
    let params = GenericParams::of(db, id.into());
    let mut declared: Vec<String> = (0..params.len_lifetimes()).map(|at| format!("'a{at}")).collect();
    let mut used: Vec<String> = declared.clone();
    for (at, (_, param)) in params.iter_type_or_consts().enumerate() {
        let is_const: bool = matches!(param, TypeOrConstParamData::ConstParamData(_));
        declared.push(if is_const { format!("const A{at}: usize") } else { format!("A{at}") });
        used.push(format!("A{at}"));
    }
    let list = |params: Vec<String>| if params.is_empty() { String::new() } else { format!("<{}>", params.join(", ")) };
    format!("pub type {name}{} = super::{name}{};", list(declared), list(used))
}

/// `pub mod rinko_names { … }`, for the end of a module.
pub fn names_module(lines: &BTreeSet<String>) -> String {
    let lines: String = lines.iter().map(|line| format!("    {line}\n")).collect();
    format!("\n#[allow(warnings)]\npub mod {NAMES_MODULE} {{\n{lines}}}\n")
}

/// Of a type that a program holds from one moment to the next: whatever it
/// borrows is there for good. A function's own lifetimes have no name.
fn lifetime(region: Region<'_>) -> &'static str {
    match region.kind() {
        RegionKind::ReBound(..) => "'_",
        _ => "'static",
    }
}

fn before_fn(header: FnHeader) -> String {
    let safety: &str = if header.safety().is_safe() { "" } else { "unsafe " };
    match header.abi() {
        ExternAbi::Rust => safety.to_string(),
        abi => format!("{safety}extern {:?} ", abi.as_str()),
    }
}

/// Where a module's items end, in bytes. `None`: it is a function's block.
pub fn end_of(source: &hir::ModuleSource) -> Option<u32> {
    match source {
        hir::ModuleSource::SourceFile(file) => Some(file.syntax().text_range().end().into()),
        hir::ModuleSource::Module(module) => Some(module.item_list()?.r_curly_token()?.text_range().start().into()),
        hir::ModuleSource::BlockExpr(_) => None,
    }
}

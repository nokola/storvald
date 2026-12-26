//! Writes the name of a type and of the arguments between `<` and `>`.

use std::fmt::Write as _;

use hir_def::hir::generics::GenericParams;
use hir_def::signatures::{ConstSignature, TypeAliasSignature};
use hir_def::{AdtId, CallableDefId, GenericDefId, HasModule, TraitId};
use hir_ty::next_solver::{BoundExistentialPredicates, Const, ConstKind, GenericArg, GenericArgs, Region, RegionKind, TermId, TermKind, Ty, TyKind, ValTreeKind};
use rustc_ast_ir::Mutability;
use rustc_type_ir::inherent::{IntoKind, Safety as _};
use rustc_type_ir::{ExistentialPredicate, FloatTy, IntTy, UintTy};

use super::{What, World};

/// The spellings differ in what they leave out.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Spelling {
    /// As `rustc-demangle` writes rustc's symbols: no lifetimes, no type
    /// argument that is the default, a number for each closure.
    Symbol,
    /// As `Symbol`, and with nothing that rustc's symbols lack: two blocks of a
    /// function are the same (`compiled_statics` tells what is in them apart).
    Static,
    /// As `std::any::type_name` answers: without the numbers.
    TypeName,
    /// As `Symbol`, and with the lifetimes that make a type another one:
    /// `for<'a> fn(&'a u8)` is not `fn(&'static u8)`.
    Identity,
}

pub(super) struct Speller<'a, 'db> {
    pub(super) world: &'a World<'db>,
    pub(super) spelling: Spelling,
    pub(super) out: String,
}

impl<'a, 'db> Speller<'a, 'db> {
    pub fn new(world: &'a World<'db>, spelling: Spelling) -> Speller<'a, 'db> {
        Speller { world, spelling, out: String::new() }
    }

    pub fn is_type_name(&self) -> bool {
        self.spelling == Spelling::TypeName
    }

    pub fn text(&mut self, text: &str) {
        self.out.push_str(text);
    }

    pub fn ty(&mut self, ty: Ty<'db>) {
        match ty.kind() {
            TyKind::Bool => self.text("bool"),
            TyKind::Char => self.text("char"),
            TyKind::Str => self.text("str"),
            TyKind::Never => self.text("!"),
            TyKind::Int(it) => self.text(int_name(it)),
            TyKind::Uint(it) => self.text(uint_name(it)),
            TyKind::Float(it) => self.text(float_name(it)),
            TyKind::Adt(adt, args) => {
                self.adt(adt.def_id());
                self.args(args, 0, Some(adt.def_id().into()), false);
            }
            TyKind::Foreign(id) => {
                self.module(id.0.module(self.world.db));
                self.text("::");
                self.text(TypeAliasSignature::of(self.world.db, id.0).name.as_str());
            }
            TyKind::Array(of, count) => {
                self.text("[");
                self.ty(of);
                self.text("; ");
                self.constant(count);
                self.text("]");
            }
            TyKind::Slice(of) => {
                self.text("[");
                self.ty(of);
                self.text("]");
            }
            TyKind::RawPtr(to, mutability) => {
                self.text(if mutability == Mutability::Mut { "*mut " } else { "*const " });
                self.ty(to);
            }
            TyKind::Ref(region, to, mutability) => {
                self.text("&");
                if self.shows_lifetime(region) {
                    self.lifetime(region);
                    self.text(" ");
                }
                self.text(if mutability == Mutability::Mut { "mut " } else { "" });
                self.ty(to);
            }
            TyKind::Tuple(items) => {
                self.text("(");
                self.types(items.as_slice());
                self.text(if items.as_slice().len() == 1 { ",)" } else { ")" });
            }
            TyKind::FnPtr(types, header) => {
                self.text(if header.safety().is_safe() { "" } else { "unsafe " });
                let abi = header.abi();
                if abi != rustc_abi::ExternAbi::Rust {
                    _ = write!(self.out, "extern {:?} ", abi.as_str());
                }
                self.text("fn");
                let types = types.skip_binder();
                self.fn_types(types.inputs(), types.output(), header.c_variadic());
            }
            TyKind::FnDef(id, args) => {
                let what: What<'db> = match id.0 {
                    CallableDefId::FunctionId(id) => What::Function(id),
                    CallableDefId::StructId(id) => What::Constructor(id.into()),
                    CallableDefId::EnumVariantId(id) => What::Constructor(id.into()),
                };
                match what {
                    What::Function(id) => self.function(id, args),
                    What::Constructor(id) if self.is_type_name() => {
                        self.variant(id, args);
                        self.text("::{{constructor}}");
                    }
                    _ => self.text(&self.world.name(&super::Instance { what, args })),
                }
            }
            TyKind::Closure(id, args) => self.closure(id.0, args),
            TyKind::Coroutine(id, args) => self.future(id.0, args),
            TyKind::Dynamic(bounds, _) => self.dynamic(bounds),
            TyKind::Pat(of, range) => {
                self.text("(");
                self.ty(of);
                _ = write!(self.out, ") is {range:?}");
            }
            // `T` and `T::Key`.
            TyKind::Param(_) | TyKind::Alias(_) if self.spelling != Spelling::Identity => self.text("_"),
            // None of these is left once the type parameters are filled in.
            _ => _ = write!(self.out, "{ty:?}"),
        }
    }

    fn types(&mut self, types: &[Ty<'db>]) {
        for (index, one) in types.iter().enumerate() {
            self.text(if index > 0 { ", " } else { "" });
            self.ty(*one);
        }
    }

    /// `(u8, u8) -> u32`.
    fn fn_types(&mut self, takes: &[Ty<'db>], returns: Ty<'db>, is_variadic: bool) {
        self.text("(");
        self.types(takes);
        if is_variadic {
            self.text(if takes.is_empty() { "..." } else { ", ..." });
        }
        self.text(")");
        if !returns.is_unit() {
            self.text(" -> ");
            self.ty(returns);
        }
    }

    fn dynamic(&mut self, bounds: BoundExistentialPredicates<'db>) {
        self.text("dyn ");
        // The types it gives for associated ones, such as `Item = u8`.
        let mut given: Vec<(String, TermKind<'db>)> = Vec::new();
        let mut markers: Vec<TraitId> = Vec::new();
        for bound in bounds.as_slice() {
            match bound.skip_binder() {
                ExistentialPredicate::Projection(it) => given.push((self.name_of_associated(it.def_id.0), it.term.kind())),
                ExistentialPredicate::AutoTrait(id) => markers.push(id.0),
                ExistentialPredicate::Trait(_) => {}
            }
        }
        given.sort_by(|a, b| a.0.cmp(&b.0));
        let main = bounds.as_slice().iter().find_map(|bound| match bound.skip_binder() {
            ExistentialPredicate::Trait(it) => Some((it.def_id.0, it.args)),
            _ => None,
        });
        if let Some((of, args)) = main {
            self.trait_(of);
            match (args.as_slice().first().and_then(|arg| arg.ty()).map(|ty| ty.kind()), given.as_slice()) {
                (Some(TyKind::Tuple(takes)), [(_, TermKind::Ty(returns))]) if self.is_type_name() && self.is_fn_trait(of) => self.fn_types(takes.as_slice(), *returns, false),
                _ => self.dynamic_args(of, args, &given),
            }
        }
        for (index, marker) in markers.into_iter().enumerate() {
            self.text(if index > 0 || main.is_some() { " + " } else { "" });
            self.trait_(marker);
        }
    }

    /// `<u32, Item = u8>`.
    fn dynamic_args(&mut self, of: TraitId, args: GenericArgs<'db>, given: &[(String, TermKind<'db>)]) {
        // `Self`, which a `dyn` type does not have, comes first.
        let unit: Ty<'db> = self.world.interner().default_types().types.unit;
        let all: GenericArgs<'db> = GenericArgs::new_from_iter(std::iter::once(unit.into()).chain(args.as_slice().iter().copied()));
        let before: usize = self.out.len();
        self.args(all, 1, Some(of.into()), false);
        if given.is_empty() {
            return;
        }
        let has_args: bool = self.out.len() > before;
        if has_args {
            self.out.pop();
        }
        self.text(if has_args { ", " } else { "<" });
        for (index, (name, value)) in given.iter().enumerate() {
            self.text(if index > 0 { ", " } else { "" });
            self.text(name);
            self.text(" = ");
            match value {
                TermKind::Ty(ty) => self.ty(*ty),
                TermKind::Const(value) => self.constant(*value),
            }
        }
        self.text(">");
    }

    fn name_of_associated(&self, id: TermId) -> String {
        match id {
            TermId::TypeAliasId(id) => TypeAliasSignature::of(self.world.db, id).name.as_str().to_string(),
            TermId::ConstId(id) => ConstSignature::of(self.world.db, id).name.as_ref().map_or_else(String::new, |name| name.as_str().to_string()),
        }
    }

    fn is_fn_trait(&self, of: TraitId) -> bool {
        let lang = self.world.lang_items();
        [lang.Fn, lang.FnMut, lang.FnOnce].contains(&Some(of))
    }

    /// Whether the lifetime is one that a `for<'a>` around it names.
    fn shows_lifetime(&self, region: Region<'db>) -> bool {
        !matches!(self.spelling, Spelling::Symbol | Spelling::Static) && matches!(region.kind(), RegionKind::ReBound(..))
    }

    fn lifetime(&mut self, region: Region<'db>) {
        match region.kind() {
            RegionKind::ReBound(depth, bound) if self.spelling == Spelling::Identity => _ = write!(self.out, "'{depth:?}.{}", bound.var.as_u32()),
            _ => self.text("'_"),
        }
    }

    pub fn constant(&mut self, value: Const<'db>) {
        if matches!(value.kind(), ConstKind::Param(_)) && self.spelling != Spelling::Identity {
            return self.text("_");
        }
        let ConstKind::Value(value) = value.kind() else { return self.text(&format!("{value:?}")) };
        let ValTreeKind::Leaf(number) = value.value.inner() else { return self.text(&format!("{:?}", value.value)) };
        let bits: u128 = number.to_bits_unchecked();
        match value.ty.kind() {
            TyKind::Bool => self.text(if bits != 0 { "true" } else { "false" }),
            TyKind::Char => _ = write!(self.out, "{:?}", char::from_u32(bits as u32).unwrap_or_default()),
            TyKind::Int(_) => _ = write!(self.out, "{}", number.size().sign_extend(bits)),
            _ => _ = write!(self.out, "{bits}"),
        }
    }

    /// `<A, B>`, or `::<A, B>` after a function's name in a symbol, of the
    /// arguments from `from` on. `of`: whose arguments these are, when some
    /// may be the default.
    pub fn args(&mut self, args: GenericArgs<'db>, from: usize, of: Option<GenericDefId>, is_after_function: bool) {
        let all: &[GenericArg<'db>] = args.as_slice();
        let end: usize = of.filter(|_| self.spelling != Spelling::Identity).map_or(all.len(), |of| self.count_without_defaults(of, args));
        let is_shown = |arg: &GenericArg<'db>| self.is_type_name() || arg.region().is_none_or(|region| self.shows_lifetime(region));
        let shown: Vec<GenericArg<'db>> = all.get(from..end).unwrap_or_default().iter().copied().filter(is_shown).collect();
        for (index, arg) in shown.iter().enumerate() {
            self.text(match index {
                0 if is_after_function && !self.is_type_name() => "::<",
                0 => "<",
                _ => ", ",
            });
            match (arg.ty(), arg.konst(), arg.region()) {
                (Some(ty), _, _) => self.ty(ty),
                (_, Some(value), _) => self.constant(value),
                (_, _, Some(region)) => self.lifetime(region),
                _ => {}
            }
        }
        self.text(if shown.is_empty() { "" } else { ">" });
    }

    /// How many arguments there are before the last ones that are the default.
    fn count_without_defaults(&self, of: GenericDefId, args: GenericArgs<'db>) -> usize {
        let defaults = self.world.db.generic_defaults(of);
        let all: &[GenericArg<'db>] = args.as_slice();
        let is_default = |index: usize| {
            let default = defaults.get(index).map(|default| self.world.fill(default.skip_binder(), args).unwrap_or_else(|_| default.instantiate(self.world.interner(), args).skip_norm_wip()));
            default.is_some_and(|default| default == all[index])
        };
        (0..all.len()).rev().find(|index| !is_default(*index)).map_or(0, |last| last + 1)
    }

    /// How many arguments an item takes from what it is in.
    pub fn count_of(&self, id: GenericDefId) -> usize {
        GenericParams::of(self.world.db, id).len()
    }

    pub fn adt(&mut self, id: AdtId) {
        self.module(self.world.module_of_adt(id));
        self.text("::");
        self.text(self.world.short_name_of_adt(id));
    }
}

fn int_name(it: IntTy) -> &'static str {
    match it {
        IntTy::Isize => "isize",
        IntTy::I8 => "i8",
        IntTy::I16 => "i16",
        IntTy::I32 => "i32",
        IntTy::I64 => "i64",
        IntTy::I128 => "i128",
    }
}

fn uint_name(it: UintTy) -> &'static str {
    match it {
        UintTy::Usize => "usize",
        UintTy::U8 => "u8",
        UintTy::U16 => "u16",
        UintTy::U32 => "u32",
        UintTy::U64 => "u64",
        UintTy::U128 => "u128",
    }
}

fn float_name(it: FloatTy) -> &'static str {
    match it {
        FloatTy::F16 => "f16",
        FloatTy::F32 => "f32",
        FloatTy::F64 => "f64",
        FloatTy::F128 => "f128",
    }
}

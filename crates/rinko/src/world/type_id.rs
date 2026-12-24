//! `TypeId`s as rustc makes them.
//!
//! Needed so that live and compiled code agree on them: the text of a panic
//! comes out of compiled `std` as a `Box<dyn Any>`, and live code asks whether
//! it is a `&str`. rustc's number is a hash of all it knows about the type:
//! for a struct of its path, its fields and their visibility. This is the same
//! hash of the same facts.
//!
//! WARNING: goes by rustc 1.100 and 1.101. Another version may put in other
//! facts, and then the two sides differ again. `tests/same_as_rustc/programs/type_ids.rs`
//! compares them.
//!
//! Follows `impls_ty.rs`, `adt.rs` and `util.rs` of rustc_middle, `ty_kind.rs`
//! of rustc_type_ir and `definitions.rs` of rustc_hir_id (MIT or Apache-2.0).

use std::hash::{Hash, Hasher};

use base_db::Crate;
use hir_def::attrs::AttrFlags;
use hir_def::item_tree::FieldsShape;
use hir_def::signatures::StructSignature;
use hir_def::visibility::Visibility;
use hir_def::{AdtId, EnumVariantId, HasModule, Lookup, ModuleIdLt, VariantId};
use hir_ty::next_solver::{Const, ConstKind, GenericArg, Ty, TyKind, ValTreeKind};
use rustc_abi::{IntegerType, ReprFlags, ReprOptions};
use rustc_ast_ir::Mutability;
use rustc_stable_hash::{FromStableHash, SipHasher128Hash, StableSipHasher128};
use rustc_type_ir::inherent::IntoKind;
use rustc_type_ir::{FloatTy, IntTy, UintTy};

use super::World;

/// 128 bits of hash, or the number of an item: its crate's, then its own.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Print(u64, u64);

impl FromStableHash for Print {
    type Hash = SipHasher128Hash;

    fn from(SipHasher128Hash([first, second]): SipHasher128Hash) -> Print {
        Print(first, second)
    }
}

impl Hash for Print {
    fn hash<H: Hasher>(&self, to: &mut H) {
        to.write_u64(self.0);
        to.write_u64(self.1);
    }
}

/// What an item is under in its parent, as `DefPathData` counts it.
#[derive(Clone, Copy)]
enum Under<'a> {
    Type(&'a str),
    Value(&'a str),
    Constructor,
    Constant,
}

impl<'db> World<'db> {
    /// rustc's number for a type of compiled crates alone. `None`: Rinko does
    /// not know how rustc makes it, and any number of its own will do.
    pub fn compiled_type_id(&self, ty: Ty<'db>) -> Option<u128> {
        let mut hasher = StableSipHasher128::new();
        self.hash_type(ty, &mut hasher)?;
        let Print(first, second) = hasher.finish();
        Some(u128::from(first) | u128::from(second) << 64)
    }

    fn hash_type(&self, ty: Ty<'db>, to: &mut StableSipHasher128) -> Option<()> {
        match ty.kind() {
            TyKind::Bool => to.write_isize(0),
            TyKind::Char => to.write_isize(1),
            TyKind::Int(size) => {
                to.write_isize(2);
                to.write_isize(match size {
                    IntTy::Isize => 0,
                    IntTy::I8 => 1,
                    IntTy::I16 => 2,
                    IntTy::I32 => 3,
                    IntTy::I64 => 4,
                    IntTy::I128 => 5,
                });
            }
            TyKind::Uint(size) => {
                to.write_isize(3);
                to.write_isize(match size {
                    UintTy::Usize => 0,
                    UintTy::U8 => 1,
                    UintTy::U16 => 2,
                    UintTy::U32 => 3,
                    UintTy::U64 => 4,
                    UintTy::U128 => 5,
                });
            }
            TyKind::Float(size) => {
                to.write_isize(4);
                to.write_isize(match size {
                    FloatTy::F16 => 0,
                    FloatTy::F32 => 1,
                    FloatTy::F64 => 2,
                    FloatTy::F128 => 3,
                });
            }
            TyKind::Adt(adt, args) => {
                to.write_isize(5);
                self.print_of_adt(adt.def_id())?.hash(to);
                self.list(args.as_slice(), Self::hash_arg)?.hash(to);
            }
            TyKind::Str => to.write_isize(7),
            TyKind::Array(item, count) => {
                to.write_isize(8);
                self.hash_type(item, to)?;
                self.hash_const(count, to)?;
            }
            TyKind::Slice(item) => {
                to.write_isize(10);
                self.hash_type(item, to)?;
            }
            TyKind::RawPtr(target, mutability) => {
                to.write_isize(11);
                self.hash_type(target, to)?;
                to.write_isize(isize::from(mutability == Mutability::Mut));
            }
            TyKind::Ref(_, target, mutability) => {
                to.write_isize(12);
                to.write_isize(self.erased());
                self.hash_type(target, to)?;
                to.write_isize(isize::from(mutability == Mutability::Mut));
            }
            TyKind::Never => to.write_isize(21),
            TyKind::Tuple(items) => {
                to.write_isize(22);
                self.list(items.as_slice(), Self::hash_type)?.hash(to);
            }
            _ => return None,
        }
        Some(())
    }

    fn hash_arg(&self, arg: GenericArg<'db>, to: &mut StableSipHasher128) -> Option<()> {
        match (arg.ty(), arg.konst()) {
            (Some(ty), _) => {
                to.write_isize(1);
                self.hash_type(ty, to)
            }
            (_, Some(value)) => {
                to.write_isize(2);
                self.hash_const(value, to)
            }
            _ => {
                to.write_isize(0);
                to.write_isize(self.erased());
                Some(())
            }
        }
    }

    fn hash_const(&self, value: Const<'db>, to: &mut StableSipHasher128) -> Option<()> {
        let ConstKind::Value(value) = value.kind() else { return None };
        let ValTreeKind::Leaf(number) = value.value.inner() else { return None };
        to.write_isize(5);
        self.hash_type(value.ty, to)?;
        to.write_isize(0);
        to.write_u128(number.to_bits_unchecked());
        to.write_u8(number.size().bytes() as u8);
        Some(())
    }

    /// The hash of a list, which rustc keeps apart and hashes again.
    fn list<T: Copy>(&self, items: &[T], hash: impl Fn(&Self, T, &mut StableSipHasher128) -> Option<()>) -> Option<Print> {
        let mut hasher = StableSipHasher128::new();
        hasher.write_usize(items.len());
        for item in items {
            hash(self, *item, &mut hasher)?;
        }
        Some(hasher.finish())
    }

    /// Of all that rustc knows about a struct, an enum or a union.
    fn print_of_adt(&self, id: AdtId) -> Option<Print> {
        let own: Print = self.path_of_adt(id)?;
        let mut hasher = StableSipHasher128::new();
        let to = &mut hasher;
        own.hash(to);
        let flags: AttrFlags = AttrFlags::query(self.db, id.into());
        let is_open: bool = flags.contains(AttrFlags::NON_EXHAUSTIVE);
        match id {
            AdtId::StructId(it) => {
                to.write_usize(1);
                let kind: Constructor = constructor_of(StructSignature::of(self.db, it).shape);
                self.hash_variant(it.into(), own, Variant { constructor: kind, name: self.short_name_of_adt(id), number: Number::After(0), is_open }, to)?;
            }
            AdtId::UnionId(it) => {
                to.write_usize(1);
                self.hash_variant(it.into(), own, Variant { constructor: Constructor::None, name: self.short_name_of_adt(id), number: Number::After(0), is_open: false }, to)?;
            }
            AdtId::EnumId(it) => {
                let variants = &it.enum_variants(self.db).variants;
                to.write_usize(variants.len());
                let mut after: u32 = 0;
                for (name, (variant, shape)) in variants.iter() {
                    let path: Print = child(own, Under::Type(name.as_str()));
                    let number: Number = match self.has_own_number(*variant) {
                        true => Number::Written,
                        false => Number::After(after),
                    };
                    after = if matches!(number, Number::Written) { 1 } else { after + 1 };
                    let is_open: bool = AttrFlags::query(self.db, (*variant).into()).contains(AttrFlags::NON_EXHAUSTIVE);
                    self.hash_variant((*variant).into(), path, Variant { constructor: constructor_of(*shape), name: name.as_str(), number, is_open }, to)?;
                }
            }
        }
        to.write_u16(self.flags_of(id, flags));
        let mut repr: ReprOptions = AttrFlags::repr(self.db, id).unwrap_or_default();
        // rustc keeps the pointer in front.
        repr.flags.set(ReprFlags::IS_LINEAR, self.lang_items().OwnedBox.is_some_and(|owned| id == owned.into()));
        hash_repr(&repr, own, to);
        Some(hasher.finish())
    }

    fn hash_variant(&self, id: VariantId, path: Print, variant: Variant<'_>, to: &mut StableSipHasher128) -> Option<()> {
        let Variant { constructor, name, number, is_open } = variant;
        path.hash(to);
        match constructor {
            Constructor::None => to.write_u8(0),
            kind => {
                to.write_u8(1);
                to.write_isize(isize::from(matches!(kind, Constructor::Constant)));
                child(path, Under::Constructor).hash(to);
            }
        }
        hash_text(name, to);
        match number {
            Number::Written => {
                to.write_isize(0);
                child(path, Under::Constant).hash(to);
            }
            Number::After(count) => {
                to.write_isize(1);
                to.write_u32(count);
            }
        }
        let fields = id.fields(self.db).fields();
        let seen_by = hir_def::signatures::VariantFields::field_visibilities(self.db, id);
        to.write_usize(fields.len());
        for (field, data) in fields.iter() {
            child(path, Under::Value(data.name.as_str())).hash(to);
            hash_text(data.name.as_str(), to);
            self.hash_visibility(match id {
                VariantId::EnumVariantId(id) => self.visibility_of_enum(id)?,
                _ => seen_by[field],
            }, to)?;
            // No restriction on who may change it.
            to.write_isize(0);
            to.write_isize(isize::from(!data.is_unsafe));
            // No value it starts with.
            to.write_u8(0);
        }
        // No mistake in it.
        to.write_u8(0);
        to.write_u8(u8::from(is_open));
        Some(())
    }

    fn hash_visibility(&self, visibility: Visibility, to: &mut StableSipHasher128) -> Option<()> {
        let within: Print = match visibility {
            Visibility::Public => {
                to.write_isize(0);
                return Some(());
            }
            Visibility::PubCrate(krate) => self.path_of_crate(krate)?,
            Visibility::Module(module, _) => self.path_of_module(module)?,
        };
        to.write_isize(1);
        within.hash(to);
        Some(())
    }

    /// An enum's fields are seen where the enum is.
    fn visibility_of_enum(&self, id: EnumVariantId) -> Option<Visibility> {
        let of = id.lookup(self.db).parent;
        let module = of.module(self.db);
        let name = &hir_def::signatures::EnumSignature::of(self.db, of).name;
        module.def_map(self.db)[module].scope.get(name).types.map(|found| found.vis)
    }

    fn has_own_number(&self, id: EnumVariantId) -> bool {
        use hir_def::src::HasSource as _;
        id.lookup(self.db).source(self.db).value.const_arg().is_some()
    }

    /// `AdtFlags`.
    fn flags_of(&self, id: AdtId, attributes: AttrFlags) -> u16 {
        let is_open: bool = attributes.contains(AttrFlags::NON_EXHAUSTIVE);
        let mut flags: u16 = match id {
            AdtId::EnumId(_) => 1 | u16::from(is_open) << 8,
            AdtId::UnionId(_) => 1 << 1,
            AdtId::StructId(id) => 1 << 2 | u16::from(!matches!(constructor_of(StructSignature::of(self.db, id).shape), Constructor::None)) << 3,
        };
        flags |= u16::from(attributes.contains(AttrFlags::FUNDAMENTAL)) << 5;
        flags | match self.adt_name(id).as_str() {
            "core::marker::PhantomData" => 1 << 4,
            "alloc::boxed::Box" => 1 << 6,
            "core::mem::manually_drop::ManuallyDrop" => 1 << 7,
            "core::cell::UnsafeCell" => 1 << 9,
            "core::pin::unsafe_pinned::UnsafePinned" => 1 << 10,
            "core::pin::Pin" => 1 << 11,
            "core::field::FieldRepresentingType" => 1 << 13,
            "core::mem::maybe_dangling::MaybeDangling" => 1 << 14,
            _ => 0,
        }
    }

    // ---- the numbers of items, `DefPathHash`

    fn path_of_adt(&self, id: AdtId) -> Option<Print> {
        Some(child(self.path_of_module(self.module_of_adt(id))?, Under::Type(self.short_name_of_adt(id))))
    }

    /// `None` for a block with items of its own.
    fn path_of_module(&self, module: ModuleIdLt<'db>) -> Option<Print> {
        match (module.containing_module(self.db), module.name(self.db), module.block(self.db)) {
            (Some(parent), Some(name), None) => Some(child(self.path_of_module(parent)?, Under::Type(name.as_str()))),
            (None, _, None) => self.path_of_crate(module.krate(self.db)),
            _ => None,
        }
    }

    fn path_of_crate(&self, krate: Crate) -> Option<Print> {
        if self.is_live(krate) {
            return None;
        }
        let number: u64 = self.compiled.crate_number(&self.crate_name(krate))?;
        Some(Print(number, number))
    }

    /// `RegionKind::ReErased`. Until Rust 1.100 its place in the enum, since
    /// then its place in a list for the hash alone.
    fn erased(&self) -> isize {
        let rust = self.krate.workspace_data(self.db).toolchain.as_ref();
        if rust.is_some_and(|rust| (rust.major, rust.minor) < (1, 101)) { 6 } else { 0 }
    }
}

/// How a variant is made, where that is by its name alone.
#[derive(Clone, Copy)]
enum Constructor {
    None,
    Function,
    Constant,
}

fn constructor_of(shape: FieldsShape) -> Constructor {
    match shape {
        FieldsShape::Record => Constructor::None,
        FieldsShape::Tuple => Constructor::Function,
        FieldsShape::Unit => Constructor::Constant,
    }
}

/// What rustc's `VariantDef` says of a variant, or of a struct as its own only
/// one.
struct Variant<'a> {
    constructor: Constructor,
    name: &'a str,
    number: Number,
    /// `#[non_exhaustive]`
    is_open: bool,
}

/// A variant's number: written in the source, or this many after the last one
/// that is.
#[derive(Clone, Copy)]
enum Number {
    Written,
    After(u32),
}

fn child(parent: Print, under: Under<'_>) -> Print {
    let mut hasher = StableSipHasher128::new();
    hasher.write_u64(parent.1);
    let (kind, name): (isize, Option<&str>) = match under {
        Under::Type(name) => (5, Some(name)),
        Under::Value(name) => (6, Some(name)),
        Under::Constructor => (11, None),
        Under::Constant => (12, None),
    };
    hasher.write_isize(kind);
    if let Some(name) = name {
        name.hash(&mut hasher);
    }
    // How many of the same name were there before.
    hasher.write_u32(0);
    let Print(own, _) = hasher.finish();
    Print(parent.0, own)
}

fn hash_text(text: &str, to: &mut StableSipHasher128) {
    to.write_usize(text.len());
    to.write(text.as_bytes());
}

/// `ReprOptions`.
fn hash_repr(repr: &ReprOptions, own: Print, to: &mut StableSipHasher128) {
    match repr.int {
        None => to.write_u8(0),
        Some(int) => {
            to.write_u8(1);
            match int {
                IntegerType::Pointer(_) => to.write_isize(0),
                IntegerType::Fixed(size, _) => {
                    to.write_isize(1);
                    to.write_isize(size as isize);
                }
            }
            to.write_u8(u8::from(int.is_signed()));
        }
    }
    for align in [repr.align, repr.pack] {
        match align {
            None => to.write_u8(0),
            Some(align) => {
                to.write_u8(1);
                to.write_u8(align.bytes().trailing_zeros() as u8);
            }
        }
    }
    to.write_u8(repr.flags.bits());
    // Not a scalable vector.
    to.write_u8(0);
    // Where a shuffle of the fields would start.
    to.write_u64(own.0.wrapping_mul(3).wrapping_add(own.1));
}

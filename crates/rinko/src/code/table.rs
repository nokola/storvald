//! `dyn` values: their tables, how a plain pointer gets one, and how large the
//! value behind it is.
//!
//! Follows `unsize.rs` and `vtable.rs` of rustc_codegen_cranelift (MIT or
//! Apache-2.0).

use cranelift_codegen::ir::condcodes::IntCC;
use cranelift_codegen::ir::{InstBuilder, Value};
use hir_def::HasModule;
use hir_def::attrs::AttrFlags;
use hir_ty::next_solver::{TraitRef, Ty, TyKind};
use rinko_player::message::{self, Data, DataKind, Link, LinkKind};
use rinko_player::name::Name;
use rustc_ast_ir::Mutability;
use rustc_type_ir::inherent::{IntoKind, Ty as _};

use super::held::Held;
use super::maker::{Done, Maker};
use super::shape::Shape;
use super::Boxed;
use crate::world::{Instance, Resolved, TableEntry, TypeLayout, What};

/// Where in each table the value's size and alignment are.
pub(crate) const SIZE_ENTRY: usize = 1;
pub(crate) const ALIGN_ENTRY: usize = 2;

impl<'db> Maker<'_, 'db> {
    /// The table of `ty` as `dyn Trait`. `of`: the trait, `None` for a `dyn
    /// Send`.
    fn table_address(&mut self, ty: Ty<'db>, of: Option<TraitRef<'db>>) -> Done<Value> {
        let name: Name = self.table(ty, of)?;
        Ok(self.address_of_name(message::Target::Data(name)))
    }

    /// The table's name. The first code that uses it brings it along.
    fn table(&mut self, ty: Ty<'db>, of: Option<TraitRef<'db>>) -> Done<Name> {
        let of: Option<TraitRef<'db>> = of.map(|of| of.with_replaced_self_ty(self.world.interner(), ty));
        let name: String = match of {
            Some(of) => format!("table of `{}` as {}", self.world.type_name(ty), self.world.trait_ref_name(of)),
            None => format!("table of `{}`", self.world.type_name(ty)),
        };
        let name: Name = name.into();
        if !self.links.is_new_data(name) {
            return Ok(name);
        }
        let layout: TypeLayout<'db> = self.world.layout(ty)?;
        let entries: Vec<TableEntry<'db>> = self.world.table(ty, of).map_err(|why| self.at_span(why))?;
        let word: usize = self.target.pointer.bytes() as usize;
        let mut bytes: Vec<u8> = Vec::with_capacity(entries.len() * word);
        let mut links: Vec<Link> = Vec::new();
        for entry in entries {
            let at: u32 = bytes.len() as u32;
            let mut number: u64 = 0;
            let to: Option<message::Target> = match entry {
                TableEntry::Drop => match self.world.drop_of(ty) {
                    Resolved::Nothing => None,
                    drop => Some(self.callable(&drop)?),
                },
                TableEntry::Size => {
                    number = layout.size_bytes();
                    None
                }
                TableEntry::Align => {
                    number = layout.align_bytes();
                    None
                }
                TableEntry::Function(function) => Some(self.callable(&function)?),
                TableEntry::Empty => None,
                TableEntry::Super(of) => Some(message::Target::Data(self.table(ty, Some(of))?)),
            };
            bytes.extend(&number.to_le_bytes()[..word]);
            links.extend(to.map(|to| Link { at, kind: LinkKind::Absolute64, to, add: 0 }));
        }
        self.links.data.push(Data { name, kind: DataKind::Table, bytes: bytes.into(), align: word as u32, links, init: None });
        Ok(name)
    }

    // ---- a pointer that gets a length or a table

    /// `&[T; 3]` as `&[T]`, `Box<Circle>` as `Box<dyn Shape>`.
    pub fn unsized_pointer(&mut self, from: &Held<'db>, to: TypeLayout<'db>) -> Done<Held<'db>> {
        if from.of.ty == to.ty {
            return Ok(from.clone());
        }
        let (Some(from_behind), Some(to_behind)) = (self.behind_type(from.of.ty)?, self.behind_type(to.ty)?) else {
            return Err(self.refuse(format!("`{}` as `{}`", self.world.type_name(from.of.ty), self.world.type_name(to.ty))));
        };
        if self.shape(&to) == Shape::Memory || self.shape(&from.of) == Shape::Memory {
            return self.unsized_field(from, to);
        }
        let (address, before): (Value, Option<Value>) = match self.shape(&from.of) {
            Shape::Two(..) => {
                let (address, extra): (Value, Value) = self.two(from)?;
                (address, Some(extra))
            }
            _ => (self.one(from)?, None),
        };
        let extra: Value = self.extra_of(from_behind, to_behind, before)?;
        if before.is_none() && matches!(from.of.ty.kind(), TyKind::Adt(..)) {
            self.note_boxed(from_behind, to_behind)?;
        }
        Ok(Held::two(address, extra, to))
    }

    /// Remembers a value that nothing but its table knows the type of.
    fn note_boxed(&mut self, from: Ty<'db>, to: Ty<'db>) -> Done<()> {
        let (ty, to): (Ty<'db>, Ty<'db>) = self.different_ends(from, to)?;
        if matches!(to.kind(), TyKind::Dynamic(..)) {
            let of = self.world.principal(to).map(|of| (of.def_id.0.krate(self.world.db), self.world.trait_name(of.def_id.0)));
            let boxed = Boxed { ty, of, by: self.world.crate_of(self.written_in(self.span)) };
            if !self.links.boxed.contains(&boxed) {
                self.links.boxed.push(boxed);
            }
        }
        Ok(())
    }

    /// What a pointer, or a struct around one (`Rc`), points at.
    fn behind_type(&self, ty: Ty<'db>) -> Done<Option<Ty<'db>>> {
        if let Some(to) = ty.builtin_deref(true) {
            return Ok(Some(to));
        }
        match ty.kind() {
            // `NonNull` has a pointer that is never 0.
            TyKind::Pat(inner, _) => return self.behind_type(inner),
            TyKind::Adt(adt, _) if adt.is_struct() => {}
            _ => return Ok(None),
        }
        let of: TypeLayout<'db> = self.world.layout(ty)?;
        for field in 0..of.layout.fields.count() as u32 {
            let part: TypeLayout<'db> = self.world.field(&of, None, field)?;
            if !part.has_no_bytes()
                && let Some(to) = self.behind_type(part.ty)?
            {
                return Ok(Some(to));
            }
        }
        Ok(None)
    }

    /// A struct with more than the pointer, such as a `Box` with an allocator
    /// of its own: field by field.
    fn unsized_field(&mut self, from: &Held<'db>, to: TypeLayout<'db>) -> Done<Held<'db>> {
        let space = self.stack_space(to.size_bytes(), to.align_bytes())?;
        for field in 0..to.layout.fields.count() as u32 {
            let part: TypeLayout<'db> = self.world.field(&to, None, field)?;
            if part.has_no_bytes() {
                continue;
            }
            let held: Held<'db> = self.field(from, field)?;
            let held: Held<'db> = self.unsized_pointer(&held, part)?;
            let at = space.plus(self, to.field_offset_bytes(field));
            self.write(at, &held)?;
        }
        Ok(self.in_registers(Held::at(space, to)))
    }

    fn extra_of(&mut self, from: Ty<'db>, to: Ty<'db>, before: Option<Value>) -> Done<Value> {
        let (from, to): (Ty<'db>, Ty<'db>) = self.different_ends(from, to)?;
        match (from.kind(), to.kind()) {
            (TyKind::Array(_, count), TyKind::Slice(_)) => {
                let count: u64 = self.world.usize_of(count).map_err(|why| self.at_span(why))?;
                Ok(self.usize(count))
            }
            (TyKind::Dynamic(..), TyKind::Dynamic(..)) => {
                let table: Value = before.ok_or_else(|| self.refuse("a `dyn` value without a table"))?;
                let Some(wanted) = self.world.principal(to) else { return Ok(table) };
                Ok(match self.world.super_table_index(from, wanted)? {
                    Some(index) => self.table_entry(table, index),
                    None => table,
                })
            }
            (_, TyKind::Dynamic(..)) => self.table_address(from, self.world.principal(to)),
            _ => match before {
                // Two names of one type.
                Some(extra) => Ok(extra),
                None => Err(self.refuse(format!("a `{}` behind a pointer as `{}`", self.world.type_name(from), self.world.type_name(to)))),
            },
        }
    }

    /// The last fields of the last fields, down to where the two types differ:
    /// `RcInner<Circle>` and `RcInner<dyn Shape>` end in `Circle` and `dyn
    /// Shape`.
    fn different_ends(&self, mut from: Ty<'db>, mut to: Ty<'db>) -> Done<(Ty<'db>, Ty<'db>)> {
        loop {
            match (from.kind(), to.kind()) {
                (TyKind::Adt(one, _), TyKind::Adt(other, _)) if one == other && one.is_struct() && from != to => {
                    let count: u32 = self.world.layout(to)?.layout.fields.count() as u32;
                    if count == 0 {
                        return Ok((from, to));
                    }
                    from = self.world.field_type(from, None, count - 1)?;
                    to = self.world.field_type(to, None, count - 1)?;
                }
                (TyKind::Tuple(one), TyKind::Tuple(other)) if one.as_slice().len() == other.as_slice().len() => match (one.as_slice().last(), other.as_slice().last()) {
                    (Some(one), Some(other)) => (from, to) = (*one, *other),
                    _ => return Ok((from, to)),
                },
                _ => return Ok((from, to)),
            }
        }
    }

    // ---- sizes that are only known while the program runs

    /// The size and alignment in bytes. `extra`: the length or the table of a
    /// value without a fixed size.
    pub fn size_and_align(&mut self, of: &TypeLayout<'db>, extra: Option<Value>) -> Done<(Value, Value)> {
        if of.is_sized() {
            return Ok((self.usize(of.size_bytes()), self.usize(of.align_bytes())));
        }
        let none = |make: &Self| make.refuse_type("the size of a value without a fixed one", of);
        match of.ty.kind() {
            TyKind::Dynamic(..) => {
                let table: Value = extra.ok_or_else(|| none(self))?;
                Ok((self.table_entry(table, SIZE_ENTRY), self.table_entry(table, ALIGN_ENTRY)))
            }
            TyKind::Slice(_) | TyKind::Str => {
                let item: TypeLayout<'db> = self.world.field(of, None, 0)?;
                let count: Value = extra.ok_or_else(|| none(self))?;
                Ok((self.times(count, item.size_bytes()), self.usize(item.align_bytes())))
            }
            TyKind::Adt(..) | TyKind::Tuple(_) => {
                let last: u32 = of.layout.fields.count() as u32 - 1;
                let part: TypeLayout<'db> = self.world.field(of, None, last)?;
                let (part_size, part_align): (Value, Value) = self.size_and_align(&part, extra)?;
                let part_align: Value = self.packed(part_align, of.ty);
                let fixed_align: Value = self.usize(of.align_bytes());
                let is_larger: Value = self.bcx.ins().icmp(IntCC::UnsignedGreaterThan, fixed_align, part_align);
                let align: Value = self.bcx.ins().select(is_larger, fixed_align, part_align);
                // The last part starts at a multiple of its own alignment, and
                // the whole ends at one of the larger alignment. One rounding
                // does for both: the last part's size is a multiple too.
                let size: Value = self.bcx.ins().iadd_imm_s(part_size, of.field_offset_bytes(last) as i64);
                Ok((self.round_up(size, align), align))
            }
            _ => Err(none(self)),
        }
    }

    /// The alignment of a field of `within`: a packed struct lowers it.
    pub fn packed(&mut self, align: Value, within: Ty<'db>) -> Value {
        let TyKind::Adt(adt, _) = within.kind() else { return align };
        let Some(pack) = AttrFlags::repr(self.world.db, adt.def_id()).and_then(|repr| repr.pack) else { return align };
        let pack: Value = self.usize(pack.bytes());
        let is_less: Value = self.bcx.ins().icmp(IntCC::UnsignedLessThan, align, pack);
        self.bcx.ins().select(is_less, align, pack)
    }

    /// Drops what is at `spot`.
    pub fn drop_spot(&mut self, spot: &super::spot::Spot<'db>) -> Done<()> {
        use super::spot::SpotForm;
        if !self.world.needs_drop(spot.of.ty) {
            return Ok(());
        }
        let (at, extra) = match spot.form {
            SpotForm::AtWide(at, table) if matches!(spot.of.ty.kind(), TyKind::Dynamic(..)) => return self.call_drop_of_table(at, table),
            SpotForm::AtWide(at, extra) => (at, Some(extra)),
            SpotForm::At(at) => (at, None),
            // Nothing reads a dropped value again, so a copy does.
            SpotForm::One(..) | SpotForm::Two(..) => {
                let held: Held<'db> = self.read(spot);
                (self.in_memory(&held)?, None)
            }
        };
        self.call_drop(Instance::whole(What::Drop(spot.of.ty)), at, extra)
    }

    /// Frees a `Box`'s memory: its value was moved out.
    pub fn free_box(&mut self, spot: &super::spot::Spot<'db>) -> Done<()> {
        let held: Held<'db> = self.read(spot);
        let at = self.in_memory(&held)?;
        let ty: Ty<'db> = spot.of.ty;
        if let Some(Resolved::Made(instance) | Resolved::Compiled { instance, .. }) = self.world.drop_impl(ty).map_err(|why| self.at_span(why))? {
            let What::Function(id) = instance.what else { return Err(self.refuse_type("the drop of", &spot.of)) };
            let reference: Ty<'db> = Ty::new_ref(self.world.interner(), hir_ty::next_solver::Region::new_erased(self.world.interner()), ty, Mutability::Mut);
            let of: TypeLayout<'db> = self.world.layout(reference)?;
            let address: Value = at.address(self);
            self.call_known(id, instance.args, &[Held::one(address, of)])?;
        }
        let in_memory = super::spot::Spot::at(at, spot.of.clone());
        let allocator = self.field_spot(&in_memory, 1)?;
        self.drop_spot(&allocator)
    }
}

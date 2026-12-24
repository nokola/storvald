//! Works out simple constants while the code is made: numbers, texts, and
//! structs and arrays of them.
//!
//! Needed for speed: such a constant is a number in the code, or bytes that
//! are ready, and not a function that has to be made and run first. Anything
//! else (`None`) gets that function, so nothing here has to be complete.

use hir_def::{EnumVariantId, VariantId};
use hir_ty::next_solver::{ConstKind, GenericArgs, Ty, TyKind};
use rinko_player::message::{Data, Link, LinkKind, Target};
use rustc_index::Idx;
use rustc_layout::{TagEncoding, Variants};
use rustc_type_ir::inherent::{IntoKind, Ty as _};

use super::fold::{calculated, cast_number};
use super::Bodies;
use super::constant::{bytes_as_data, bytes_name, plain_as_data};
use crate::steps::*;
use crate::world::{BodyKey, Instance, TypeLayout, What, World};

/// A value that needs no code to be made.
#[derive(Clone, Debug, Default)]
pub(crate) struct Plain {
    pub bytes: Vec<u8>,
    /// Addresses in it, all of `data`.
    pub links: Vec<Link>,
    pub data: Vec<Data>,
}

/// A constant that takes longer runs as code.
const STEPS_AT_MOST: usize = 500;
const BYTES_AT_MOST: u64 = 64 * 1024;
const DEPTH_AT_MOST: usize = 20;

pub(crate) fn of_constant<'db>(world: &World<'db>, bodies: &dyn Bodies<'db>, instance: &Instance<'db>) -> Option<Plain> {
    of_constant_at(world, bodies, instance, 0)
}

fn of_constant_at<'db>(world: &World<'db>, bodies: &dyn Bodies<'db>, instance: &Instance<'db>, depth: usize) -> Option<Plain> {
    if depth > DEPTH_AT_MOST {
        return None;
    }
    let (key, promoted): (BodyKey<'db>, Option<u32>) = match instance.what {
        What::Const(id) => (BodyKey::Const(id), None),
        What::Promoted { of, index } => (of, Some(index)),
        _ => return None,
    };
    let built = bodies.built(key).ok()?;
    let steps: &Steps<'db> = match promoted {
        Some(index) => built.promoted.get(index as usize)?,
        None => &built.steps,
    };
    let mut work = Work { world, bodies, key, args: instance.args, steps, locals: Vec::new(), flags: vec![false; steps.flag_count], data: Vec::new(), depth };
    work.run()
}

struct Work<'a, 'db> {
    world: &'a World<'db>,
    bodies: &'a dyn Bodies<'db>,
    key: BodyKey<'db>,
    args: GenericArgs<'db>,
    steps: &'a Steps<'db>,
    locals: Vec<Local>,
    flags: Vec<bool>,
    data: Vec<Data>,
    depth: usize,
}

/// A value's bytes, with the addresses in it.
#[derive(Clone, Debug, Default)]
struct Local {
    bytes: Vec<u8>,
    links: Vec<Link>,
}

struct Found<'db> {
    local: usize,
    at: usize,
    of: TypeLayout<'db>,
    variant: Option<EnumVariantId>,
}

impl<'db> Work<'_, 'db> {
    fn run(&mut self) -> Option<Plain> {
        for local in &self.steps.locals {
            let of: TypeLayout<'db> = self.layout(local.ty)?;
            if !of.is_sized() || of.size_bytes() > BYTES_AT_MOST {
                return None;
            }
            self.locals.push(Local { bytes: vec![0; of.size_bytes() as usize], links: Vec::new() });
        }
        let mut block: BlockId = START;
        let mut count: usize = 0;
        loop {
            let now: &Block<'db> = self.steps.blocks.get(block.0 as usize)?;
            count += now.steps.len() + 1;
            if count > STEPS_AT_MOST {
                return None;
            }
            for step in &now.steps {
                match &step.kind {
                    StepKind::Intrinsic(_) => return None,
                    StepKind::SetFlag { flag, to } => *self.flags.get_mut(flag.0 as usize)? = *to,
                    StepKind::Set { to, value } => {
                        let to: Found<'db> = self.find(to)?;
                        let value: Local = self.value(value, &to)?;
                        self.write(&to, value)?;
                    }
                }
            }
            block = match &now.end {
                End::Goto(next) => *next,
                End::Return => {
                    let Local { bytes, links } = std::mem::take(&mut self.locals[RETURNED.0 as usize]);
                    return Some(Plain { bytes, links, data: std::mem::take(&mut self.data) });
                }
                End::Switch { value, targets, otherwise } => {
                    let (value, _) = self.operand(value)?;
                    let bits: u128 = number(&value)?;
                    targets.iter().find(|(one, _)| *one == bits).map_or(*otherwise, |(_, block)| *block)
                }
                End::Drop { place, flag, then, .. } => {
                    let is_set: bool = flag.is_none_or(|flag| self.flags.get(flag.0 as usize) == Some(&true));
                    if is_set && self.world.needs_drop(self.find(place)?.of.ty) {
                        return None;
                    }
                    *then
                }
                End::Call(_) | End::Unreachable { .. } | End::Refused(_) => return None,
            };
        }
    }

    fn layout(&self, ty: Ty<'db>) -> Option<TypeLayout<'db>> {
        self.world.layout(self.world.fill(ty, self.args).ok()?).ok()
    }

    fn find(&self, place: &Place<'db>) -> Option<Found<'db>> {
        let local: usize = place.local.0 as usize;
        let mut found = Found { local, at: 0, of: self.layout(self.steps.locals.get(local)?.ty)?, variant: None };
        for part in &place.path {
            match part {
                Part::Field(field) => {
                    let of: TypeLayout<'db> = self.world.field(&found.of, found.variant, *field).ok()?;
                    found.at += found.of.field_offset_bytes(*field) as usize;
                    found.of = of;
                    found.variant = None;
                }
                Part::Variant(id) => {
                    found.of = self.world.variant_layout(&found.of, *id);
                    found.variant = Some(*id);
                }
                Part::As(ty) => found.of = self.layout(*ty)?,
                Part::ConstantIndex { offset, from_end: false } => {
                    let TyKind::Array(item, _) = found.of.ty.kind() else { return None };
                    let item: TypeLayout<'db> = self.world.layout(item).ok()?;
                    found.at += (offset * item.size_bytes()) as usize;
                    found.of = item;
                }
                _ => return None,
            }
        }
        found.of.is_sized().then_some(found)
    }

    fn write(&mut self, to: &Found<'db>, value: Local) -> Option<()> {
        let local: &mut Local = self.locals.get_mut(to.local)?;
        let end: usize = to.at + value.bytes.len();
        local.bytes.get_mut(to.at..end)?.copy_from_slice(&value.bytes);
        local.links.retain(|link| !(to.at..end).contains(&(link.at as usize)));
        local.links.extend(value.links.into_iter().map(|link| Link { at: link.at + to.at as u32, ..link }));
        Some(())
    }

    fn read(&self, from: &Found<'db>) -> Option<Local> {
        let local: &Local = self.locals.get(from.local)?;
        let end: usize = from.at + from.of.size_bytes() as usize;
        let links = local.links.iter().filter(|link| (from.at..end).contains(&(link.at as usize)));
        Some(Local { bytes: local.bytes.get(from.at..end)?.to_vec(), links: links.map(|link| Link { at: link.at - from.at as u32, ..link.clone() }).collect() })
    }

    fn operand(&mut self, operand: &Operand<'db>) -> Option<(Local, Ty<'db>)> {
        match operand {
            Operand::Copy(place) | Operand::Move(place) => {
                let from: Found<'db> = self.find(place)?;
                Some((self.read(&from)?, from.of.ty))
            }
            Operand::Constant(constant) => self.constant(constant),
        }
    }

    fn constant(&mut self, constant: &Constant<'db>) -> Option<(Local, Ty<'db>)> {
        let interner = self.world.interner();
        let types = &interner.default_types().types;
        let erased = hir_ty::next_solver::Region::new_erased(interner);
        let reference = |to: Ty<'db>| Ty::new_ref(interner, erased, to, rustc_ast_ir::Mutability::Not);
        match constant {
            Constant::Bits { bits, ty } => self.number(*bits, *ty),
            Constant::NoBytes(ty) => Some((Local::default(), self.world.fill(*ty, self.args).ok()?)),
            Constant::Str(text) => Some((self.bytes(text.as_bytes(), Some(text.len())), reference(types.str))),
            Constant::Bytes(bytes) => Some((self.bytes(bytes, None), reference(Ty::new_array(interner, types.u8, bytes.len() as u64)))),
            Constant::Param { value, ty } => {
                let value = self.world.fill(*value, self.args).ok()?;
                let ConstKind::Value(value) = value.kind() else { return None };
                self.number(value.value.inner().try_to_leaf()?.to_bits_unchecked(), *ty)
            }
            Constant::Named(named) => {
                let args: GenericArgs<'db> = self.world.fill(named.args, self.args).ok()?;
                let found: NamedConst<'db> = self.world.resolve_const(NamedConst { args, ..**named }).ok()?;
                let plain: Plain = of_constant_at(self.world, self.bodies, &Instance::new(What::Const(found.id), found.args), self.depth + 1)?;
                self.data.extend(plain.data);
                Some((Local { bytes: plain.bytes, links: plain.links }, self.world.fill(named.ty, self.args).ok()?))
            }
            Constant::Promoted { index, ty } => {
                let instance: Instance<'db> = Instance::new(What::Promoted { of: self.key, index: *index }, self.args);
                let plain: Plain = of_constant_at(self.world, self.bodies, &instance, self.depth + 1)?;
                let ty: Ty<'db> = self.world.fill(*ty, self.args).ok()?;
                let align: u64 = self.world.layout(ty.builtin_deref(true)?).ok()?.align_bytes();
                let is_only_read: bool = matches!(ty.kind(), TyKind::Ref(_, _, rustc_ast_ir::Mutability::Not));
                let (own, others): (Data, Vec<Data>) = plain_as_data(self.world, &instance, plain, align as u32, is_only_read);
                let name: String = own.name.clone();
                self.data.extend(others);
                self.data.push(own);
                Some((address_of(name, None), ty))
            }
            Constant::CStr(_) | Constant::Static { .. } | Constant::PromotedOf { .. } => None,
        }
    }

    fn number(&self, bits: u128, ty: Ty<'db>) -> Option<(Local, Ty<'db>)> {
        let of: TypeLayout<'db> = self.layout(ty)?;
        Some((from_number(bits, of.size_bytes()), of.ty))
    }

    fn bytes(&mut self, bytes: &[u8], length: Option<usize>) -> Local {
        let name: String = bytes_name(bytes);
        self.data.push(bytes_as_data(name.clone(), bytes));
        address_of(name, length)
    }

    fn value(&mut self, value: &Value<'db>, to: &Found<'db>) -> Option<Local> {
        match value {
            Value::Use(from) => Some(self.operand(from)?.0),
            Value::Repeat { item, .. } => {
                let (item, _) = self.operand(item)?;
                let size: usize = item.bytes.len();
                let mut all = Local::default();
                if size == 0 {
                    return Some(all);
                }
                for at in (0..to.of.size_bytes() as usize).step_by(size) {
                    all.bytes.extend(&item.bytes);
                    all.links.extend(item.links.iter().map(|link| Link { at: link.at + at as u32, ..link.clone() }));
                }
                Some(all)
            }
            // The same address again: `&*text`.
            Value::Address(place) => match place.path.split_last() {
                Some((Part::Deref, before)) => {
                    let from: Found<'db> = self.find(&Place { local: place.local, path: before.iter().copied().collect() })?;
                    let from: Local = self.read(&from)?;
                    (from.bytes.len() as u64 == to.of.size_bytes()).then_some(from)
                }
                _ => None,
            },
            Value::Cast { how, from, to: ty } => {
                let (from, from_ty) = self.operand(from)?;
                let ty: Ty<'db> = self.world.fill(*ty, self.args).ok()?;
                self.cast(*how, from, from_ty, ty, to.of.size_bytes())
            }
            Value::Binary { op, left, right } => {
                let (left, ty) = self.operand(left)?;
                let (right, _) = self.operand(right)?;
                calculate(*op, &left, &right, ty)
            }
            Value::Not(from) => {
                let (from, ty) = self.operand(from)?;
                let bits: u128 = number(&from)?;
                Some(from_number(if ty.is_bool() { bits ^ 1 } else { !bits }, from.bytes.len() as u64))
            }
            Value::Negate(from) => {
                let (from, ty) = self.operand(from)?;
                match ty.kind() {
                    TyKind::Float(_) => {
                        let bits: u128 = number(&from)?;
                        let size: u64 = from.bytes.len() as u64;
                        Some(from_number(bits ^ (1 << (size * 8 - 1)), size))
                    }
                    _ => {
                        let zero: Local = from_number(0, from.bytes.len() as u64);
                        calculate(BinaryOp::Sub, &zero, &from, ty)
                    }
                }
            }
            Value::Aggregate { of, fields } => self.aggregate(of, fields, to),
            Value::Len(_) | Value::Discriminant(_) => None,
        }
    }

    fn cast(&mut self, how: Cast, from: Local, from_ty: Ty<'db>, to: Ty<'db>, size: u64) -> Option<Local> {
        match how {
            Cast::Number => Some(from_number(cast_number(number(&from)?, from_ty, to, size)?, size)),
            Cast::Pointer if from.bytes.len() as u64 == size => Some(from),
            Cast::Unsize => {
                // `&[1, 2]` as `&[i32]`.
                let TyKind::Array(_, count) = from_ty.builtin_deref(true)?.kind() else { return None };
                let TyKind::Slice(_) = to.builtin_deref(true)?.kind() else { return None };
                let count: u64 = self.world.usize_of(count).ok()?;
                let mut wide: Local = from;
                wide.bytes.extend(count.to_le_bytes());
                (wide.bytes.len() as u64 == size).then_some(wide)
            }
            _ => None,
        }
    }

    fn aggregate(&mut self, of: &Aggregate<'db>, fields: &[Operand<'db>], to: &Found<'db>) -> Option<Local> {
        let whole: TypeLayout<'db> = to.of.clone();
        let mut made = Local { bytes: vec![0; whole.size_bytes() as usize], links: Vec::new() };
        let (part, first): (TypeLayout<'db>, u32) = match of {
            Aggregate::Adt { variant: VariantId::EnumVariantId(id), .. } => {
                if let Variants::Multiple { tag, tag_field, tag_encoding, .. } = &whole.layout.variants {
                    let index: usize = self.world.variant_index(*id);
                    let bits: Option<u128> = match tag_encoding {
                        TagEncoding::Direct => Some(self.world.discriminant(*id).ok()? as u128),
                        TagEncoding::Niche { untagged_variant, .. } if untagged_variant.0 == index => None,
                        TagEncoding::Niche { niche_variants, niche_start, .. } => Some((index as u128).wrapping_sub(niche_variants.start.0 as u128).wrapping_add(*niche_start)),
                    };
                    if let Some(bits) = bits {
                        let at: usize = whole.layout.fields.offset(tag_field.index()).bytes() as usize;
                        let tag: Local = from_number(bits, tag.size(self.world.data_layout()).bytes());
                        made.bytes.get_mut(at..at + tag.bytes.len())?.copy_from_slice(&tag.bytes);
                    }
                }
                (self.world.variant_layout(&whole, *id), 0)
            }
            Aggregate::Union { field, .. } => (whole, *field),
            _ => (whole, 0),
        };
        for (index, field) in fields.iter().enumerate() {
            let (value, _) = self.operand(field)?;
            let at: usize = part.field_offset_bytes(first + index as u32) as usize;
            made.bytes.get_mut(at..at + value.bytes.len())?.copy_from_slice(&value.bytes);
            made.links.extend(value.links.into_iter().map(|link| Link { at: link.at + at as u32, ..link }));
        }
        Some(made)
    }
}

fn address_of(data: String, length: Option<usize>) -> Local {
    let mut bytes: Vec<u8> = vec![0; 8];
    bytes.extend(length.into_iter().flat_map(|length| (length as u64).to_le_bytes()));
    Local { bytes, links: vec![Link { at: 0, kind: LinkKind::Absolute64, to: Target::Data(data), add: 0 }] }
}

/// `None`: it has an address in it.
fn number(from: &Local) -> Option<u128> {
    if !from.links.is_empty() || from.bytes.len() > 16 {
        return None;
    }
    let mut bytes: [u8; 16] = [0; 16];
    bytes[..from.bytes.len()].copy_from_slice(&from.bytes);
    Some(u128::from_le_bytes(bytes))
}

fn from_number(bits: u128, size: u64) -> Local {
    Local { bytes: bits.to_le_bytes()[..size.min(16) as usize].to_vec(), links: Vec::new() }
}

fn calculate(op: BinaryOp, left: &Local, right: &Local, ty: Ty<'_>) -> Option<Local> {
    let size: u64 = left.bytes.len() as u64;
    let bits: u128 = calculated(op, number(left)?, number(right)?, size, ty)?;
    let is_comparison: bool = matches!(op, BinaryOp::Eq | BinaryOp::Ne | BinaryOp::Lt | BinaryOp::Le | BinaryOp::Gt | BinaryOp::Ge);
    Some(from_number(bits, if is_comparison { 1 } else { size }))
}

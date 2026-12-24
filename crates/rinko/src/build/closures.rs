//! Closures: what one takes along when it is made, and where its body finds
//! it.

use hir_def::AdtId;
use hir_def::hir::{BindingId, Expr, ExprId, Pat};
use hir_ty::closure_analysis::{CapturedPlace, Place as WrittenPlace, ProjectionKind, UpvarCapture};
use hir_ty::next_solver::{Ty, TyKind};
use rustc_ast_ir::Mutability;
use rustc_type_ir::ClosureKind;
use rustc_type_ir::inherent::{GenericArgs as _, IntoKind};
use smallvec::SmallVec;

use super::places::{Base, Spot};
use super::{Adjusted, Builder, Done, Param, states};
use crate::steps::*;
use crate::world::{BodyKey, ClosureId};

/// What a closure's body finds in the closure.
pub struct Captures<'db> {
    /// The closure itself: its first parameter, or what that points at.
    this: Place<'db>,
    /// In the order of the closure's fields.
    fields: Vec<Capture<'db>>,
}

struct Capture<'db> {
    variable: BindingId,
    /// Which part of the variable. Empty: all of it.
    path: SmallVec<[Part<'db>; 2]>,
    is_reference: bool,
}

impl Captures<'_> {
    pub fn count(&self) -> u32 {
        self.fields.len() as u32
    }
}

impl<'db> Builder<'db> {
    /// The place a spot is at. `None`: the closure around it holds nothing of
    /// that variable.
    pub fn settle(&self, spot: &Spot<'db>) -> Option<Place<'db>> {
        let variable: BindingId = match spot.base {
            Base::Local(local) => return Some(Place { local, path: spot.path.iter().copied().collect() }),
            Base::Captured(variable) => variable,
        };
        let captures: &Captures<'db> = self.made.captures.as_ref()?;
        let index: usize = captures
            .fields
            .iter()
            .position(|field| field.variable == variable && spot.path.starts_with(&field.path))?;
        let field: &Capture<'db> = &captures.fields[index];
        let mut place: Place<'db> = captures.this.then(Part::Field(index as u32));
        if field.is_reference {
            place.path.push(Part::Deref);
        }
        place.path.extend_from_slice(&spot.path[field.path.len()..]);
        Some(place)
    }

    /// The other way round: the variable that a place in the closure is a part
    /// of, its name and type, and which part.
    pub fn captured_variable(&self, captures: &Captures<'db>, place: &Place<'db>) -> Option<(Option<String>, Ty<'db>, SmallVec<[Part<'db>; 2]>)> {
        let count: usize = captures.this.path.len();
        if place.local != captures.this.local || !place.path.starts_with(&captures.this.path) {
            return None;
        }
        let Some(Part::Field(index)) = place.path.get(count) else { return None };
        let field: &Capture<'db> = captures.fields.get(*index as usize)?;
        let from: usize = count + 1 + usize::from(field.is_reference);
        let mut path: SmallVec<[Part<'db>; 2]> = field.path.clone();
        path.extend_from_slice(place.path.get(from..).unwrap_or_default());
        Some((Some(self.store[field.variable].name.as_str().to_owned()), self.infer.binding_ty(field.variable), path))
    }

    /// The body of a closure. Its parameters: the closure itself, by reference
    /// or by value as its kind says, and then its own, one by one.
    pub fn closure(&mut self, id: ClosureId<'db>) -> Done<()> {
        let expr: ExprId = id.loc(self.db).expr;
        self.here = expr;
        let Expr::Closure { args: params, body, .. } = &self.store[expr] else {
            return Err(self.refuse("async closures"));
        };
        let closure: Ty<'db> = self.infer.expr_ty(expr);
        let (TyKind::Closure(_, args), Some(data)) = (closure.kind(), self.infer.closures_data.get(&expr)) else {
            return Err(self.mistake("a closure without a type"));
        };
        let root = Adjusted::fully(self, *body);
        let signature = data.liberated_sig.get();
        self.new_local(signature.output(), None);

        let itself = Place::of(LocalId(1));
        let (ty, this) = match args.as_closure().kind() {
            ClosureKind::FnOnce => (closure, itself),
            ClosureKind::FnMut => (self.types.reference(closure, Mutability::Mut), itself.then(Part::Deref)),
            ClosureKind::Fn => (self.types.reference(closure, Mutability::Not), itself.then(Part::Deref)),
        };
        self.new_local(ty, None);
        self.made.param_count = 1;
        self.made.captures = Some(self.captures_at(expr, this));

        let params: Vec<Param> = params.iter().map(|&pat| Param::Pattern(pat)).collect();
        for (&param, &ty) in params.iter().zip(signature.inputs()) {
            self.add_param(param, ty);
        }
        self.body_with_params(&params, root)
    }

    /// Where the body of the closure `expr` finds what it holds. `this`: the
    /// closure.
    pub fn captures_at(&self, expr: ExprId, this: Place<'db>) -> Captures<'db> {
        let fields = self.captured(expr).map(|place| Capture {
            variable: place.captured_local(),
            path: self.captured_path(&place.place),
            is_reference: place.is_by_ref(),
        });
        Captures { this, fields: fields.collect() }
    }

    pub fn captured(&self, closure: ExprId) -> impl Iterator<Item = &'db CapturedPlace> + use<'db> {
        self.infer.closures_data.get(&closure).into_iter().flat_map(|data| data.min_captures.values().flatten())
    }

    fn captured_path(&self, place: &WrittenPlace) -> SmallVec<[Part<'db>; 2]> {
        let mut path: SmallVec<[Part<'db>; 2]> = SmallVec::new();
        for (index, step) in place.projections.iter().enumerate() {
            match step.kind {
                ProjectionKind::Deref => path.push(Part::Deref),
                ProjectionKind::Field { field_idx, variant_idx } => {
                    if let TyKind::Adt(def, _) = self.types.normalize(place.ty_before_projection(index)).kind()
                        && let AdtId::EnumId(id) = def.def_id()
                        && let Some((_, &(variant, _))) =
                            id.enum_variants(self.db).variants.iter().nth(variant_idx as usize)
                    {
                        path.push(Part::Variant(variant));
                    }
                    path.push(Part::Field(field_idx));
                }
                // rust-analyzer ends a path before one of these.
                ProjectionKind::Index | ProjectionKind::Subslice | ProjectionKind::UnwrapUnsafeBinder => break,
            }
        }
        path
    }

    /// The value of a closure expression: what it takes along, as its fields.
    pub fn closure_value(&mut self, expr: ExprId) -> Done<Value<'db>> {
        let ty: Ty<'db> = self.infer.expr_ty(expr);
        match ty.kind() {
            TyKind::Closure(id, _) => self.made.closures.push(BodyKey::Closure(id.0)),
            TyKind::Coroutine(id, _) => self.made.closures.push(BodyKey::Coroutine(id.0)),
            _ => return Err(self.refuse("async closures")),
        }
        let mut fields: Vec<Operand<'db>> = Vec::new();
        for capture in self.captured(expr) {
            let mut spot: Spot<'db> = self.variable_spot(capture.captured_local());
            spot.path.extend(self.captured_path(&capture.place));
            let place: Place<'db> =
                self.settle(&spot).ok_or_else(|| self.refuse("a variable its closure does not hold"))?;
            fields.push(match capture.info.capture_kind {
                UpvarCapture::ByValue => self.consume(place, capture.place.ty()),
                UpvarCapture::ByRef(_) => {
                    let ty: Ty<'db> = capture.captured_ty(self.db);
                    let temp: LocalId = self.set_temp(ty, Value::Address(place));
                    self.consume(Place::of(temp), ty)
                }
                UpvarCapture::ByUse => return Err(self.refuse("`use` closures")),
            });
        }
        if let TyKind::Coroutine(..) = ty.kind() {
            let state = Constant::Bits { bits: states::NEW.into(), ty: states::state_type(self.types.interner()) };
            fields.push(Operand::Constant(state));
        }
        Ok(Value::Aggregate { of: Aggregate::Closure(ty), fields })
    }

    /// Makes a local for each variable a pattern declares. One that has its
    /// local already keeps it: the parts of an or-pattern share theirs.
    pub fn declare_variables(&mut self, pat: hir_def::hir::PatId) {
        if let Pat::Bind { id, .. } = self.store[pat] {
            self.declare_variable(id);
        }
        self.store[pat].walk_child_pats(|child| self.declare_variables(child));
    }

    pub fn declare_variable(&mut self, id: BindingId) -> LocalId {
        if let Some(&known) = self.made.variables.get(&id) {
            return known;
        }
        let name: String = self.store[id].name.as_str().to_owned();
        let local: LocalId = self.new_local(self.infer.binding_ty(id), Some(name));
        if let Some(scope) = self.made.scopes.variables {
            self.made.homes[local.0 as usize] = self.made.scopes.id(scope);
        }
        self.made.variables.insert(id, local);
        local
    }
}

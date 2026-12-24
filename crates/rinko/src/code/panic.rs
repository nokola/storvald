//! The checks Rust makes while it runs, and the panics they end in.

use cranelift_codegen::ir::Value;
use hir_def::FunctionId;
use hir_ty::next_solver::{GenericArgs, Ty};
use rinko_player::message::{self, Data, DataKind, Link, LinkKind};
use rinko_player::name::Name;

use super::held::Held;
use super::maker::{Done, Maker};
use crate::refusal::Refusal;
use crate::steps::{BinaryOp, ScopeId, Span};
use crate::world::{Instance, Location, TypeLayout, What};

impl<'db> Maker<'_, 'db> {
    /// Panics with this text when `is_wrong`.
    pub fn panic_if(&mut self, is_wrong: Value, text: &str) -> Done<()> {
        self.when_rare(is_wrong, |make| {
            let panic: FunctionId = make.world.lang_items().Panic.ok_or_else(|| make.refuse("a panic without `core`"))?;
            let text: Held<'db> = make.text(text)?;
            make.call_never(panic, &[text])
        })
    }

    pub fn panic_if_outside(&mut self, is_outside: Value, index: Value, count: Value) -> Done<()> {
        self.when_rare(is_outside, |make| {
            let panic: FunctionId = make.world.lang_items().PanicBoundsCheck.ok_or_else(|| make.refuse("a panic without `core`"))?;
            let usize: TypeLayout<'db> = make.usize_layout()?;
            make.call_never(panic, &[Held::one(index, usize.clone()), Held::one(count, usize)])
        })
    }

    /// A panic that ends the program: what `core` calls a mistake it can't go
    /// on from.
    pub fn panic_for_good(&mut self, text: &str) -> Done<()> {
        let panic: FunctionId = self.world.lang_items().PanicNounwind.ok_or_else(|| self.refuse("a panic without `core`"))?;
        let text: Held<'db> = self.text(text)?;
        self.call_never(panic, &[text])
    }

    fn call_never(&mut self, function: FunctionId, args: &[Held<'db>]) -> Done<()> {
        self.call_known(function, GenericArgs::empty(), args)?;
        self.trap();
        Ok(())
    }

    /// Calls the player's `rinko_refused`, which panics with this text.
    pub fn stop_here(&mut self, why: &str) -> Done<()> {
        let (text, length): (Value, Value) = self.bytes_address(why.as_bytes());
        self.put_cleanups_together()?;
        self.call_foreign("rinko_refused", &[], &[text, length]);
        self.trap();
        Ok(())
    }

    pub fn usize_layout(&mut self) -> Done<TypeLayout<'db>> {
        self.world.layout(self.world.interner().default_types().types.usize)
    }

    /// A `&'static Location`: where the function was called, for one that asks
    /// to know, or else where in the source this is.
    pub fn location_here(&mut self) -> Done<Value> {
        let mut span: Span = self.span;
        // A function that was copied in asks for the place of its call too.
        while let Some(scope) = (span.scope.0 as usize).checked_sub(1).map(|index| self.steps.scopes[index])
            && self.world.takes_location(&scope.instance)
        {
            span = scope.called_at;
        }
        match self.caller {
            Some(caller) if span.scope == ScopeId::default() => Ok(caller),
            _ => self.location_at(span),
        }
    }

    fn location_at(&mut self, span: Span) -> Done<Value> {
        let nowhere = || Location { file: "".into(), line: 0, column: 0 };
        let within: Instance<'db> = match span.scope.0 {
            0 => self.instance,
            number => self.steps.scopes[number as usize - 1].instance,
        };
        let at: Location = match within.what {
            // Who calls through a pointer does not say from where.
            What::WithoutLocation(id) => self.world.location_of_function(id),
            _ => self.world.location(&within, span).unwrap_or_else(nowhere),
        };
        let name: Name = format!("location {}:{}:{}", at.file, at.line, at.column).into();
        if self.links.is_new_data(name) {
            let data: Data = self.location_data(name, &at)?;
            self.links.data.push(data);
        }
        Ok(self.address_of_name(message::Target::Data(name)))
    }

    /// `core::panic::Location`, field by field.
    fn location_data(&mut self, name: Name, at: &Location) -> Done<Data> {
        let of = self.world.lang_items().PanicLocation.ok_or_else(|| self.refuse("a panic without `core`"))?;
        let erased = hir_ty::next_solver::Region::new_erased(self.world.interner());
        let ty: Ty<'db> = Ty::new_adt(self.world.interner(), of.into(), GenericArgs::new_from_slice(&[erased.into()]));
        let layout: TypeLayout<'db> = self.world.layout(ty)?;
        let mut bytes: Vec<u8> = vec![0; layout.size_bytes() as usize];
        let mut put = |field: u32, extra: usize, value: &[u8]| -> Result<(), Refusal> {
            let start: usize = layout.field_offset_bytes(field) as usize + extra;
            let place = bytes.get_mut(start..start + value.len()).ok_or_else(|| Refusal::anywhere("a `Location` that is not `core`'s"))?;
            place.copy_from_slice(value);
            Ok(())
        };
        let pointer_bytes: usize = self.target.pointer.bytes() as usize;
        put(0, pointer_bytes, &(at.file.len() as u64).to_le_bytes()[..pointer_bytes])?;
        put(1, 0, &at.line.to_le_bytes())?;
        put(2, 0, &at.column.to_le_bytes())?;
        // `Location::file_as_c_str` reads one 0 after the end.
        let with_end: Vec<u8> = at.file.bytes().chain([0]).collect();
        let file: Name = self.bytes_data(&with_end);
        let link = Link { at: layout.field_offset_bytes(0) as u32, kind: LinkKind::Absolute64, to: message::Target::Data(file), add: 0 };
        Ok(Data { name, kind: DataKind::Constant, bytes: bytes.into(), align: layout.align_bytes() as u32, links: vec![link], init: None })
    }
}

/// Whether the data with this name is a place in the source:
/// `location src/sky.rs:7:13`.
pub fn is_location(name: &str) -> bool {
    name.starts_with("location ")
}

/// What Rust says when `op` gives a number that is too large.
pub(crate) fn overflow_text(op: BinaryOp) -> &'static str {
    match op {
        BinaryOp::Add => "attempt to add with overflow",
        BinaryOp::Sub => "attempt to subtract with overflow",
        BinaryOp::Mul => "attempt to multiply with overflow",
        BinaryOp::Div => "attempt to divide with overflow",
        BinaryOp::Rem => "attempt to calculate the remainder with overflow",
        BinaryOp::Shl => "attempt to shift left with overflow",
        BinaryOp::Shr => "attempt to shift right with overflow",
        _ => "attempt to calculate with overflow",
    }
}

pub(crate) fn zero_text(op: BinaryOp) -> &'static str {
    match op {
        BinaryOp::Rem => "attempt to calculate the remainder with a divisor of zero",
        _ => "attempt to divide by zero",
    }
}

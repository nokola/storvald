//! Steps as text, to read and to compare: close to what
//! `rustc -Zunpretty=mir` prints.

use std::fmt::{self, Display, Formatter};

use hir_def::signatures::FunctionSignature;
use hir_def::{EnumVariantId, FunctionId, ItemContainerId, Lookup, VariantId};
use hir_ty::db::HirDatabase;

use crate::steps::visit::for_each_operand;
use crate::steps::*;
use crate::world::{Resolved, What};

pub fn show(db: &dyn HirDatabase, built: &Built<'_>) -> String {
    let mut text: String = Shown { db, what: &built.steps }.to_string();
    for (index, steps) in built.promoted.iter().enumerate() {
        text.push_str(&format!("\npromoted {index}: {}", Shown { db, what: steps }));
    }
    if let Some(Coroutine { at_drop, kept }) = &built.coroutine {
        text.push_str(&format!("\nto drop it: {}\nkeeps {kept:?}", Shown { db, what: at_drop }));
    }
    shorten(&text)
}

/// The steps of one function alone, such as `shorten` makes them.
pub fn show_steps(db: &dyn HirDatabase, steps: &Steps<'_>) -> String {
    shorten(&Shown { db, what: steps }.to_string())
}

/// Takes out what rust-analyzer's own text of a type says too much: lifetimes,
/// which it does not work out, and how it keeps an array's length.
fn shorten(text: &str) -> String {
    let text: String = ["&'{region error} ", "&'{erased} ", "&'static ", "&'?"].iter().fold(text.to_owned(), |text, name| text.replace(name, "&"));
    let text: String = text.replace("'{region error}, ", "").replace("'{region error}", "'_");
    let (start, end) = ("ValueConst { ty: usize, value: ValTreeInterned(Leaf(0x", ")) }");
    let mut short = String::with_capacity(text.len());
    let mut rest: &str = &text;
    while let Some((before, number)) = rest.split_once(start) {
        let (digits, after) = number.split_once(end).unwrap_or((number, ""));
        short.push_str(before);
        match u128::from_str_radix(digits, 16) {
            Ok(number) => short.push_str(&number.to_string()),
            Err(_) => short.push_str(digits),
        }
        rest = after;
    }
    short + rest
}

/// Anything of the steps, with what its names come from.
struct Shown<'a, 'db, T> {
    db: &'db dyn HirDatabase,
    what: &'a T,
}

impl<'a, 'db, T> Shown<'a, 'db, T> {
    fn with<U>(&self, what: &'a U) -> Shown<'a, 'db, U> {
        Shown { db: self.db, what }
    }

    fn list<U>(&self, f: &mut Formatter<'_>, all: &'a [U]) -> fmt::Result
    where
        Shown<'a, 'db, U>: Display,
    {
        for (index, one) in all.iter().enumerate() {
            write!(f, "{}{}", if index > 0 { ", " } else { "" }, self.with(one))?;
        }
        Ok(())
    }
}

impl Display for Shown<'_, '_, Steps<'_>> {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        let Steps { locals, param_count, blocks, flag_count, cleanups, .. } = self.what;
        let at_panic = |mut next: Option<CleanupId>| {
            let mut text = String::from(if next.is_some() { "  // at a panic:" } else { "" });
            while let Some(id) = next {
                let Cleanup { place, what, flag, asks_variant, parts, then } = &cleanups[id.0 as usize];
                let mut when: String = flag.map(|flag| format!(" if flag{}", flag.0)).unwrap_or_default();
                when.push_str(if *asks_variant { " if it is there" } else { "" });
                let what: &str = match what {
                    CleanupWhat::Drop => "drop",
                    CleanupWhat::DropParts => "drop_parts",
                    CleanupWhat::PutInPlace => "put_in_place",
                };
                for CleanupPart { path, value } in parts {
                    let to = Place { local: place.local, path: path.clone() };
                    text.push_str(&format!(" {} = {};", self.with(&to), self.with(value)));
                }
                text.push_str(&format!(" {what}({}){when}", self.with(place)));
                next = *then;
            }
            text
        };
        writeln!(f, "{param_count} parameters, {flag_count} flags {{")?;
        for (index, local) in locals.iter().enumerate() {
            let name: String = local.name.as_ref().map_or_else(String::new, |name| format!("  // {name}"));
            writeln!(f, "    let _{index}: {:?};{name}", local.ty)?;
        }
        for (index, block) in blocks.iter().enumerate() {
            writeln!(f, "\n    b{index}: {{")?;
            for step in &block.steps {
                writeln!(f, "        {};{}", self.with(&step.kind), at_panic(step.at_panic))?;
            }
            writeln!(f, "        {};{}\n    }}", self.with(&block.end), at_panic(block.end_at_panic))?;
        }
        writeln!(f, "}}")
    }
}

impl Display for Shown<'_, '_, StepKind<'_>> {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        match self.what {
            StepKind::Set { to, value } => write!(f, "{} = {}", self.with(to), self.with(value)),
            StepKind::SetFlag { flag, to } => write!(f, "flag{} = {to}", flag.0),
            StepKind::Intrinsic(call) => self.with(call).fmt(f),
        }
    }
}

impl Display for Shown<'_, '_, Place<'_>> {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        let mut text: String = format!("_{}", self.what.local.0);
        for part in &self.what.path {
            text = match *part {
                Part::Deref => format!("(*{text})"),
                Part::Field(field) => format!("{text}.{field}"),
                Part::Variant(id) => format!("({text} as {})", variant_name(self.db, id)),
                Part::Index(at) => format!("{text}[_{}]", at.0),
                Part::IndexInside { index, plus } => format!("{text}[_{} {plus:+} inside]", index.0),
                Part::ConstantIndex { offset, from_end: false } => format!("{text}[{offset}]"),
                Part::ConstantIndex { offset, from_end: true } => format!("{text}[-{offset}]"),
                Part::Subslice { from, to, from_end: false } => format!("{text}[{from}..{to}]"),
                Part::Subslice { from, to, from_end: true } => format!("{text}[{from}..-{to}]"),
                Part::As(ty) => format!("({text} as {ty:?})"),
            };
        }
        f.write_str(&text)
    }
}

impl Display for Shown<'_, '_, Operand<'_>> {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        match self.what {
            Operand::Copy(place) => write!(f, "{}", self.with(place)),
            Operand::Move(place) => write!(f, "move {}", self.with(place)),
            Operand::Constant(constant) => write!(f, "{}", self.with(constant)),
        }
    }
}

impl Display for Shown<'_, '_, Constant<'_>> {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        match self.what {
            Constant::Bits { bits, ty } => write!(f, "{bits}_{ty:?}"),
            Constant::Str(text) => write!(f, "{text:?}"),
            Constant::Bytes(bytes) if bytes.len() > 64 => write!(f, "b\"{} bytes\"", bytes.len()),
            Constant::Bytes(bytes) => write!(f, "b\"{}\"", bytes.escape_ascii()),
            Constant::CStr(bytes) => write!(f, "c\"{}\"", bytes.escape_ascii()),
            Constant::NoBytes(ty) => write!(f, "{ty:?}"),
            Constant::Named(named) => write!(f, "const {:?}{:?}", named.id, named.args),
            Constant::Param { value, .. } => write!(f, "{value:?}"),
            Constant::Static { id, .. } => write!(f, "&{id:?}"),
            Constant::Promoted { index, .. } => write!(f, "&promoted{index}"),
            Constant::PromotedOf { instance, .. } => write!(f, "&{:?}", instance.what),
        }
    }
}

impl Display for Shown<'_, '_, Value<'_>> {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        match self.what {
            Value::Use(operand) => write!(f, "{}", self.with(operand)),
            Value::Repeat { item, count } => write!(f, "[{}; {count:?}]", self.with(item)),
            Value::Address(place) => write!(f, "&{}", self.with(place)),
            Value::Len(place) => write!(f, "len({})", self.with(place)),
            Value::Cast { how, from, to } => write!(f, "{} as {to:?} ({how:?})", self.with(from)),
            Value::Binary { op, left, right } => write!(f, "{op:?}({}, {})", self.with(left), self.with(right)),
            Value::Not(operand) => write!(f, "!{}", self.with(operand)),
            Value::Negate(operand) => write!(f, "-{}", self.with(operand)),
            Value::Discriminant(place) => write!(f, "discriminant({})", self.with(place)),
            Value::Aggregate { of, .. } => {
                match of {
                    Aggregate::Array(_) => write!(f, "[")?,
                    Aggregate::Tuple(_) => write!(f, "(")?,
                    Aggregate::Adt { variant: VariantId::EnumVariantId(id), .. } => {
                        write!(f, "{} {{ ", variant_name(self.db, *id))?;
                    }
                    Aggregate::Adt { ty, .. } | Aggregate::Closure(ty) => write!(f, "{ty:?} {{ ")?,
                    Aggregate::Union { field, ty } => write!(f, "{ty:?} {{ .{field}: ")?,
                }
                let mut fields: Vec<String> = Vec::new();
                for_each_operand(self.what, &mut |field| fields.push(self.with(field).to_string()));
                let end: &str = match of {
                    Aggregate::Array(_) => "]",
                    Aggregate::Tuple(_) => ")",
                    _ => " }",
                };
                write!(f, "{}{end}", fields.join(", "))
            }
        }
    }
}

impl Display for Shown<'_, '_, End<'_>> {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        match self.what {
            End::Goto(to) => write!(f, "goto b{}", to.0),
            End::Switch { value, targets, otherwise } => {
                write!(f, "switch {} [", self.with(value))?;
                for (bits, to) in targets {
                    write!(f, "{bits}: b{}, ", to.0)?;
                }
                write!(f, "otherwise: b{}]", otherwise.0)
            }
            End::Return => write!(f, "return"),
            End::Unreachable { why: None } => write!(f, "unreachable"),
            End::Unreachable { why: Some(why) } => write!(f, "unreachable: {why}"),
            End::Refused(why) => write!(f, "refused: {why}"),
            End::Drop { place, what, flag, then } => {
                write!(f, "drop({})", self.with(place))?;
                if *what == DropWhat::BoxMemory {
                    write!(f, " only its memory")?;
                }
                if let Some(flag) = flag {
                    write!(f, " if flag{}", flag.0)?;
                }
                write!(f, " -> b{}", then.0)
            }
            End::Call(call) => match call.then {
                Some(then) => write!(f, "{} -> b{}", self.with(call), then.0),
                None => write!(f, "{} -> never", self.with(call)),
            },
        }
    }
}

fn variant_name(db: &dyn HirDatabase, id: EnumVariantId) -> String {
    let parent = id.loc(db).parent;
    parent.enum_variants(db).variant_name_by_id(id).map_or_else(String::new, |name| name.as_str().to_owned())
}

fn function_name(db: &dyn HirDatabase, id: FunctionId) -> String {
    let name: &str = FunctionSignature::of(db, id).name.as_str();
    match id.lookup(db).container {
        ItemContainerId::TraitId(of) => {
            format!("{}::{name}", hir_def::signatures::TraitSignature::of(db, of).name.as_str())
        }
        _ => name.to_owned(),
    }
}

impl Display for Shown<'_, '_, Call<'_>> {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        let Call { what, args, to, .. } = self.what;
        write!(f, "{} = ", self.with(to))?;
        match what {
            Callee::Function { id, args } => write!(f, "{}{args:?}", function_name(self.db, *id))?,
            Callee::Known(resolved) => write!(f, "{}", target_name(self.db, resolved))?,
            Callee::Pointer(pointer) => write!(f, "({})", self.with(pointer))?,
        }
        write!(f, "(")?;
        self.list(f, args)?;
        write!(f, ")")
    }
}

fn target_name(db: &dyn HirDatabase, of: &Resolved<'_>) -> String {
    match of {
        Resolved::Made(instance) | Resolved::ThroughTable { instance, .. } => match instance.what {
            What::Function(id) => format!("{}{:?}", function_name(db, id), instance.args),
            what => format!("{what:?}{:?}", instance.args),
        },
        Resolved::Compiled { symbol: name, .. } | Resolved::Foreign { name, .. } => name.clone(),
        Resolved::Intrinsic { name, instance, .. } => format!("{name}{:?}", instance.args),
        Resolved::Nothing => "nothing".to_owned(),
    }
}

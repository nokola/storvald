//! What `line!()`, `file!()`, `stringify!()` and others give.
//!
//! rust-analyzer needs only their types, and has a stand-in for each value: 0
//! for every line. A literal that one of these macros made gets its real value
//! here.

use hir_def::hir::{ExprId, Literal};
use hir_def::{FunctionId, HasModule, ModuleIdLt};
use hir_expand::builtin::{BuiltinFnLikeExpander, EagerExpander};
use hir_expand::name::Name;
use hir_expand::tt::{self, Leaf, LitKind, TopSubtree, TtElement};
use hir_expand::{MacroCallId, MacroDefKind};
use hir_ty::next_solver::Ty;
use span::{Edition, SyntaxContext};

use super::Builder;
use super::print_tokens::print_tokens;
use crate::steps::*;
use crate::world::Location;

/// A macro's value.
enum Given {
    Text(String),
    Number(u32),
}

impl<'db> Builder<'db> {
    /// The value of a literal from one of these macros. `None`: from anything
    /// else, and the literal is right as it stands.
    pub fn given_by_macro(&self, id: ExprId, literal: &Literal, ty: Ty<'db>) -> Option<Constant<'db>> {
        let call: MacroCallId = self.spans.macro_call(id)?;
        let given: Given = match literal {
            Literal::String(text) if text.as_str() == "explicit panic" => Given::Text(self.failed_assert(call)?),
            _ => self.given(call)?,
        };
        Some(match given {
            Given::Text(text) => Constant::Str(text.into()),
            Given::Number(number) => Constant::Bits { bits: number.into(), ty },
        })
    }

    fn given(&self, call: MacroCallId) -> Option<Given> {
        match call.loc(self.db).def.kind {
            MacroDefKind::BuiltIn(_, which) => match which {
                BuiltinFnLikeExpander::Line => Some(Given::Number(self.spans.place_of_macro(call).line)),
                BuiltinFnLikeExpander::Column => Some(Given::Number(self.spans.place_of_macro(call).column)),
                BuiltinFnLikeExpander::File => {
                    let place: Location = self.spans.place_of_macro(call);
                    Some(Given::Text(place.file.to_string()))
                }
                BuiltinFnLikeExpander::ModulePath => Some(Given::Text(self.module_path())),
                BuiltinFnLikeExpander::Stringify => Some(Given::Text(print_tokens(self.written_in(call).token_trees()))),
                _ => None,
            },
            MacroDefKind::BuiltInEager(_, EagerExpander::Concat) => self.concat(call).map(Given::Text),
            _ => None,
        }
    }

    /// The tokens between a macro's parentheses.
    fn written_in(&self, call: MacroCallId) -> &'db TopSubtree {
        &call.macro_arg_considering_derives(self.db, &call.loc(self.db).kind).0
    }

    /// `concat!` with one of these macros inside. rust-analyzer has put the
    /// stand-in between the other literals.
    fn concat(&self, call: MacroCallId) -> Option<String> {
        let mut has_stand_in: bool = false;
        let mut text = String::new();
        for token in self.written_in(call).iter() {
            let TtElement::Leaf(leaf) = token else { return None };
            let from: Option<MacroCallId> = maker(self.db, leaf.span().ctx);
            if let Some(given) = from.and_then(|call| self.given(call)) {
                has_stand_in = true;
                match given {
                    Given::Text(part) => text.push_str(&part),
                    Given::Number(part) => text.push_str(&part.to_string()),
                }
                continue;
            }
            match leaf {
                Leaf::Punct(sign) if sign.char == ',' => {}
                Leaf::Literal(literal) => text.push_str(&text_of(&literal)),
                Leaf::Punct(_) | Leaf::Ident(_) => text.push_str(&leaf.to_string()),
            }
        }
        has_stand_in.then_some(text)
    }

    /// What a call is to be when it panics with a text as it stands: `core`'s
    /// function for that, and the text.
    ///
    /// Needed for the `panic!()` of an `assert!`, since Rust 1.101 (before, it
    /// had its text in it), and for a `panic!("{name}")` before edition 2021.
    pub fn panic_with_text(&self, call: ExprId, args: &[ExprId]) -> Option<(FunctionId, String)> {
        let by: MacroCallId = self.spans.macro_call(call)?;
        let text: String = if args.is_empty() { self.failed_assert(by) } else { self.unformatted(by) }?;
        Some((self.types.interner().lang_items().Panic?, text))
    }

    /// The text of a `panic!("{name}")` before edition 2021: its braces are a
    /// part of it. rust-analyzer goes by the edition of `std`, and formats it.
    ///
    /// `inner`: the macro that a `panic!` or an `assert!` hands its text to.
    fn unformatted(&self, inner: MacroCallId) -> Option<String> {
        let by: MacroCallId = maker(self.db, self.spans.context_of_macro(inner)?)?;
        if !matches!(by.loc(self.db).def.kind, MacroDefKind::BuiltIn(_, BuiltinFnLikeExpander::StdPanic | BuiltinFnLikeExpander::CorePanic | BuiltinFnLikeExpander::Assert)) {
            return None;
        }
        let mut written = self.written_in(inner).iter();
        let Some(TtElement::Leaf(Leaf::Literal(literal))) = written.next() else { return None };
        let is_alone: bool = written.all(|rest| matches!(rest, TtElement::Leaf(Leaf::Punct(sign)) if sign.char == ','));
        let is_text: bool = matches!(literal.kind, LitKind::Str | LitKind::StrRaw(_));
        (is_alone && is_text && self.edition_of_writer(by) < Edition::Edition2021).then(|| text_of(&literal))
    }

    /// The edition of the code that has the call of a macro of `std`, also when
    /// other macros of `std` are in between: `debug_assert!` calls `assert!`.
    fn edition_of_writer(&self, mut call: MacroCallId) -> Edition {
        loop {
            let Some(context) = self.spans.context_of_macro(call) else { return self.spans.edition };
            match maker(self.db, context) {
                Some(outer) if outer.loc(self.db).def.krate.data(self.db).origin.is_lang() => call = outer,
                _ => return context.edition(self.db),
            }
        }
    }

    /// The message of an `assert!` without one of its own. rust-analyzer makes
    /// a `panic!()` of it, with nothing about the condition.
    ///
    /// `panic`: the macro that has the literal "explicit panic", or the call of
    /// a function that says so.
    fn failed_assert(&self, panic: MacroCallId) -> Option<String> {
        let mut call: MacroCallId = panic;
        loop {
            match call.loc(self.db).def.kind {
                MacroDefKind::BuiltIn(_, BuiltinFnLikeExpander::Assert) => break,
                MacroDefKind::Declarative(..)
                | MacroDefKind::BuiltIn(_, BuiltinFnLikeExpander::StdPanic | BuiltinFnLikeExpander::CorePanic) => {
                    call = maker(self.db, self.spans.context_of_macro(call)?)?;
                }
                _ => return None,
            }
        }
        let condition: String = print_tokens(self.written_in(call).token_trees());
        Some(format!("assertion failed: {}", condition.strip_suffix(',').unwrap_or(&condition)))
    }

    /// `module_path!()`: `my_app::pages::home`.
    fn module_path(&self) -> String {
        let mut names: Vec<String> = Vec::new();
        let mut at: Option<ModuleIdLt<'db>> = Some(self.owner.module(self.db));
        while let Some(module) = at {
            let name: Option<Name> = module.name(self.db);
            names.extend(name.map(|name| name.display(self.db, self.spans.edition).to_string()));
            at = module.containing_module(self.db);
        }
        let krate = self.owner.krate(self.db).extra_data(self.db);
        names.extend(krate.display_name.as_ref().map(|name| name.crate_name().to_string().replace('-', "_")));
        names.reverse();
        names.join("::")
    }
}

/// What a literal says, without its quotes.
fn text_of(literal: &tt::Literal) -> String {
    let mut text = String::new();
    match literal.kind {
        LitKind::Str => syntax::unescape::unescape_str(literal.text(), |_, letter| text.extend(letter)),
        LitKind::Char => text.extend(syntax::unescape::unescape_char(literal.text())),
        _ => text.push_str(literal.text()),
    }
    text
}

/// The macro that wrote a token. `None`: a person did.
fn maker(db: &dyn hir_ty::db::HirDatabase, context: SyntaxContext) -> Option<MacroCallId> {
    context.outer_expn(db).map(MacroCallId::from)
}

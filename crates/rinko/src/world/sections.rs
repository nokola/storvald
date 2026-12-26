//! Statics that the source has the linker put into a section of its choice, with
//! `#[link_section = "…"]`.
//!
//! Needed because a system runs the functions in one of these sections before
//! `main`: so a `#[ctor]` runs, and so what `inventory::submit!` has comes into its
//! list. Live code is in no program file. Rinko calls these functions itself
//! (`What::BeforeMain`), and tells of what is in other sections.

use std::ops::ControlFlow;

use base_db::Crate;
use hir_def::expr_store::Body;
use hir_def::nameres::{DefMap, ModuleData, crate_def_map};
use hir_def::signatures::StaticSignature;
use hir_def::src::HasSource;
use hir_def::{AssocItemId, DefWithBodyId, HasModule, Lookup, ModuleDefId, StaticId};
use hir_expand::{AstId, HirFileId, MacroCallId};
use hir_expand::attrs::{AstPathExt, expand_cfg_attr};
use hir_expand::name::Name;
use hir_ty::db::HirDatabase;
use hir_ty::next_solver::{Ty, TyKind};
use rustc_hash::FxHashSet;
use rustc_type_ir::inherent::IntoKind;
use syntax::ast::{self, AstNode, AstToken, HasAttrs, HasName};
use syntax::{NodeOrToken, SyntaxKind, SyntaxNode, SyntaxNodePtr};

use super::World;
use crate::refusal::Refusal;

/// A static for which the source names a section.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InSection {
    pub id: StaticId,
    pub section: String,
    /// It is in the program although no code names it. The others are the first and
    /// the last of a section that a linker puts together.
    pub is_used: bool,
}

/// When a system runs the functions of a section: the smallest first.
type Turn<'a> = (u32, &'a str);

/// Those in a crate, in its functions too: rustc puts all of them into the program,
/// whoever calls the function.
#[salsa::tracked(returns(ref))]
fn in_sections_of(db: &dyn HirDatabase, krate: Crate) -> Vec<InSection> {
    let mut found: Vec<InSection> = Vec::new();
    find_in(db, crate_def_map(db, krate), &mut found);
    found
}

fn find_in(db: &dyn HirDatabase, map: &DefMap, found: &mut Vec<InSection>) {
    for module in modules_in_order(map) {
        for item in module.scope.declarations() {
            match item {
                ModuleDefId::StaticId(id) => {
                    found.extend(in_section(db, id));
                    find_in_body(db, id.into(), id.lookup(db).id, found);
                }
                ModuleDefId::ConstId(id) => find_in_body(db, id.into(), id.lookup(db).id, found),
                ModuleDefId::FunctionId(id) => find_in_body(db, id.into(), id.lookup(db).id, found),
                ModuleDefId::TraitId(id) => find_in_functions(db, &id.trait_items(db).items, found),
                _ => {}
            }
        }
        module.scope.unnamed_consts().for_each(|id| find_in_body(db, id.into(), id.lookup(db).id, found));
        module.scope.impls().for_each(|id| find_in_functions(db, &id.impl_items(db).items, found));
    }
}

/// The modules of a crate or a block, by their names, each after the one it is in.
///
/// Needed because rust-analyzer has them in another order at each start. What runs before
/// `main` would be other code than that of the last start then, and all crates be read.
pub(super) fn modules_in_order(map: &DefMap) -> Vec<&ModuleData> {
    let mut modules: Vec<&ModuleData> = vec![&map[map.root_module_id()]];
    let mut next: usize = 0;
    while let Some(module) = modules.get(next) {
        let mut inner: Vec<(&Name, &ModuleData)> = module.children.iter().map(|(name, id)| (name, &map[*id])).collect();
        inner.sort_by_key(|(name, _)| *name);
        modules.extend(inner.into_iter().map(|(_, module)| module));
        next += 1;
    }
    modules
}

/// Of a trait or an `impl`.
fn find_in_functions(db: &dyn HirDatabase, items: &[(Name, AssocItemId)], found: &mut Vec<InSection>) {
    for (_, item) in items {
        if let AssocItemId::FunctionId(id) = *item {
            find_in_body(db, id.into(), id.lookup(db).id, found);
        }
    }
}

fn find_in_body<N: AstNode>(db: &dyn HirDatabase, body: DefWithBodyId, place: AstId<N>, found: &mut Vec<InSection>) {
    let with_statics: &FxHashSet<SyntaxNodePtr> = with_statics(db, place.file_id);
    if !with_statics.is_empty() && with_statics.contains(&place.file_id.ast_id_map(db).get_erased(place.value.erase())) {
        Body::of(db, body).blocks(db).for_each(|(_, map)| find_in(db, map, found));
    }
}

/// The functions, constants and statics of a file whose body can have such a static in
/// it, in what a macro makes too.
///
/// Needed because rust-analyzer would read all bodies otherwise, after each edit those
/// of the whole crate: that takes longer than all else.
#[salsa::tracked(returns(ref))]
fn with_statics(db: &dyn HirDatabase, file: HirFileId) -> FxHashSet<SyntaxNodePtr> {
    let mut found: FxHashSet<SyntaxNodePtr> = FxHashSet::default();
    for item in file.parse_or_expand(db).descendants().filter_map(ast::Item::cast).filter(can_bring_static) {
        let around = item.syntax().ancestors().skip(1).filter(|one| matches!(one.kind(), SyntaxKind::FN | SyntaxKind::CONST | SyntaxKind::STATIC));
        // Whoever is around one that is known is known.
        around.map(|one| SyntaxNodePtr::new(&one)).take_while(|one| found.insert(*one)).for_each(drop);
    }
    found
}

/// Whether the item is a macro, has one for an attribute, or tells the linker something.
fn can_bring_static(item: &ast::Item) -> bool {
    let is_other = |name: &str| !OF_RUST.contains(&name);
    if let ast::Item::MacroCall(call) = item {
        return call.path().and_then(|path| path.segment()).is_none_or(|name| is_other(&name.to_string()));
    }
    item.attrs().any(|attr| match attr.simple_name() {
        Some(name) if name == "derive" => attr.syntax().descendants_with_tokens().filter_map(|part| part.into_token()).any(|token| token.kind() == SyntaxKind::IDENT && is_other(token.text())),
        name => name.is_none_or(|name| is_other(&name)),
    })
}

/// Macros and attributes that come with Rust and bring no such static.
const OF_RUST: [&str; 58] = [
    "assert", "assert_eq", "assert_ne", "cfg", "column", "compile_error", "concat", "dbg", "debug_assert", "debug_assert_eq", "debug_assert_ne", "env", "eprint", "eprintln", "file", "format", "format_args", "include_bytes", "include_str", "is_x86_feature_detected", "line", "matches",
    "module_path", "option_env", "panic", "print", "println", "ready", "stringify", "thread_local", "todo", "try", "unimplemented", "unreachable", "vec", "write", "writeln",
    // Attributes.
    "allow", "derive", "doc", "expect", "ignore", "inline", "must_use", "no_mangle", "repr", "should_panic", "test", "track_caller",
    // In a `#[derive]`.
    "Clone", "Copy", "Debug", "Default", "Eq", "Hash", "Ord", "PartialEq", "PartialOrd",
];

/// `None`: the source names no section for it.
fn in_section(db: &dyn HirDatabase, id: StaticId) -> Option<InSection> {
    let source = id.lookup(db).source(db).value;
    let (mut section, mut is_used): (Option<String>, bool) = (None, false);
    expand_cfg_attr(source.attrs(), || id.krate(db).cfg_options(db), |meta, _| {
        match &meta {
            ast::Meta::KeyValueMeta(meta) if meta.path().is1("link_section") => section = meta.expr().map(|text| text_of(text.syntax())),
            ast::Meta::KeyValueMeta(meta) if meta.path().is1("link_name") => section = meta.expr().and_then(|text| section_from(&text_of(text.syntax()))),
            ast::Meta::PathMeta(meta) => is_used |= meta.path().is1("used"),
            // `#[used(linker)]`.
            ast::Meta::TokenTreeMeta(meta) => is_used |= meta.path().is1("used"),
            _ => {}
        }
        ControlFlow::<()>::Continue(())
    });
    Some(InSection { id, section: section?, is_used })
}

/// The section that begins or ends where this name is: on Linux and macOS the linker
/// has such names, for code to declare in an `extern` block.
fn section_from(name: &str) -> Option<String> {
    let of_macos = name.strip_prefix("\u{1}section$start$").or_else(|| name.strip_prefix("\u{1}section$end$"));
    let of_linux = || name.strip_prefix("__start_").or_else(|| name.strip_prefix("__stop_"));
    of_macos.map(|section| section.replace('$', ",")).or_else(|| of_linux().map(str::to_string))
}

/// The text in the source, or what `concat!` and `stringify!` make: `#[ctor]` has
/// `concat!(".CRT$XCU", ".", 500)`.
fn text_of(node: &SyntaxNode) -> String {
    let mut text = String::new();
    let mut is_stringified: bool = false;
    for part in node.children_with_tokens() {
        match part {
            NodeOrToken::Node(part) if is_stringified => text.push_str(part.text().to_string().trim_matches(['(', ')'])),
            NodeOrToken::Node(part) => text.push_str(&text_of(&part)),
            NodeOrToken::Token(token) if token.kind() == SyntaxKind::IDENT => is_stringified = token.text() == "stringify",
            NodeOrToken::Token(token) if token.kind() == SyntaxKind::INT_NUMBER => text.push_str(token.text()),
            NodeOrToken::Token(token) => text.extend(ast::String::cast(token).and_then(|text| Some(text.value().ok()?.into_owned()))),
        }
    }
    text
}

/// `None`: the system runs none of this section before `main`.
fn turn_of(section: &str) -> Option<Turn<'_>> {
    if cfg!(windows) {
        let group: &str = section.strip_prefix(".CRT$X")?;
        // C's own first, then those of C++.
        return match group.as_bytes().first()? {
            b'I' => Some((0, group)),
            b'C' => Some((1, group)),
            _ => None,
        };
    }
    if cfg!(target_os = "macos") {
        return section.starts_with("__DATA,__mod_init_func").then_some((0, ""));
    }
    match section.strip_prefix(".init_array")? {
        "" => Some((u32::MAX, "")),
        // The smallest number first.
        number => Some((number.strip_prefix('.')?.parse().ok()?, "")),
    }
}

/// The name under which a linker puts all that is in such sections side by side,
/// for code that goes from the first to the last: so `linkme` makes a slice.
/// `None`: no code can go through this one.
fn gathered_in(section: &str) -> Option<&str> {
    if turn_of(section).is_some() {
        return None;
    }
    if cfg!(windows) {
        // What is behind the `$` says in which order.
        return section.split_once('$').map(|(name, _)| name);
    }
    // The system goes through `.fini_array` when the program ends.
    let has_name = |text: &str| text.chars().all(|one| one.is_ascii_alphanumeric() || one == '_') || text.starts_with(".fini_array");
    let has_ends: bool = if cfg!(target_os = "macos") { section.starts_with("__DATA,") } else { has_name(section) };
    has_ends.then_some(section)
}

impl InSection {
    /// What Rinko can't do that the static is there for (`Refusal::what`). `None`:
    /// Rinko does it, or no code of the program sees whether it is done.
    ///
    /// `beside`: all of the program (`World::in_sections`). Of a section that one of them has the
    /// first or the last of, the code that goes through it says so.
    pub fn refused(&self, world: &World<'_>, beside: &[&InSection]) -> Option<String> {
        if !self.is_used || beside.iter().any(|one| !one.is_used && gathered_in(&one.section) == gathered_in(&self.section)) {
            return None;
        }
        let name = || name_in_source(world.db, self.id);
        if let Some(gathered) = gathered_in(&self.section) {
            return Some(format!("{}: `{}` is missing there", goes_through(gathered), name()));
        }
        let is_run: bool = turn_of(&self.section).is_none() || world.is_run_with_nothing(self.id);
        (!is_run).then(|| format!("`{}` before `main`: only functions without parameters", name()))
    }
}

fn goes_through(gathered: &str) -> String {
    format!("code that goes through the linker section `{gathered}`")
}

impl<'db> World<'db> {
    /// Those of the program's own crate and of the live crates that it uses.
    pub fn in_sections(&self, program: Crate) -> Vec<&'db InSection> {
        program.transitive_deps(self.db).into_iter().filter(|krate| self.is_live(*krate)).flat_map(|krate| in_sections_of(self.db, krate)).collect()
    }

    /// The statics with the functions that a system runs before this program's
    /// `main`, in its order. Within a section no system promises one: here the
    /// program's own come first, and then those of the crates it uses.
    pub fn before_main(&self, program: Crate) -> Vec<StaticId> {
        let all = self.in_sections(program).into_iter().filter(|one| one.is_used);
        let mut found: Vec<(Turn<'_>, StaticId)> = all.filter_map(|one| Some((turn_of(&one.section)?, one.id))).filter(|(_, id)| self.is_run_with_nothing(*id)).collect();
        found.sort_by_key(|(turn, _)| *turn);
        found.into_iter().map(|(_, id)| id).collect()
    }

    /// Whether the static has a function without parameters. Linux gives those of
    /// `.init_array` the program's arguments, and Rinko gives none.
    pub fn is_run_with_nothing(&self, id: StaticId) -> bool {
        let ty: Ty<'db> = self.type_of_static(id);
        matches!(ty.kind(), TyKind::FnPtr(..)) && ty.callable_sig(self.interner()).is_some_and(|sig| sig.skip_binder().inputs().is_empty())
    }

    pub fn type_of_static(&self, id: StaticId) -> Ty<'db> {
        self.db.type_for_static(id).instantiate_identity().skip_norm_wip()
    }

    /// An error: the static is the first or the last of a section, and code goes from
    /// one to the other.
    pub(super) fn refuse_gathered(&self, id: StaticId) -> Result<(), Refusal> {
        // One that is `#[used]` is something in between, and code can name it.
        let end: Option<InSection> = in_section(self.db, id).filter(|one| !one.is_used);
        match end.as_ref().and_then(|end| gathered_in(&end.section)) {
            Some(gathered) => Err(Refusal::anywhere(goes_through(gathered))),
            None => Ok(()),
        }
    }
}

/// What the person who wrote a static calls it. Of one that a macro made: the
/// macro, `submit!`, or what its attribute is on, `start_log` for
/// `#[ctor] fn start_log()`.
pub fn name_in_source(db: &dyn HirDatabase, id: StaticId) -> String {
    let own = || StaticSignature::of(db, id).name.as_str().to_string();
    let mut outermost: Option<MacroCallId> = None;
    let mut next: Option<MacroCallId> = id.lookup(db).id.file_id.macro_file();
    while let Some(call) = next {
        outermost = Some(call);
        next = call.loc(db).kind.file_id().macro_file();
    }
    let Some(call) = outermost else { return own() };
    let item: ast::Item = call.loc(db).to_node_item(db).value;
    let text = |node: Option<&dyn std::fmt::Display>| node.map(ToString::to_string).unwrap_or_default();
    match &item {
        ast::Item::MacroCall(call) => call.path().and_then(|path| path.segment()).map_or_else(own, |name| format!("{name}!")),
        ast::Item::Impl(of) => format!("impl {} for {}", text(of.trait_().as_ref().map(|it| it as _)), text(of.self_ty().as_ref().map(|it| it as _))),
        _ => ast::AnyHasName::cast(item.syntax().clone()).and_then(|item| item.name()).map_or_else(own, |name| name.to_string()),
    }
}

#[cfg(test)]
mod tests {
    use syntax::{Edition, SourceFile};

    use super::*;

    #[test]
    fn a_section_that_a_macro_names_is_known() {
        let name_in = |value: &str| {
            let file = SourceFile::parse(&format!("#[link_section = {value}]\nstatic ONE: u8 = 0;"), Edition::CURRENT).tree();
            let value: ast::Expr = file.syntax().descendants().find_map(ast::Expr::cast).unwrap();
            text_of(value.syntax())
        };
        assert_eq!(name_in("\".CRT$XCU\""), ".CRT$XCU");
        assert_eq!(name_in("concat!(\".init_array\", \".\", 500)"), ".init_array.500");
        assert_eq!(name_in("concat!(\".init_array\", \".\", concat!(stringify!(00), stringify!(50)))"), ".init_array.0050");
    }

    #[test]
    fn linkers_name_the_ends_of_a_section() {
        let names = ["__start_numbers", "__stop_numbers", "\u{1}section$start$__DATA$numbers", "\u{1}section$end$__DATA$numbers", "numbers"];
        assert_eq!(names.map(section_from).map(Option::unwrap_or_default), ["numbers", "numbers", "__DATA,numbers", "__DATA,numbers", ""]);
    }

    #[test]
    fn a_system_runs_some_sections_and_a_linker_gathers_others() {
        let turns = |sections: &[&'static str]| -> Vec<&'static str> {
            let mut found: Vec<(Turn<'static>, &'static str)> = sections.iter().filter_map(|section| Some((turn_of(section)?, *section))).collect();
            found.sort();
            found.into_iter().map(|(_, section)| section).collect()
        };
        let gathered = |sections: &[&'static str]| sections.iter().copied().filter_map(gathered_in).collect::<Vec<&str>>();
        if cfg!(windows) {
            assert_eq!(turns(&[".CRT$XCU", ".CRT$XCB", ".rdata", ".CRT$XIU", ".CRT$XTU", ".init_array"]), [".CRT$XIU", ".CRT$XCB", ".CRT$XCU"]);
            assert_eq!(gathered(&[".CRT$XCU", ".CRT$XTU", ".rdata", ".linkme_ALL$b"]), [".CRT", ".linkme_ALL"]);
        } else if cfg!(target_os = "macos") {
            assert_eq!(turns(&["__DATA,__mod_init_func,mod_init_funcs", "__TEXT,__text"]), ["__DATA,__mod_init_func,mod_init_funcs"]);
            assert_eq!(gathered(&["__DATA,__mod_init_func", "__TEXT,__text", "__DATA,__linkme1"]), ["__DATA,__linkme1"]);
        } else {
            assert_eq!(turns(&[".init_array", ".init_array.200", ".init_array.00099", ".text", ".CRT$XCU"]), [".init_array.00099", ".init_array.200", ".init_array"]);
            assert_eq!(gathered(&[".init_array", ".text.startup", ".fini_array.100", "linkme_ALL"]), [".fini_array.100", "linkme_ALL"]);
        }
    }
}

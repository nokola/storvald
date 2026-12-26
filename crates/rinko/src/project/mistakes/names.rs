//! Names that stand for nothing.
//!
//! rust-analyzer says so of a value in a body, and of a `use`. Of a type that is
//! gone, or of an item of a module, it says what follows from that: "type
//! annotations needed", or nothing at all.

use std::rc::Rc;

use base_db::Crate;
use hir::{DefWithBody, HasContainer, HasSource, Impl, ItemContainer, ModuleDef, PathResolution, Semantics};
use hir_def::DefWithBodyId;
use hir_expand::InFile;
use ide_db::RootDatabase;
use rustc_hash::{FxHashMap, FxHashSet};
use syntax::ast::{self, HasName, PathSegmentKind};
use syntax::{AstNode, SyntaxKind, SyntaxNode, TextRange, WalkEvent};
use vfs::FileId;

use super::super::sources::db_text;

/// A name in the source that stands for nothing.
#[derive(Clone, Debug)]
pub struct Lost {
    pub file: FileId,
    pub range: TextRange,
    /// "no such type in this scope: `Rows`".
    pub text: String,
    /// Whether it is in the body that was asked for, not in something that one
    /// goes by.
    pub is_own: bool,
    /// Whether a `use` brings the name in. What leads nowhere is that one, and it
    /// gets a mistake of its own (`mistakes::of_modules`).
    pub is_of_use: bool,
}

/// Looks for them. What it found in one item it keeps: many mistakes come from
/// the same few.
pub struct Names<'a> {
    db: &'a RootDatabase,
    semantics: Semantics<'a, RootDatabase>,
    live: &'a [Crate],
    looked: FxHashMap<Item, Rc<Looked>>,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Item {
    /// All of it, of a function too.
    Whole(DefWithBody),
    /// Of a function only what a call goes by, and of a trait what stands before
    /// its items.
    Head(ModuleDef),
    Impl(Impl),
}

#[derive(Default)]
struct Looked {
    lost: Vec<Lost>,
    /// The project's items that it names.
    names: Vec<Item>,
}

impl<'a> Names<'a> {
    pub fn new(db: &'a RootDatabase, live: &'a [Crate]) -> Names<'a> {
        Names { db, semantics: Semantics::new(db), live, looked: FxHashMap::default() }
    }

    /// Those of a body, and of the item around it. `is_far`: also of all that these
    /// name, in turn: of the types in its signature, of the fields of those.
    pub fn lost_in(&mut self, body: DefWithBodyId, is_far: bool) -> Vec<Lost> {
        let start: Item = Item::Whole(body.into());
        let mut seen: FxHashSet<Item> = FxHashSet::from_iter([start]);
        let mut waiting: Vec<Item> = vec![start];
        let mut lost: Vec<Lost> = Vec::new();
        while let Some(item) = waiting.pop() {
            let looked: Rc<Looked> = self.looked_at(item);
            lost.extend(looked.lost.iter().map(|one| Lost { is_own: item == start, ..one.clone() }));
            if is_far {
                waiting.extend(looked.names.iter().filter(|name| seen.insert(**name)));
            }
        }
        lost
    }

    /// Those in the first line of an `impl` of the project: `impl Aera for Row`.
    ///
    /// Needed because no code goes by such an `impl`. All that shows is that a type
    /// lacks a trait or a method.
    pub fn lost_in_impls(&mut self) -> Vec<Lost> {
        let all: Vec<Impl> = self.live.iter().flat_map(|krate| Impl::all_in_crate(self.db, (*krate).into())).collect();
        let looked: Vec<Rc<Looked>> = all.into_iter().map(|of| self.looked_at(Item::Impl(of))).collect();
        looked.iter().flat_map(|one| one.lost.iter().map(|one| Lost { is_own: false, ..one.clone() })).collect()
    }

    fn looked_at(&mut self, item: Item) -> Rc<Looked> {
        if let Some(known) = self.looked.get(&item) {
            return known.clone();
        }
        let mut looked = Looked::default();
        if let Some((node, without)) = self.source_of(item) {
            self.look_in(&node, without.as_ref(), &mut looked);
        }
        let function: Option<hir::Function> = match item {
            Item::Whole(DefWithBody::Function(of)) | Item::Head(ModuleDef::Function(of)) => Some(of),
            _ => None,
        };
        if let Some(function) = function {
            match function.container(self.db) {
                ItemContainer::Impl(of) => looked.names.push(Item::Impl(of)),
                ItemContainer::Trait(of) => looked.names.push(Item::Head(of.into())),
                _ => {}
            }
        }
        let looked: Rc<Looked> = Rc::new(looked);
        self.looked.insert(item, looked.clone());
        looked
    }

    /// The source of an item, and which part of that is not looked at.
    fn source_of(&self, item: Item) -> Option<(SyntaxNode, Option<SyntaxNode>)> {
        let whole = |node: SyntaxNode| Some((node, None));
        match item {
            Item::Whole(DefWithBody::Function(of)) => whole(self.node_of(of)?),
            Item::Head(ModuleDef::Function(of)) => {
                let node: ast::Fn = ast::Fn::cast(self.node_of(of)?)?;
                let body: Option<SyntaxNode> = node.body().map(|body| body.syntax().clone());
                Some((node.syntax().clone(), body))
            }
            Item::Whole(DefWithBody::Const(of)) | Item::Head(ModuleDef::Const(of)) => whole(self.node_of(of)?),
            Item::Whole(DefWithBody::Static(of)) | Item::Head(ModuleDef::Static(of)) => whole(self.node_of(of)?),
            Item::Whole(DefWithBody::EnumVariant(of)) => whole(self.node_of(of)?),
            Item::Head(ModuleDef::Adt(of)) => whole(self.node_of(of)?),
            Item::Head(ModuleDef::TypeAlias(of)) => whole(self.node_of(of)?),
            Item::Head(ModuleDef::Trait(of)) => whole(self.node_of(of)?),
            Item::Impl(of) => whole(self.node_of(of)?),
            Item::Head(_) => None,
        }
    }

    /// `None` also for what a macro wrote in the second crate of a file, such as the
    /// library with its tests: rust-analyzer would look for its names in the first.
    fn node_of<D: HasSource<Ast: AstNode>>(&self, of: D) -> Option<SyntaxNode> {
        let InFile { value, file_id } = self.semantics.source(of)?;
        if let Some(call) = file_id.macro_file() {
            let file: FileId = file_id.original_file(self.db).file_id(self.db);
            let first: Crate = self.semantics.file_to_module_def(file)?.krate(self.db).base();
            return (call.loc(self.db).krate == first).then(|| value.syntax().clone());
        }
        Some(value.syntax().clone())
    }

    fn look_in(&self, node: &SyntaxNode, without: Option<&SyntaxNode>, looked: &mut Looked) {
        let mut walk = node.preorder();
        while let Some(event) = walk.next() {
            let WalkEvent::Enter(inner) = event else { continue };
            if inner != *node && (is_left_out(&inner) || Some(&inner) == without) {
                walk.skip_subtree();
            } else if let Some(call) = ast::MacroCall::cast(inner.clone()) {
                if let Some(written) = self.semantics.expand_macro_call(&call) {
                    self.look_in(&written.value, None, looked);
                }
                walk.skip_subtree();
            } else if let Some(call) = ast::MethodCallExpr::cast(inner.clone()) {
                self.note(self.semantics.resolve_method_call(&call).map(ModuleDef::from), looked);
            } else if let Some(path) = ast::Path::cast(inner).filter(|path| path.parent_path().is_none()) {
                self.look_at(&path, looked);
            }
        }
    }

    /// `near::tree::Leaf`: up to the first name that is no module.
    fn look_at(&self, path: &ast::Path, looked: &mut Looked) {
        let mut parts: Vec<ast::Path> = std::iter::successors(Some(path.clone()), ast::Path::qualifier).collect();
        parts.reverse();
        let mut module: Option<ast::Path> = None;
        for part in parts {
            // `<Row as Area>::area`: both names are paths of their own.
            let Some(kind) = part.segment().and_then(|segment| segment.kind()).filter(|kind| !matches!(kind, PathSegmentKind::Type { .. })) else { return };
            match (self.semantics.resolve_path(&part), kind) {
                (Some(PathResolution::Def(ModuleDef::Module(_))), _) => module = Some(part),
                (Some(found), _) => {
                    let whole: Option<PathResolution<'_>> = self.semantics.resolve_path(path);
                    for one in std::iter::once(found).chain(whole) {
                        self.note(item_of(one), looked);
                    }
                    return;
                }
                (None, PathSegmentKind::Name(name)) => {
                    looked.lost.extend(self.lost(&part, &name, module.as_ref()));
                    return;
                }
                (None, _) => return,
            }
        }
    }

    /// Notes an item of the project.
    fn note(&self, item: Option<ModuleDef>, looked: &mut Looked) {
        let Some(item) = item.filter(|item| item.module(self.db).is_some_and(|module| self.live.contains(&module.krate(self.db).base()))) else { return };
        looked.names.push(Item::Head(match item {
            ModuleDef::EnumVariant(of) => hir::Adt::from(of.parent_enum(self.db)).into(),
            other => other,
        }));
    }

    /// `None`: a macro has the name, not the person, or rust-analyzer tells about it.
    fn lost(&self, path: &ast::Path, name: &ast::NameRef, module: Option<&ast::Path>) -> Option<Lost> {
        let around: Option<SyntaxNode> = path.syntax().parent();
        let is_in: SyntaxKind = around.as_ref()?.kind();
        let is_trait: bool = around.and_then(|around| around.parent()).is_some_and(|above| matches!(above.kind(), SyntaxKind::TYPE_BOUND | SyntaxKind::IMPL));
        let kind: &str = match is_in {
            SyntaxKind::PATH_EXPR if module.is_none() => return None,
            SyntaxKind::PATH_TYPE if !is_trait => "type",
            _ => "name",
        };
        let place = self.semantics.original_range_opt(name.syntax())?;
        let file: FileId = place.file_id.file_id(self.db);
        let own: &str = name.text();
        if db_text(self.db, file).get(usize::from(place.range.start())..usize::from(place.range.end())) != Some(own) {
            return None;
        }
        let (text, is_of_use): (String, bool) = match module {
            Some(module) => (format!("no such {kind} in `{}`: `{own}`", module.syntax().text()), false),
            None => (format!("no such {kind} in this scope: `{own}`"), self.is_of_broken_use(file, own)),
        };
        Some(Lost { file, range: place.range, text, is_own: true, is_of_use })
    }

    /// Whether a `use` of the file is for this name, and leads nowhere.
    fn is_of_broken_use(&self, file: FileId, name: &str) -> bool {
        let is_it = |tree: ast::UseTree| {
            let Some(path) = tree.path().filter(|_| tree.use_tree_list().is_none()) else { return false };
            let is_same: bool = match tree.rename() {
                Some(other) => other.name().is_some_and(|other| other.text() == name),
                None => path.segment().and_then(|last| last.name_ref()).is_some_and(|last| last.text() == name),
            };
            is_same && self.semantics.resolve_path(&path).is_none()
        };
        self.semantics.parse_guess_edition(file).syntax().descendants().filter_map(ast::UseTree::cast).any(is_it)
    }
}

/// What an item has in it that is none of its own names, or that is not always
/// part of the program.
fn is_left_out(node: &SyntaxNode) -> bool {
    let kind: SyntaxKind = node.kind();
    let is_other: bool = matches!(kind, SyntaxKind::ATTR | SyntaxKind::VISIBILITY | SyntaxKind::ASSOC_ITEM_LIST) || (ast::Item::can_cast(kind) && kind != SyntaxKind::MACRO_CALL);
    is_other || node.children().filter(|child| child.kind() == SyntaxKind::ATTR).any(|attribute| attribute.text().to_string().contains("cfg"))
}

fn item_of(found: PathResolution<'_>) -> Option<ModuleDef> {
    match found {
        PathResolution::Def(item) => Some(item),
        _ => None,
    }
}

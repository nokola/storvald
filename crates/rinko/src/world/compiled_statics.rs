//! What rustc's symbols call a static of a compiled crate.
//!
//! One in a generic function exists once, whatever the types: so its name has
//! `_` for each type parameter. It says nothing of the block it is in either,
//! and where a function has several of one name, rustc numbers them in the order
//! it comes to them (`Turn`), as it does closures.

use base_db::SourceDatabase;
use hir_def::expr_store::Body;
use hir_def::signatures::{ConstSignature, FunctionSignature, StaticSignature};
use hir_def::{BlockIdLt, ItemContainerId, Lookup, ModuleDefId, StaticId};
use hir_expand::{AstId, HirFileId};
use hir_expand::name::Name;
use syntax::{AstNode, TextRange};

use super::World;
use super::spell::Spelling;

/// The path of one of several items of one name in a function: `run::COUNT`,
/// `run::COUNT#1`.
pub fn numbered(path: String, number: u64) -> String {
    if number == 0 { path } else { format!("{path}#{number}") }
}

/// When rustc comes to an item or a closure: what a file says comes before what the
/// macros in it make, and they come in their order. A step for each macro it is made
/// by, and one in the last one's text.
pub(super) type Turn = Vec<(IsMacro, u32)>;
type IsMacro = bool;

impl<'db> World<'db> {
    /// The static's path as `symbols::write_names` has it.
    pub(super) fn compiled_static_name(&self, id: StaticId) -> String {
        numbered(self.spelled(Spelling::Static, |to| to.static_(id)), self.static_number(id))
    }

    /// How many items of its name rustc comes to before it, in the function,
    /// closure or constant around it.
    fn static_number(&self, id: StaticId) -> u64 {
        let db = self.db;
        let ItemContainerId::ModuleId(module) = id.lookup(db).container else { return 0 };
        let Some(block) = module.block(db).filter(|_| module.name(db).is_none()) else { return 0 };
        let Some(owner) = self.owner_of_block(block) else { return 0 };
        let places = self.places(owner.into());
        let is_beside = |other: BlockIdLt<'_>| places.around(other) == places.around(block);
        let own: Turn = turn_of(db, id.lookup(db).id);
        let name: &Name = &StaticSignature::of(db, id).name;
        let blocks = Body::of(db, owner).blocks(db).filter(|(other, _)| is_beside(*other));
        let items = blocks.flat_map(|(_, map)| map[map.root_module_id()].scope.declarations());
        let before = items.filter_map(|item| turn_of_value(db, item, name)).filter(|turn| *turn < own);
        before.count() as u64
    }
}

/// `None`: it has another name, or rustc numbers it apart from statics.
fn turn_of_value(db: &dyn SourceDatabase, item: ModuleDefId, name: &Name) -> Option<Turn> {
    match item {
        ModuleDefId::StaticId(id) => (StaticSignature::of(db, id).name == *name).then(|| turn_of(db, id.lookup(db).id)),
        ModuleDefId::ConstId(id) => (ConstSignature::of(db, id).name.as_ref() == Some(name)).then(|| turn_of(db, id.lookup(db).id)),
        ModuleDefId::FunctionId(id) => (FunctionSignature::of(db, id).name == *name).then(|| turn_of(db, id.lookup(db).id)),
        _ => None,
    }
}

fn turn_of<N: AstNode>(db: &dyn SourceDatabase, item: AstId<N>) -> Turn {
    turn_at(db, item.file_id, item.to_ptr(db).text_range())
}

pub(super) fn turn_at(db: &dyn SourceDatabase, mut file: HirFileId, range: TextRange) -> Turn {
    let mut turn: Turn = vec![(false, range.start().into())];
    while let Some(call) = file.macro_file() {
        let call = call.call_node(db);
        turn.push((true, call.value.text_range().start().into()));
        file = call.file_id;
    }
    turn.reverse();
    turn
}

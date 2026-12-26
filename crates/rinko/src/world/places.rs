//! Where in a body something is, as rustc writes it in a symbol: `{closure#1}`
//! for what is in the second closure, `{K#0}` for a `const { … }`.

use base_db::SourceDatabase;
use hir_def::{BlockId, BlockIdLt, ExpressionStoreOwnerId};
use hir_def::expr_store::ExpressionStore;
use hir_def::hir::{Expr, ExprId};
use rustc_hash::FxHashMap;

use super::compiled_statics::{Turn, turn_at};

/// The parts of a body that have a name of their own in symbols.
#[derive(Default)]
pub(super) struct Places {
    /// The closures and `const`s: `::{K#0}::{closure#1}`.
    names: FxHashMap<ExprId, String>,
    /// The blocks with items of their own, and what is around each. In the
    /// order of the source where they are not in one another.
    blocks: Vec<(BlockId, String)>,
}

impl Places {
    pub fn of(db: &dyn SourceDatabase, owner: ExpressionStoreOwnerId) -> Places {
        let store: &ExpressionStore = ExpressionStore::of(db, owner);
        let mut parents: FxHashMap<ExprId, ExprId> = FxHashMap::default();
        for (id, _) in store.exprs() {
            store.walk_child_exprs(id, |child| _ = parents.insert(child, id));
        }
        let around = |of: ExprId| -> Option<ExprId> { std::iter::successors(parents.get(&of), |id| parents.get(id)).copied().find(|id| kind_of(&store[*id]).is_some()) };
        // One that the source has none of is around all others.
        let turn_of = |id: ExprId| -> Option<Turn> {
            let written = ExpressionStore::with_source_map(db, owner).1.expr_syntax(id).ok()?;
            Some(turn_at(db, written.file_id, written.value.text_range()))
        };
        let mut named: Vec<(ExprId, &str)> = store.exprs().filter_map(|(id, expr)| Some((id, kind_of(expr)?))).collect();
        named.sort_by_cached_key(|(id, _)| turn_of(*id));
        // Each is numbered among those of its kind right inside the same one.
        let mut counts: FxHashMap<(Option<ExprId>, &str), usize> = FxHashMap::default();
        let mut parts: FxHashMap<ExprId, (Option<ExprId>, String)> = FxHashMap::default();
        for (id, kind) in named {
            let count: &mut usize = counts.entry((around(id), kind)).or_default();
            parts.insert(id, (around(id), format!("::{{{kind}#{count}}}")));
            *count += 1;
        }
        let name = |of: Option<ExprId>| -> String {
            let mut names: Vec<&str> = std::iter::successors(of.and_then(|id| parts.get(&id)), |(around, _)| parts.get(&(*around)?)).map(|(_, name)| name.as_str()).collect();
            names.reverse();
            names.concat()
        };
        let blocks = store.exprs().filter_map(|(id, expr)| match expr {
            Expr::Block { id: Some(block), .. } => Some((*block, name(around(id)))),
            _ => None,
        });
        Places { blocks: blocks.collect(), names: parts.keys().map(|id| (*id, name(Some(*id)))).collect() }
    }

    pub fn of_closure(&self, id: ExprId) -> &str {
        self.names.get(&id).map_or("", String::as_str)
    }

    /// The closures and `const`s a block is in.
    pub fn around(&self, id: BlockIdLt<'_>) -> &str {
        self.blocks.iter().find(|(one, _)| *one == id).map_or("", |(_, place)| place)
    }

    /// Two blocks in one place may each have an item `inner`: all but the
    /// first are numbered.
    pub fn of_block(&self, id: BlockIdLt<'_>) -> String {
        let at: usize = self.blocks.iter().position(|(one, _)| *one == id).unwrap_or_default();
        let place: &str = self.around(id);
        let before: usize = self.blocks[..at].iter().filter(|(_, other)| other == place).count();
        match before {
            0 => place.to_string(),
            _ => format!("{place}::{{block#{before}}}"),
        }
    }
}

fn kind_of(expr: &Expr) -> Option<&'static str> {
    match expr {
        Expr::Closure { .. } => Some("closure"),
        Expr::Const(_) => Some("K"),
        _ => None,
    }
}

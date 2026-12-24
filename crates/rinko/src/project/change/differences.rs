//! What is different between two digests of a file.

use std::collections::BTreeSet;

use rustc_hash::{FxHashMap, FxHashSet};
use span::ErasedFileAstId;
use syntax::SyntaxKind;

use super::{BlockDigest, Digest, Key, Seen, These};

/// Traits that change what code does which has no name of theirs in it.
const TRAITS_WITHOUT_A_NAME: [&str; 7] = ["Drop", "Copy", "Send", "Sync", "Unpin", "UnwindSafe", "RefUnwindSafe"];

impl Digest {
    /// What is different in `new`. `None`: that can be anything.
    pub fn changed(&self, new: &Digest) -> Option<These> {
        if self.outside != new.outside || !self.has_ids_of(new) {
            return None;
        }
        let mut these = These::default();
        let together: FxHashSet<u64> = these.add_items(self, new)?;
        these.add_imports(self, new)?;
        these.add_functions(self, new, &together)?;
        these.add_constants(self, new, &together);
        these.add_types(self, new);
        Some(these)
    }

    /// Whether rust-analyzer calls all that is in both what it called it before,
    /// and nothing what it called something else.
    ///
    /// Needed because the id has 16 bits for the name and the place: with 100
    /// functions in a file, one file in thirteen has two with the same ones. They
    /// are then told apart by their order, which a new function can change. So are
    /// two `impl Game`, and all that is in them has another id with them.
    fn has_ids_of(&self, new: &Digest) -> bool {
        let keys: FxHashMap<ErasedFileAstId, &Key> = self.named.iter().map(|one| (one.id, &one.key)).collect();
        // What is inside of functions has no name here.
        let ids: FxHashMap<&Key, ErasedFileAstId> = self.named.iter().filter(|one| !one.key.name.is_empty()).map(|one| (&one.key, one.id)).collect();
        new.named.iter().all(|one| keys.get(&one.id).is_none_or(|key| **key == one.key) && ids.get(&one.key).is_none_or(|id| *id == one.id))
    }
}

impl These {
    /// Types, statics, traits and `impl`s that are new or gone. Returns
    /// `Key::around` of what is in the `impl`s that came or went with their type:
    /// all of that is new or gone too.
    fn add_items(&mut self, old: &Digest, new: &Digest) -> Option<FxHashSet<u64>> {
        let types = Difference::of(&old.types, &new.types, |one| &one.key);
        let statics = Difference::of(&old.statics, &new.statics, |one| &one.key);
        let blocks = Difference::of(&old.blocks, &new.blocks, |one| &one.key);
        let has_other_head: bool = types.same.iter().any(|(_, old, new)| old.head != new.head) || statics.same.iter().any(|(_, old, new)| old.head != new.head);
        if has_other_head || blocks.same.iter().any(|(_, old, new)| old.rest != new.rest) || types.other().any(|one| one.has_macro) {
            return None;
        }
        self.new_names = types.other().map(|one| &one.key).chain(statics.other().map(|one| &one.key)).map(|key| key.name.clone()).collect();
        self.new_names.extend(blocks.other().filter(|one| one.key.kind == SyntaxKind::TRAIT).map(|one| one.of.clone()));
        let (together, others): (Vec<&BlockDigest>, Vec<&BlockDigest>) = blocks.other().partition(|one| self.new_names.contains(&one.of));
        let together: FxHashSet<u64> = together.into_iter().map(|one| one.inside).collect();
        for one in others.into_iter().filter(|one| !together.contains(&one.inside)) {
            let Some(given) = &one.given else { continue };
            // One that is gone has no place in the new source.
            let at: usize = blocks.new.iter().find(|(_, new)| new.key == one.key)?.0;
            if TRAITS_WITHOUT_A_NAME.contains(&given.as_str()) {
                return None;
            }
            self.impls.push(at);
        }
        Some(together)
    }

    fn add_imports(&mut self, old: &Digest, new: &Digest) -> Option<()> {
        self.imports = old.imports.symmetric_difference(&new.imports).map(|import| (import.name.clone(), import.path.clone())).collect();
        // Something else has the name that did not change with it.
        let is_named = |name: &String| old.names_outside.contains(name) && new.names_outside.contains(name);
        (!self.imports.iter().map(|(name, _)| name).chain(&self.new_names).any(is_named)).then_some(())
    }

    fn add_functions(&mut self, old: &Digest, new: &Digest, together: &FxHashSet<u64>) -> Option<()> {
        let functions = Difference::of(&old.functions, &new.functions, |one| &one.key);
        for one in functions.other().filter(|one| !together.contains(&one.key.around)) {
            let names: &mut BTreeSet<String> = match one.seen {
                _ if one.is_for_trait => &mut self.trait_names,
                Seen::Value => &mut self.names,
                Seen::Nothing | Seen::Type => &mut self.function_names,
            };
            names.insert(one.key.name.clone());
        }
        self.functions = functions.new.iter().map(|(at, _)| *at).collect();
        for (at, old, new) in functions.same.into_iter().filter(|(_, old, new)| old != new) {
            let (has_other_head, has_other_body): (bool, bool) = (new.head != old.head, new.body != old.body);
            if has_other_head && new.is_for_trait {
                return None;
            }
            let name: String = new.key.name.clone();
            if has_other_head && (new.seen == Seen::Value || old.seen == Seen::Value) || (new.seen == Seen::Type && new.is_for_trait && has_other_body) {
                self.names.insert(name);
            } else if new.found_by != old.found_by {
                self.function_names.insert(name);
            } else if has_other_head || (new.seen == Seen::Type && has_other_body) {
                self.called.push(at);
            } else if new.seen == Seen::Value && has_other_body {
                self.value_names.insert(name);
            }
            self.functions.push(at);
        }
        self.functions.sort_unstable();
        Some(())
    }

    fn add_constants(&mut self, old: &Digest, new: &Digest, together: &FxHashSet<u64>) {
        let constants = Difference::of(&old.constants, &new.constants, |one| &one.key);
        self.names.extend(constants.other().filter(|one| !together.contains(&one.key.around)).map(|one| one.key.name.clone()));
        self.constants = constants.new.iter().map(|(at, _)| *at).collect();
        for (at, old, new) in constants.same.into_iter().filter(|(_, old, new)| old != new) {
            let names: &mut BTreeSet<String> = if old.head != new.head { &mut self.names } else { &mut self.value_names };
            names.insert(new.key.name.clone());
            self.constants.push(at);
        }
        self.constants.sort_unstable();
        let statics = Difference::of(&old.statics, &new.statics, |one| &one.key);
        self.statics = statics.same.iter().filter(|(_, old, new)| old != new).map(|(at, ..)| *at).collect();
    }

    fn add_types(&mut self, old: &Digest, new: &Digest) {
        let types = Difference::of(&old.types, &new.types, |one| &one.key);
        for (at, old, new) in types.same.into_iter().filter(|(_, old, new)| old != new) {
            self.types.push(at);
            self.type_names.insert(new.key.name.clone());
            self.variants.extend(old.variants.symmetric_difference(&new.variants).map(|name| (new.key.name.clone(), name.clone())));
        }
    }
}

/// Two lists side by side, in whatever order each is.
struct Difference<'a, T> {
    /// By place in the new list.
    same: Vec<(usize, &'a T, &'a T)>,
    new: Vec<(usize, &'a T)>,
    gone: Vec<&'a T>,
}

impl<'a, T> Difference<'a, T> {
    fn of(old: &'a [T], new: &'a [T], key: fn(&T) -> &Key) -> Difference<'a, T> {
        let mut left: FxHashMap<&Key, &T> = old.iter().map(|one| (key(one), one)).collect();
        let mut found = Difference { same: Vec::new(), new: Vec::new(), gone: Vec::new() };
        for (at, one) in new.iter().enumerate() {
            match left.remove(key(one)) {
                Some(old) => found.same.push((at, old, one)),
                None => found.new.push((at, one)),
            }
        }
        found.gone = left.into_values().collect();
        found
    }

    /// Those that only one of them has.
    fn other(&self) -> impl Iterator<Item = &'a T> {
        self.new.iter().map(|(_, one)| *one).chain(self.gone.iter().copied())
    }
}

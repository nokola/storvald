//! The functions that make a new value of an old one.

use base_db::Crate;
use hir_def::item_tree::FieldsShape;
use hir_ty::next_solver::{Ty, TyKind};
use rustc_hash::FxHashMap;
use rustc_type_ir::inherent::IntoKind;

use super::changed::{Changed, live_crates_in};
use super::containers::Container;
use super::names::{Names, Side};
use super::{Edit, GiveUp, shared};
use crate::world::{Definition, DefinitionKind, Field, LiveType, Variant};

const DEFAULT: &str = "::core::default::Default::default()";

/// What goes into one crate's `OLD_MODULE`.
#[derive(Default)]
pub struct Source {
    pub functions: Vec<String>,
    /// A line for each type a framework may hold: has it converted.
    pub calls: Vec<String>,
    /// Whether an `Rc` or an `Arc` is among what the functions convert.
    pub has_shared: bool,
}

pub struct Functions<'a, 'db> {
    edit: &'a Edit<'a, 'db>,
    changed: &'a Changed<'a, 'db>,
    pub names: Names<'a, 'db>,
    /// By the old and the new type: the crate it is in, and its name.
    known: FxHashMap<(Ty<'db>, Ty<'db>), (Crate, String)>,
    /// By place in `Edit::live`.
    pub sources: Vec<Source>,
}

type Done<T> = Result<T, GiveUp>;

impl<'a, 'db> Functions<'a, 'db> {
    pub fn new(edit: &'a Edit<'a, 'db>, changed: &'a Changed<'a, 'db>) -> Functions<'a, 'db> {
        Functions { edit, changed, names: Names::new(edit, changed), known: FxHashMap::default(), sources: edit.live.iter().map(|_| Source::default()).collect() }
    }

    pub fn source(&mut self, krate: Crate) -> &mut Source {
        let at: usize = self.edit.live.iter().position(|one| *one == krate).expect("the project's types are of its own crates");
        &mut self.sources[at]
    }

    /// The expression of the new value, where `value` is the old one's.
    /// `None`: the two types have nothing to do with each other.
    fn converted(&mut self, old: Ty<'db>, new: Ty<'db>, value: &str, from: Crate) -> Done<Option<String>> {
        let has_changed: bool = self.changed.is_in(old);
        if old == new && !has_changed {
            return Ok(Some(value.to_string()));
        }
        if let Some(text) = number(old, new, value) {
            return Ok(Some(text));
        }
        if self.is_same_type(old, new) {
            return Ok(Some(format!("{}({value})", self.of_own_type(old, new, from)?)));
        }
        let (old_kind, new_kind) = (Container::of(self.edit.world, old), Container::of(self.edit.world, new));
        if let (Some(old_kind), Some(new_kind)) = (old_kind, new_kind)
            && let Some(name) = self.of_container((old, old_kind), (new, new_kind), from)?
        {
            return Ok(Some(format!("{name}({value})")));
        }
        if let (TyKind::Tuple(old_items), TyKind::Tuple(new_items)) = (old.kind(), new.kind())
            && let Some(name) = self.of_tuple(old, new, (old_items.as_slice(), new_items.as_slice()), from)?
        {
            return Ok(Some(format!("{name}({value})")));
        }
        if has_changed && old_kind.is_none() && is_alike(old, new) {
            return Err(GiveUp::new(format!("Rinko can't make a new `{}` of an old one", self.edit.world.type_name(new))));
        }
        // A value that is now behind something: `Enemy` as `Option<Enemy>`.
        if let Some((item, make)) = new_kind.and_then(Container::with_one)
            && let Some(inner) = self.converted(old, item, value, from)?
        {
            let new: String = self.names.text(new, Side::Now, from)?;
            return Ok(Some(format!("<{new}>::{make}({inner})")));
        }
        let is_text: bool = matches!(old.kind(), TyKind::Ref(_, to, _) if matches!(to.kind(), TyKind::Str)) && self.edit.world.type_name(new) == "alloc::string::String";
        Ok(is_text.then(|| format!("::std::string::String::from({value})")))
    }

    /// A struct or an enum of the project before and after the edit.
    fn is_same_type(&self, old: Ty<'db>, new: Ty<'db>) -> bool {
        let (TyKind::Adt(old_adt, _), TyKind::Adt(new_adt, _)) = (old.kind(), new.kind()) else { return false };
        let world = self.edit.world;
        self.changed.before(old).is_some() && world.is_live_adt(new) && (old_adt.def_id() == new_adt.def_id() || self.is_renamed(old, new))
    }

    /// A new name in the same place, where the old one is gone, and the two
    /// have a variant or a field in common. Or the same name in a file that was
    /// renamed.
    fn is_renamed(&self, old: Ty<'db>, new: Ty<'db>) -> bool {
        let (Some(before), Some(now)) = (self.changed.before(old), self.edit.world.definition(new)) else { return false };
        let is_new: bool = !self.edit.before.values().any(|one| one.definition.id == now.id);
        let names = |of: &Definition<'db>| -> Vec<String> {
            let fields = of.variants.iter().filter(|variant| variant.name.is_empty()).flat_map(|variant| &variant.fields).map(|field| field.name.clone());
            fields.chain(of.variants.iter().map(|variant| variant.name.clone()).filter(|name| !name.is_empty())).collect()
        };
        let old_names: Vec<String> = names(&before.definition);
        let has_its_name = || before.name == self.edit.world.type_name(new);
        self.changed.is_gone(old) && is_new && before.definition.kind == now.kind && (names(&now).iter().any(|name| old_names.contains(name)) || has_its_name())
    }

    fn new_type(&mut self, ty: Ty<'db>, from: Crate) -> Done<String> {
        Ok(self.names.text(ty, Side::Now, from)?)
    }

    // ---- where a function goes

    /// The function's name as `from` calls it. Written once for each pair of
    /// types, in the crate whose types they are: two crates that share an `Rc`
    /// then agree on what is new in its place.
    fn call(&self, of: &(Crate, String), from: Crate) -> Done<String> {
        Ok(self.names.in_old_module(&of.1, of.0, from)?)
    }

    fn home(&self, old: Ty<'db>, new: Ty<'db>, from: Crate) -> Crate {
        let mut crates: Vec<Crate> = Vec::new();
        live_crates_in(self.edit.world, old, &mut crates);
        live_crates_in(self.edit.world, new, &mut crates);
        if let [only] = crates.as_slice() { *only } else { from }
    }

    fn name_for(&mut self, old: Ty<'db>, new: Ty<'db>, home: Crate) -> (Crate, String) {
        let name = (home, format!("from_{}", self.known.len()));
        self.known.insert((old, new), name.clone());
        name
    }

    fn write(&mut self, name: &(Crate, String), old: Ty<'db>, new: Ty<'db>, body: &str) -> Done<()> {
        let old: String = self.names.text(old, Side::Before, name.0)?;
        let new: String = self.new_type(new, name.0)?;
        self.source(name.0).functions.push(format!("pub fn {}(old: {old}) -> {new} {{\n    {}\n}}\n", name.1, body.replace('\n', "\n    ")));
        Ok(())
    }

    /// Writes a function whose body is known. What `from` calls it by.
    fn finished(&mut self, old: Ty<'db>, new: Ty<'db>, home: Crate, body: &str, from: Crate) -> Done<String> {
        // What is in it may have needed the same one: a node with an `Rc` of
        // another node.
        if !self.known.contains_key(&(old, new)) {
            let name = self.name_for(old, new, home);
            self.write(&name, old, new, body)?;
        }
        self.call(&self.known[&(old, new)], from)
    }

    // ---- structs and enums of the project

    /// The function that converts it, as `from` calls it.
    pub fn of_own_type(&mut self, old: Ty<'db>, new: Ty<'db>, from: Crate) -> Done<String> {
        if let Some(known) = self.known.get(&(old, new)) {
            return self.call(known, from);
        }
        let world = self.edit.world;
        let name = || world.type_name(new);
        let before: &'a Definition<'db> = &self.changed.before(old).ok_or_else(|| GiveUp::new("the old type is not known any more"))?.definition;
        let now: Definition<'db> = world.definition(new).ok_or_else(|| GiveUp::new(format!("`{}` does not compile", name())))?;
        // Known before its body is: a list of itself may be in it.
        let own = self.name_for(old, new, now.krate);
        let path: String = self.names.live_path(now.id, own.0)?;
        let body: String = match (before.kind, now.kind) {
            (DefinitionKind::Struct, DefinitionKind::Struct) => {
                let from_old = |field: &Field<'db>| format!("old.{}", field.name);
                let fields: String = self.fields(&before.variants[0], &now.variants[0], &from_old, &name(), own.0)?;
                format!("{path} {{ {fields}}}")
            }
            (DefinitionKind::Enum, DefinitionKind::Enum) => self.of_enum(old, before, new, &now, &path, own.0)?,
            (DefinitionKind::Union, _) | (_, DefinitionKind::Union) => return Err(GiveUp::new(format!("`{}` is a union", name()))),
            _ if self.has_default(new) => DEFAULT.to_string(),
            _ => return Err(GiveUp::new(format!("`{}` is another kind of type now, and has no `Default`", name()))),
        };
        self.write(&own, old, new, &body)?;
        self.call(&own, from)
    }

    /// `name: old.name, armor: Default::default(), `. `value`: the expression
    /// of an old field.
    fn fields(&mut self, old: &Variant<'db>, new: &Variant<'db>, value: &dyn Fn(&Field<'db>) -> String, of: &str, from: Crate) -> Done<String> {
        let mut text = String::new();
        for field in &new.fields {
            let before: Option<&Field<'db>> = old.fields.iter().find(|one| one.name == field.name);
            let place = |why: GiveUp| why.at(&field.name, of);
            let converted: Option<String> = match before {
                Some(before) => self.converted(before.ty, field.ty, &value(before), from).map_err(place)?,
                None => None,
            };
            let value: String = match converted {
                Some(converted) => converted,
                None if self.has_default(field.ty) => DEFAULT.to_string(),
                None => return Err(place(GiveUp::new(format!("`{}` has no `Default`", self.edit.world.type_name(field.ty))))),
            };
            text.push_str(&format!("{}: {value}, ", field.name));
        }
        Ok(text)
    }

    /// `match old { … }`, variant by variant.
    fn of_enum(&mut self, old: Ty<'db>, before: &Definition<'db>, new: Ty<'db>, now: &Definition<'db>, path: &str, from: Crate) -> Done<String> {
        let copy: String = self.names.text(old, Side::Before, from)?;
        let mut arms = String::new();
        for variant in &before.variants {
            let found: Option<&Variant<'db>> = now.variants.iter().find(|one| one.name == variant.name);
            let arm: String = match found {
                Some(found) => {
                    let place = |field: &Field<'db>| variant.fields.iter().position(|one| one.name == field.name).unwrap_or_default();
                    let used = variant.fields.iter().filter(|field| found.fields.iter().any(|one| one.name == field.name));
                    let parts: String = used.map(|field| format!("{}: a{}, ", field.name, place(field))).collect();
                    let of: String = format!("{}::{}", self.edit.world.type_name(new), variant.name);
                    let fields: String = self.fields(variant, found, &|field| format!("a{}", place(field)), &of, from)?;
                    format!("{copy}::{} {{ {parts}.. }} => {path}::{} {{ {fields}}}", variant.name, found.name)
                }
                None if self.has_default(new) => format!("{copy}::{} {{ .. }} => {DEFAULT}", variant.name),
                None => format!("{copy}::{} {{ .. }} => panic!(\"a value is `{}::{}`, which is gone\")", variant.name, self.edit.world.type_name(new), variant.name),
            };
            arms.push_str(&format!("    {arm},\n"));
        }
        Ok(format!("match old {{\n{arms}}}"))
    }

    pub fn has_default(&self, ty: Ty<'db>) -> bool {
        let world = self.edit.world;
        world.lang_items().Default.is_some_and(|id| hir_ty::traits::implements_trait_unique(ty, world.db, world.env, id))
    }

    // ---- types with others in them

    /// `None`: what is in the one can't become what is in the other.
    fn of_container(&mut self, old: (Ty<'db>, Container<'db>), new: (Ty<'db>, Container<'db>), from: Crate) -> Done<Option<String>> {
        if let Some(known) = self.known.get(&(old.0, new.0)) {
            return self.call(known, from).map(Some);
        }
        let home: Crate = self.home(old.0, new.0, from);
        let made: String = format!("<{}>", self.new_type(new.0, home)?);
        let body: Option<String> = match (old.1, new.1) {
            (Container::Option(old), Container::Option(new)) => self.converted(old, new, "item", home)?.map(|item| format!("match old {{\n    Some(item) => Some({item}),\n    None => None,\n}}")),
            (Container::Result(old, old_error), Container::Result(new, new_error)) => {
                let (item, error) = (self.converted(old, new, "item", home)?, self.converted(old_error, new_error, "error", home)?);
                item.zip(error).map(|(item, error)| format!("match old {{\n    Ok(item) => Ok({item}),\n    Err(error) => Err({error}),\n}}"))
            }
            (Container::Box(old), Container::Box(new)) => self.converted(old, new, "*old", home)?.map(|item| format!("{made}::new({item})")),
            (Container::BoxedSlice(old), Container::BoxedSlice(new)) => self.converted(old, new, "item", home)?.map(|item| format!("let old = old.into_vec();\nlet mut new = ::std::vec::Vec::with_capacity(old.len());\nfor item in old {{\n    new.push({item});\n}}\nnew.into_boxed_slice()")),
            (Container::List { item: old, .. } | Container::Array { item: old, .. } | Container::BoxedSlice(old), Container::List { item: item_type, new, add }) => {
                self.converted(old, item_type, "item", home)?.map(|item| format!("let mut new = {made}::{new};\nfor item in old {{\n    new.{add}({item});\n}}\nnew"))
            }
            (Container::Map { key: old_key, value: old_value, .. }, Container::Map { key: new_key, value: new_value, new }) => {
                let (key, value) = (self.converted(old_key, new_key, "key", home)?, self.converted(old_value, new_value, "value", home)?);
                key.zip(value).map(|(key, value)| format!("let mut new = {made}::{new};\nfor (key, value) in old {{\n    new.insert({key}, {value});\n}}\nnew"))
            }
            (Container::Around { item: old, out }, Container::Around { item: new, .. }) => self.converted(old, new, out, home)?.map(|item| format!("{made}::new({item})")),
            (Container::Once(old), Container::Once(new)) => self.converted(old, new, "item", home)?.map(|item| format!("match old.into_inner() {{\n    Some(item) => {made}::from({item}),\n    None => {made}::new(),\n}}")),
            (Container::Array { item: old, count: old_count }, Container::Array { item: new, count: new_count }) => self.of_array((old, old_count), (new, new_count), home)?,
            (Container::Marker, Container::Marker) => Some("::core::marker::PhantomData".to_string()),
            (Container::Shared { item: old, kind }, Container::Shared { item: new, kind: new_kind }) if kind == new_kind => self.of_shared(old, new, kind, false, home)?,
            (Container::Weak { item: old, kind }, Container::Weak { item: new, kind: new_kind }) if kind == new_kind => self.of_shared(old, new, kind, true, home)?,
            _ => None,
        };
        body.map(|body| self.finished(old.0, new.0, home, &body, from)).transpose()
    }

    fn of_array(&mut self, old: (Ty<'db>, u64), new: (Ty<'db>, u64), from: Crate) -> Done<Option<String>> {
        let Some(item) = self.converted(old.0, new.0, "item", from)? else { return Ok(None) };
        if old.1 == new.1 {
            return Ok(Some(format!("old.map(|item| {item})")));
        }
        let more: &str = match new.1 > old.1 {
            true if !self.has_default(new.0) => return Ok(None),
            true => DEFAULT,
            false => "::core::panic!()",
        };
        Ok(Some(format!("let mut old = ::core::iter::IntoIterator::into_iter(old);\n::core::array::from_fn(|_| match old.next() {{\n    Some(item) => {item},\n    None => {more},\n}})")))
    }

    fn of_shared(&mut self, old: Ty<'db>, new: Ty<'db>, kind: &'static str, is_weak: bool, home: Crate) -> Done<Option<String>> {
        let Some(item) = self.converted(old, new, "old", home)? else { return Ok(None) };
        let old: String = self.names.text(old, Side::Before, home)?;
        let new: String = self.new_type(new, home)?;
        self.source(home).has_shared = true;
        Ok(Some(shared::body(kind, &old, &new, &item, is_weak)))
    }

    fn of_tuple(&mut self, old: Ty<'db>, new: Ty<'db>, items: (&[Ty<'db>], &[Ty<'db>]), from: Crate) -> Done<Option<String>> {
        if let Some(known) = self.known.get(&(old, new)) {
            return self.call(known, from).map(Some);
        }
        if items.0.len() != items.1.len() {
            return Ok(None);
        }
        let home: Crate = self.home(old, new, from);
        let mut text = String::new();
        for (at, (old, new)) in items.0.iter().zip(items.1).enumerate() {
            let Some(item) = self.converted(*old, *new, &format!("old.{at}"), home)? else { return Ok(None) };
            text.push_str(&format!("{item}, "));
        }
        self.finished(old, new, home, &format!("({text})"), from).map(Some)
    }

    // ---- the old types

    /// The copies of all old types that source names by now.
    pub fn copies(&mut self) -> Done<Vec<(Crate, String)>> {
        let mut found: Vec<(Crate, String)> = Vec::new();
        // One can name the next.
        while let Some((ty, name)) = self.names.copies.get(found.len()).cloned() {
            let of: &'a LiveType<'db> = self.changed.before(ty).expect("a copy is of a known type");
            let text: String = self.copy(&of.definition, &name).map_err(|why| GiveUp::new(format!("the old `{}` can't be written down: {}", of.name, why.what)))?;
            found.push((of.definition.krate, text));
        }
        Ok(found)
    }

    fn copy(&mut self, of: &Definition<'db>, name: &str) -> Done<String> {
        let repr: String = if of.repr.is_empty() { String::new() } else { format!("{}\n", of.repr) };
        Ok(match of.kind {
            DefinitionKind::Enum => {
                let mut variants = String::new();
                for variant in &of.variants {
                    let number: String = variant.number.map(|number| format!(" = {number}")).unwrap_or_default();
                    variants.push_str(&format!("    {}{}{number},\n", variant.name, self.copied_fields(variant, "", of.krate)?));
                }
                format!("{repr}pub enum {name} {{\n{variants}}}\n")
            }
            DefinitionKind::Union => format!("{repr}pub union {name}{}\n", self.copied_fields(&of.variants[0], "pub ", of.krate)?),
            DefinitionKind::Struct => {
                let end: &str = if of.variants[0].form == FieldsShape::Record { "" } else { ";" };
                format!("{repr}pub struct {name}{}{end}\n", self.copied_fields(&of.variants[0], "pub ", of.krate)?)
            }
        })
    }

    fn copied_fields(&mut self, of: &Variant<'db>, visibility: &str, from: Crate) -> Done<String> {
        let is_named: bool = of.form == FieldsShape::Record;
        let mut fields: Vec<String> = Vec::new();
        for field in &of.fields {
            let ty: String = self.names.text(field.ty, Side::Before, from)?;
            fields.push(if is_named { format!("{visibility}{}: {ty}", field.name) } else { format!("{visibility}{ty}") });
        }
        Ok(match of.form {
            FieldsShape::Record => format!(" {{ {} }}", fields.join(", ")),
            FieldsShape::Tuple => format!("({})", fields.join(", ")),
            FieldsShape::Unit => String::new(),
        })
    }
}

/// Whether the two are one type but for a changed one that both name.
fn is_alike(old: Ty<'_>, new: Ty<'_>) -> bool {
    match (old.kind(), new.kind()) {
        (TyKind::Adt(old, _), TyKind::Adt(new, _)) => old == new,
        (TyKind::Ref(..), TyKind::Ref(..)) | (TyKind::RawPtr(..), TyKind::RawPtr(..)) | (TyKind::FnPtr(..), TyKind::FnPtr(..)) => true,
        _ => false,
    }
}

/// `value as f32`, between two kinds of number.
fn number(old: Ty<'_>, new: Ty<'_>, value: &str) -> Option<String> {
    let (to, is_float): (&str, bool) = match new.kind() {
        TyKind::Int(it) => (it.name_str(), false),
        TyKind::Uint(it) => (it.name_str(), false),
        TyKind::Float(it) => (it.name_str(), true),
        _ => return None,
    };
    let fits: bool = match old.kind() {
        TyKind::Int(_) | TyKind::Uint(_) | TyKind::Float(_) => old != new,
        TyKind::Bool | TyKind::Char => !is_float,
        _ => false,
    };
    fits.then(|| format!("{value} as {to}"))
}

//! Edits that a person could make, picked at random. Most of them compile.

use std::path::{Path, PathBuf};

use syntax::ast::{self, AstNode, HasArgList, HasAttrs, HasGenericParams, HasModuleItem, HasName, HasVisibility};
use syntax::{Edition, SourceFile, SyntaxKind, SyntaxNode, SyntaxToken, TextRange, TextSize};

pub struct Edit {
    pub kind: &'static str,
    /// For a message: where, and what is there now.
    pub what: String,
    /// The new text of each file it changes. `None`: the file is gone.
    pub new: Vec<(PathBuf, Option<String>)>,
}

/// The same numbers for the same seed (`xorshift64`).
pub struct Dice(u64);

impl Dice {
    pub fn new(seed: u32) -> Dice {
        Dice(0x9E37_79B9_7F4A_7C15 ^ u64::from(seed))
    }

    pub fn below(&mut self, end: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        ((self.0 >> 32) % end as u64) as usize
    }

    fn pick<'a, T>(&mut self, of: &'a [T]) -> Option<&'a T> {
        if of.is_empty() { None } else { Some(&of[self.below(of.len())]) }
    }
}

/// A part of a file, by its place in the list, and what stands there next.
type Change = (usize, TextRange, String);

/// With files that come and go.
type WithFiles = (Vec<Change>, Vec<(PathBuf, Option<String>)>);

/// `number`: tells what this edit adds from what others added.
pub fn pick(texts: &[(PathBuf, String)], number: u32, dice: &mut Dice) -> Option<Edit> {
    let files: Vec<SourceFile> = texts.iter().map(|(_, text)| SourceFile::parse(text, Edition::Edition2024).tree()).collect();
    let paths: Vec<&Path> = texts.iter().map(|(path, _)| path.as_path()).collect();
    let work = Work { files: &files, paths, number };
    let of_files: [(&'static str, KindWithFiles<'_>); 3] = [
        ("a module", Work::another_module),
        ("a module with another name", Work::another_name_of_a_module),
        ("no module", Work::no_module),
    ];
    let kinds: [(&'static str, Kind<'_>); 28] = [
        ("a number", Work::another_number),
        ("a number", Work::another_number),
        ("a constant", Work::another_constant),
        ("a field", Work::another_field),
        ("the order of fields", Work::another_order),
        ("a type of a field", Work::another_type),
        ("a function", Work::another_function),
        ("a call that waits", Work::another_wait),
        ("an import", Work::another_import),
        ("no import", Work::no_import),
        ("a type", Work::another_type_with_impls),
        ("an impl for a type", Work::another_impl),
        ("a method of a trait", Work::another_method_of_a_trait),
        ("no method of a trait", Work::no_method_of_a_trait),
        ("a function in a trait", Work::another_function_in_a_trait),
        ("no function in a trait", Work::no_function_in_a_trait),
        ("a parameter", Work::another_parameter),
        ("a variant", Work::another_variant),
        ("a module in a file", Work::another_module_in_a_file),
        ("no module in a file", Work::no_module_in_a_file),
        ("an attribute", Work::another_attribute),
        ("a derive", Work::another_derive),
        ("no impl", Work::no_impl),
        ("all names of a module", Work::all_names),
        ("an alias", Work::another_alias),
        ("a lifetime of a type", Work::another_lifetime),
        ("a type with a name that is there", Work::another_of_the_same_name),
        ("no type with a name that is there", Work::no_other_of_the_same_name),
    ];
    let chosen: usize = dice.below(kinds.len() + of_files.len());
    let (kind, (mut changes, files)): (&'static str, WithFiles) = match kinds.get(chosen) {
        Some((kind, edit)) => (kind, (edit(&work, dice)?, Vec::new())),
        None => {
            let (kind, edit) = of_files[chosen - kinds.len()];
            (kind, edit(&work, dice)?)
        }
    };
    changes.sort_by_key(|(file, range, _)| (*file, std::cmp::Reverse(range.start())));
    let what: Vec<String> = changes.iter().map(|(file, range, new)| format!("`{}` for `{}` at {}:{}", new, &texts[*file].1[*range], texts[*file].0.display(), 1 + texts[*file].1[..usize::from(range.start())].matches('\n').count())).collect();
    let mut new: Vec<(PathBuf, Option<String>)> = files;
    for (index, (path, text)) in texts.iter().enumerate() {
        let mut changed: String = text.clone();
        changes.iter().filter(|(file, ..)| *file == index).for_each(|(_, range, new)| changed.replace_range(std::ops::Range::<usize>::from(*range), new));
        if changed != *text {
            new.push((path.clone(), Some(changed)));
        }
    }
    (!new.is_empty()).then(|| Edit { kind, what: format!("{kind}: {}", what.join(", ")), new })
}

/// Of a type by `Work::another_of_the_same_name`.
const ITS_FIELDS: &str = "(pub u8, ());";

type Kind<'a> = fn(&Work<'a>, &mut Dice) -> Option<Vec<Change>>;

type KindWithFiles<'a> = fn(&Work<'a>, &mut Dice) -> Option<WithFiles>;

struct Work<'a> {
    files: &'a [SourceFile],
    paths: Vec<&'a Path>,
    number: u32,
}

impl<'a> Work<'a> {
    fn all<N: AstNode>(&self) -> Vec<(usize, N)> {
        let nodes = |(index, file): (usize, &SourceFile)| file.syntax().descendants().filter_map(N::cast).map(|node| (index, node)).collect::<Vec<Of<N>>>();
        self.files.iter().enumerate().flat_map(nodes).collect()
    }

    fn another_number(&self, dice: &mut Dice) -> Option<Vec<Change>> {
        self.number_in(dice, |node| node.ancestors().any(|around| around.kind() == SyntaxKind::FN))
    }

    fn another_constant(&self, dice: &mut Dice) -> Option<Vec<Change>> {
        self.number_in(dice, |node| node.ancestors().any(|around| matches!(around.kind(), SyntaxKind::CONST | SyntaxKind::STATIC)))
    }

    fn number_in(&self, dice: &mut Dice, is_wanted: impl Fn(&SyntaxNode) -> bool) -> Option<Vec<Change>> {
        let literals: Vec<Of<ast::Literal>> = self.all::<ast::Literal>().into_iter().filter(|(_, literal)| matches!(literal.kind(), ast::LiteralKind::IntNumber(_) | ast::LiteralKind::FloatNumber(_)) && is_wanted(literal.syntax())).collect();
        let (file, literal) = dice.pick(&literals)?;
        let text: String = literal.syntax().text().to_string();
        let digits: usize = text.find(|one: char| !one.is_ascii_digit()).unwrap_or(text.len());
        let old: u64 = text[..digits].parse().ok()?;
        Some(vec![(*file, literal.syntax().text_range(), format!("{}{}", old % 100 + 1 + dice.below(9) as u64, &text[digits..]))])
    }

    /// One more field of a struct, at any place, with a value wherever one is
    /// made.
    fn another_field(&self, dice: &mut Dice) -> Option<Vec<Change>> {
        let structs: Vec<(usize, ast::Struct, ast::RecordFieldList)> = self.all::<ast::Struct>().into_iter().filter_map(|(file, one)| Some((file, one.clone(), record_fields(&one)?))).collect();
        let (file, of, list) = dice.pick(&structs)?;
        let (ty, value) = *dice.pick(&[("u8", "3"), ("u64", "70"), ("String", "String::new()"), ("Option<Box<u32>>", "None"), ("(u8, f32)", "(1, 2.5)")])?;
        let name: String = format!("added_{}", self.number);
        let mut changes: Vec<Change> = vec![(*file, before_any_field(list, dice), format!(" {name}: {ty},"))];
        self.at_values_of(of, |file, at| changes.push((file, at, format!(" {name}: {value},"))));
        Some(changes)
    }

    /// Two fields of a struct change places.
    fn another_order(&self, dice: &mut Dice) -> Option<Vec<Change>> {
        let lists: Vec<Of<ast::RecordFieldList>> = self.all::<ast::RecordFieldList>().into_iter().filter(|(_, list)| list.fields().count() > 1).collect();
        let (file, list) = dice.pick(&lists)?;
        let fields: Vec<ast::RecordField> = list.fields().collect();
        let at: usize = dice.below(fields.len() - 1);
        let (one, other): (&SyntaxNode, &SyntaxNode) = (fields[at].syntax(), fields[at + 1].syntax());
        Some(vec![(*file, one.text_range(), other.text().to_string()), (*file, other.text_range(), one.text().to_string())])
    }

    fn another_type(&self, dice: &mut Dice) -> Option<Vec<Change>> {
        let fields = self.all::<ast::RecordField>().into_iter().filter_map(|(file, field)| Some((file, field.ty()?)));
        let known: Vec<(usize, TextRange, &str)> = fields.filter_map(|(file, ty)| Some((file, ty.syntax().text_range(), another_number_type(&ty)?))).collect();
        let (file, range, new) = *dice.pick(&known)?;
        Some(vec![(file, range, new.to_string())])
    }

    /// Another type behind a `type Number1 = u8;`, or a new one for the type of a
    /// field.
    fn another_alias(&self, dice: &mut Dice) -> Option<Vec<Change>> {
        let aliases = self.all::<ast::TypeAlias>().into_iter().filter_map(|(file, of)| Some((file, of.ty()?)));
        let known: Vec<(usize, TextRange, &str)> = aliases.filter_map(|(file, ty)| Some((file, ty.syntax().text_range(), another_number_type(&ty)?))).collect();
        if let Some((file, range, new)) = dice.pick(&known).copied()
            && dice.below(3) > 0
        {
            return Some(vec![(file, range, new.to_string())]);
        }
        let is_at_the_top = |field: &ast::RecordField| !field.syntax().ancestors().any(|node| matches!(node.kind(), SyntaxKind::MODULE | SyntaxKind::FN));
        let fields = self.all::<ast::RecordField>().into_iter().filter(|(_, field)| is_at_the_top(field)).filter_map(|(file, field)| Some((file, field.ty()?)));
        let numbers: Vec<Of<ast::Type>> = fields.filter(|(_, ty)| another_number_type(ty).is_some()).collect();
        let (file, ty) = dice.pick(&numbers)?;
        let name: String = format!("Number{}", self.number);
        let end = TextRange::empty(self.files[*file].syntax().text_range().end());
        Some(vec![(*file, ty.syntax().text_range(), name.clone()), (*file, end, format!("\ntype {name} = {};\n", ty.syntax().text()))])
    }

    /// A type that has one now and is written without it elsewhere.
    fn another_lifetime(&self, dice: &mut Dice) -> Option<Vec<Change>> {
        let structs = self.all::<ast::Struct>().into_iter().filter(|(_, one)| one.generic_param_list().is_none());
        let structs: Vec<(usize, ast::Struct, ast::RecordFieldList)> = structs.filter_map(|(file, one)| Some((file, one.clone(), record_fields(&one)?))).collect();
        let (file, of, list) = dice.pick(&structs)?;
        let name: String = format!("added_{}", self.number);
        let after_name = TextRange::empty(of.name()?.syntax().text_range().end());
        let mut changes: Vec<Change> = vec![(*file, after_name, "<'a>".to_string()), (*file, before_any_field(list, dice), format!(" {name}: Option<&'a u8>,"))];
        self.at_values_of(of, |file, at| changes.push((file, at, format!(" {name}: None,"))));
        Some(changes)
    }

    /// `use sizes::*;` for `use sizes::{Pad, narrow};`, or one more.
    fn all_names(&self, dice: &mut Dice) -> Option<Vec<Change>> {
        if dice.below(3) == 0 {
            let root: usize = self.root()?;
            let modules: Vec<Of<ast::Module>> = self.all::<ast::Module>().into_iter().filter(|(file, module)| *file == root && module.syntax().parent().is_some_and(|around| around.kind() == SyntaxKind::SOURCE_FILE)).collect();
            let name: String = dice.pick(&modules)?.1.name()?.text().to_string();
            let start = TextRange::empty(self.files[root].items().next()?.syntax().text_range().start());
            return Some(vec![(root, start, format!("use {name}::*; "))]);
        }
        let of_all = |tree: &ast::UseTree| {
            let path: ast::Path = tree.path().filter(|_| tree.star_token().is_none())?;
            let from: ast::Path = if tree.use_tree_list().is_some() { path } else { path.qualifier()? };
            Some(format!("{}::*", from.syntax().text()))
        };
        let uses = self.all::<ast::Use>().into_iter().filter(|(_, of)| of.visibility().is_none()).filter_map(|(file, of)| Some((file, of.use_tree()?)));
        let known: Vec<Change> = uses.filter_map(|(file, tree)| Some((file, tree.syntax().text_range(), of_all(&tree)?))).collect();
        Some(vec![dice.pick(&known)?.clone()])
    }

    /// A new function, and a call of it. One with its name can have been there
    /// before.
    fn another_function(&self, dice: &mut Dice) -> Option<Vec<Change>> {
        let (file, body) = self.plain_body(dice)?;
        let names: Vec<String> = self.all::<ast::Fn>().iter().filter_map(|(_, one)| Some(one.name()?.text().to_string())).collect();
        let name: String = (0..).map(|number| format!("another_{number}")).find(|name| !names.contains(name))?;
        let end = TextRange::empty(self.files[file].syntax().text_range().end());
        let by: usize = dice.below(100);
        Some(vec![(file, after_brace(&body), format!(" _ = std::hint::black_box(self::{name}({by}));")), (file, end, format!("\nfn {name}(x: u32) -> u32 {{\n    x + {by}\n}}\n"))])
    }

    /// A call that may take long. What the function's callers call after it is
    /// not copied into them any more.
    fn another_wait(&self, dice: &mut Dice) -> Option<Vec<Change>> {
        let (file, body) = self.plain_body(dice)?;
        Some(vec![(file, after_brace(&body), " std::thread::yield_now();".to_string())])
    }

    /// A `use` more, of a trait, a type or a function: with a call that needs
    /// it, or for nothing.
    fn another_import(&self, dice: &mut Dice) -> Option<Vec<Change>> {
        let (file, body) = self.plain_body(dice)?;
        let (import, call) = *dice.pick(&[
            ("use std::collections::BTreeSet;", " _ = std::hint::black_box(BTreeSet::from([1]));"),
            ("use std::hash::{Hash, Hasher as _};", " 5_u8.hash(&mut std::hash::DefaultHasher::new());"),
            ("use std::mem::swap as thin_swap;", ""),
            ("use std::iter::once as double;", ""),
            ("pub(crate) use std::collections::VecDeque;", " _ = std::hint::black_box(crate::VecDeque::from([1]));"),
            ("pub use std::hash::{Hash as _, Hasher as Mixer};", ""),
        ])?;
        let start = TextRange::empty(self.files[file].items().next()?.syntax().text_range().start());
        Some(vec![(file, start, format!("{import} ")), (file, after_brace(&body), call.to_string())])
    }

    fn no_import(&self, dice: &mut Dice) -> Option<Vec<Change>> {
        let uses: Vec<Of<ast::Use>> = self.all();
        let (file, of) = dice.pick(&uses)?;
        Some(vec![(*file, of.syntax().text_range(), String::new())])
    }

    /// A new file, and a call of a function in it.
    fn another_module(&self, dice: &mut Dice) -> Option<WithFiles> {
        let root: usize = self.root()?;
        let (file, body) = self.plain_body(dice)?;
        let name: String = self.new_name_of_module();
        let start = TextRange::empty(self.files[root].items().next()?.syntax().text_range().start());
        let changes: Vec<Change> = vec![(root, start, format!("mod {name}; ")), (file, after_brace(&body), self.use_of_module(&name))];
        Some((changes, vec![(self.path_of_module(root, &name), Some(self.text_of_module(root, dice)))]))
    }

    fn another_module_in_a_file(&self, dice: &mut Dice) -> Option<Vec<Change>> {
        let root: usize = self.root()?;
        let (file, body) = self.plain_body(dice)?;
        let name: String = format!("inner_{}", self.number);
        let end = TextRange::empty(self.files[root].syntax().text_range().end());
        let attribute: &str = dice.pick(&["", "#[cfg(not(miri))] ", "pub "])?;
        Some(vec![(file, after_brace(&body), self.use_of_module(&name)), (root, end, format!("\n{attribute}mod {name} {{\n{}}}\n", self.text_of_module(root, dice)))])
    }

    fn no_module_in_a_file(&self, dice: &mut Dice) -> Option<Vec<Change>> {
        let added: Vec<Of<ast::Module>> = self.all::<ast::Module>().into_iter().filter(|(_, module)| module.name().is_some_and(|name| name.text().starts_with("inner_"))).collect();
        let name: String = dice.pick(&added)?.1.name()?.text().to_string();
        self.without(&name)
    }

    fn use_of_module(&self, name: &str) -> String {
        format!(" _ = std::hint::black_box(crate::{name}::hit({}));", self.number)
    }

    /// `root`: the file that it is a module of.
    fn text_of_module(&self, root: usize, dice: &mut Dice) -> String {
        let by: usize = dice.below(100);
        let hit: String = format!("pub fn hit(x: u32) -> u32 {{\n    x + {by}\n}}\n");
        let types: Vec<String> = self.files[root].items().filter_map(|item| if let ast::Item::Struct(one) = item { Some(one) } else { None }).filter(|one| one.generic_param_list().is_none()).filter_map(|one| Some(one.name()?.text().to_string())).collect();
        let Some(ty) = dice.pick(&types).filter(|_| dice.below(3) > 0) else { return hit };
        let number: u32 = self.number;
        format!("use super::*;\n\n{hit}\npub trait Told{number} {{\n    fn told(&self) -> u32 {{\n        {by}\n    }}\n}}\n\nimpl Told{number} for {ty} {{}}\n\nimpl {ty} {{\n    pub fn hit_{number}(&self) -> u32 {{\n        self.told() + hit(1)\n    }}\n}}\n")
    }

    /// One more or one less on a function.
    fn another_attribute(&self, dice: &mut Dice) -> Option<Vec<Change>> {
        const ATTRIBUTE: &str = "#[cfg(not(miri))] ";
        let functions: Vec<Of<ast::Fn>> = self.all::<ast::Fn>().into_iter().filter(|(_, function)| function.body().is_some()).collect();
        let (file, function) = dice.pick(&functions)?;
        let had = function.attrs().find(|attr| attr.syntax().text() == ATTRIBUTE.trim());
        let start = function.syntax().children_with_tokens().find(|part| !matches!(part.kind(), SyntaxKind::ATTR | SyntaxKind::DOC_COMMENT | SyntaxKind::COMMENT | SyntaxKind::WHITESPACE))?.text_range().start();
        Some(vec![match had {
            Some(attr) => (*file, attr.syntax().text_range(), String::new()),
            None => (*file, TextRange::empty(start), ATTRIBUTE.to_string()),
        }])
    }

    /// One more or one less `#[derive]` of a type, or a word in front of all.
    fn another_derive(&self, dice: &mut Dice) -> Option<Vec<Change>> {
        let types: Vec<Of<ast::Adt>> = self.all();
        let (file, of) = dice.pick(&types)?;
        let name: String = of.name()?.text().to_string();
        let start = TextRange::empty(of.syntax().children_with_tokens().find(|part| !matches!(part.kind(), SyntaxKind::DOC_COMMENT | SyntaxKind::COMMENT | SyntaxKind::WHITESPACE))?.text_range().start());
        let wanted: &str = dice.pick(&["Clone", "Copy", "Debug", "Default", "Eq", "Hash", "PartialEq", ""])?;
        if wanted.is_empty() {
            return Some(vec![(*file, start, "#[allow(dead_code)] ".to_string())]);
        }
        let has_own = |of: &ast::Impl| of.trait_().is_some_and(|given| given.syntax().text().to_string().ends_with(wanted)) && of.self_ty().is_some_and(|ty| ty.syntax().text().to_string().starts_with(&name));
        if self.all::<ast::Impl>().iter().any(|(_, of)| has_own(of)) {
            return None;
        }
        for attr in of.attrs().filter(|attr| attr.syntax().text().to_string().starts_with("#[derive(")) {
            let words: Vec<String> = attr.syntax().descendants_with_tokens().filter_map(|it| it.into_token()).filter(|token| token.kind() == SyntaxKind::IDENT).skip(1).map(|token| token.text().to_string()).collect();
            if words.iter().any(|word| word == wanted) {
                let left: Vec<String> = words.into_iter().filter(|word| word != wanted).collect();
                return Some(vec![(*file, attr.syntax().text_range(), format!("#[derive({})]", left.join(", ")))]);
            }
        }
        Some(vec![(*file, start, format!("#[derive({wanted})] "))])
    }

    fn another_name_of_a_module(&self, dice: &mut Dice) -> Option<WithFiles> {
        let (name, path, text) = self.module(dice)?;
        let new: String = self.new_name_of_module();
        let changes = self.places_of(&name).into_iter().map(|(file, token)| (file, token.text_range(), new.clone()));
        Some((changes.collect(), vec![(self.path_of_module(self.root()?, &new), Some(text)), (path, None)]))
    }

    /// Without the statements that call something in it.
    fn no_module(&self, dice: &mut Dice) -> Option<WithFiles> {
        let (name, path, _) = self.module(dice)?;
        Some((self.without(&name)?, vec![(path, None)]))
    }

    /// Takes away a module and all that calls something in it.
    fn without(&self, name: &str) -> Option<Vec<Change>> {
        let whole = |token: &SyntaxToken| token.parent_ancestors().find(|node| matches!(node.kind(), SyntaxKind::EXPR_STMT | SyntaxKind::MODULE));
        self.places_of(name).into_iter().map(|(file, token)| {
            let whole: SyntaxNode = whole(&token)?;
            Some((file, whole.text_range(), its_lines(&whole)))
        }).collect()
    }

    /// One that another edit added: its name, its file and what is in it.
    fn module(&self, dice: &mut Dice) -> Option<(String, PathBuf, String)> {
        let name_of = |path: &Path| path.file_stem().and_then(|name| name.to_str()).filter(|name| name.starts_with("part_")).map(str::to_string);
        let added: Vec<(usize, String)> = self.paths.iter().enumerate().filter_map(|(file, path)| Some((file, name_of(path)?))).collect();
        let (file, name) = dice.pick(&added)?.clone();
        Some((name, self.paths[file].to_path_buf(), self.files[file].syntax().text().to_string()))
    }

    fn new_name_of_module(&self) -> String {
        (0..).map(|number| format!("part_{number}")).find(|name| self.places_of(name).is_empty()).expect("one of so many is free")
    }

    fn path_of_module(&self, root: usize, name: &str) -> PathBuf {
        self.paths[root].with_file_name(format!("{name}.rs"))
    }

    /// The file that a crate starts with.
    fn root(&self) -> Option<usize> {
        self.paths.iter().position(|path| path.ends_with("src/main.rs") || path.ends_with("src/lib.rs"))
    }

    fn places_of(&self, name: &str) -> Vec<(usize, SyntaxToken)> {
        let tokens = |file: &SourceFile| file.syntax().descendants_with_tokens().filter_map(|it| it.into_token()).filter(|token| token.text() == name).collect::<Vec<SyntaxToken>>();
        self.files.iter().enumerate().flat_map(|(index, file)| tokens(file).into_iter().map(move |token| (index, token))).collect()
    }

    /// A new type with all that belongs to it, and a use of that.
    fn another_type_with_impls(&self, dice: &mut Dice) -> Option<Vec<Change>> {
        let (file, body) = self.plain_body(dice)?;
        let names: Vec<String> = self.all::<ast::Struct>().iter().filter_map(|(_, one)| Some(one.name()?.text().to_string())).collect();
        let name: String = (0..).map(|number| format!("Another{number}")).find(|name| !names.contains(name))?;
        let by: usize = dice.below(100);
        let text = format!(
            "\n#[derive(Clone, Debug)]\nstruct {name} {{\n    size: u32,\n}}\n\nimpl {name} {{\n    fn new(size: u32) -> {name} {{\n        {name} {{ size }}\n    }}\n\n    fn hit(&self) -> u32 {{\n        self.size + {by}\n    }}\n}}\n\nimpl std::fmt::Display for {name} {{\n    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {{\n        write!(f, \"{{}}\", self.hit())\n    }}\n}}\n"
        );
        let end = TextRange::empty(self.files[file].syntax().text_range().end());
        Some(vec![(file, after_brace(&body), format!(" _ = std::hint::black_box(format!(\"{{}} {{:?}}\", self::{name}::new(3), self::{name}::new(4)));")), (file, end, text)])
    }

    /// A type with the name of something else, and maybe a use of it. Of what a file takes
    /// in all names, it can come before one from elsewhere.
    fn another_of_the_same_name(&self, dice: &mut Dice) -> Option<Vec<Change>> {
        let is_type = |item: &ast::Item| matches!(item, ast::Item::Struct(_) | ast::Item::Enum(_) | ast::Item::Trait(_) | ast::Item::TypeAlias(_) | ast::Item::Module(_));
        let names: Vec<String> = self.all::<ast::Item>().into_iter().filter(|(_, item)| is_type(item)).filter_map(|(_, item)| Some(item.syntax().children().find_map(ast::Name::cast)?.text().to_string())).collect();
        let name: &String = dice.pick(&names)?;
        let (file, body) = self.plain_body(dice)?;
        let end = TextRange::empty(self.files[file].syntax().text_range().end());
        let mut changes: Vec<Change> = vec![(file, end, format!("\npub struct {name}{ITS_FIELDS}\n"))];
        if dice.below(2) == 0 {
            changes.push((file, after_brace(&body), format!(" _ = std::hint::black_box(self::{name}(3, ()).0);")));
        }
        Some(changes)
    }

    fn no_other_of_the_same_name(&self, dice: &mut Dice) -> Option<Vec<Change>> {
        let added: Vec<Of<ast::Struct>> = self.all::<ast::Struct>().into_iter().filter(|(_, of)| of.syntax().text().to_string().ends_with(ITS_FIELDS)).collect();
        let (file, of) = dice.pick(&added)?;
        let name: String = of.name()?.text().to_string();
        let used: String = format!(" _ = std::hint::black_box(self::{name}(3, ()).0);");
        let text: String = self.files[*file].syntax().text().to_string();
        let uses = text.match_indices(&used).map(|(at, _)| (*file, TextRange::at(TextSize::new(at as u32), TextSize::of(used.as_str())), String::new()));
        Some(uses.chain([(*file, of.syntax().text_range(), its_lines(of.syntax()))]).collect())
    }

    /// One more trait for a type that is there.
    fn another_impl(&self, dice: &mut Dice) -> Option<Vec<Change>> {
        let structs: Vec<Of<ast::Struct>> = self.all::<ast::Struct>().into_iter().filter(|(_, one)| one.generic_param_list().is_none()).collect();
        let (file, of) = dice.pick(&structs)?;
        let name: String = of.name()?.text().to_string();
        let can_drop: bool = !of.attrs().any(|attr| attr.syntax().text().to_string().contains("Copy")) && !self.all::<ast::Impl>().iter().any(|(_, one)| one.syntax().text().to_string().starts_with(&format!("impl Drop for {name}")));
        let text: String = match dice.below(if can_drop { 4 } else { 3 }) {
            0 => format!(" impl std::fmt::LowerHex for {name} {{ fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {{ f.write_str(\"hex\") }} }}"),
            1 => format!(" impl Iterator for {name} {{ type Item = u32; fn next(&mut self) -> Option<u32> {{ None }} }}"),
            3 => format!(" impl Drop for {name} {{ fn drop(&mut self) {{ std::hint::black_box(3); }} }}"),
            _ => format!(" impl {name} {{ fn hit_{}(&self) -> u32 {{ 5 }} }}", self.number),
        };
        Some(vec![(*file, TextRange::empty(of.syntax().text_range().end()), text)])
    }

    /// Without one that another edit added, or without the program's own `drop`.
    fn no_impl(&self, dice: &mut Dice) -> Option<Vec<Change>> {
        let is_added = |of: &ast::Impl| ["LowerHex", "Iterator", "Drop"].iter().any(|name| of.trait_().is_some_and(|given| given.syntax().text().to_string().ends_with(name)));
        let added: Vec<Of<ast::Impl>> = self.all::<ast::Impl>().into_iter().filter(|(_, of)| is_added(of)).collect();
        let (file, of) = dice.pick(&added)?;
        Some(vec![(*file, of.syntax().text_range(), its_lines(of.syntax()))])
    }

    /// A type has its own function where it had the trait's.
    fn another_method_of_a_trait(&self, dice: &mut Dice) -> Option<Vec<Change>> {
        let own = self.functions_of_impls().into_iter().filter(|(.., own)| own.is_none());
        let (file, of, given, _) = dice.pick(&own.collect::<Vec<_>>())?.clone();
        // On one line: what is below stays where it is.
        let text: String = given.syntax().text().to_string().replacen('{', "{ _ = 1;", 1).replace('\n', " ");
        Some(vec![(file, after_brace(of.assoc_item_list()?.syntax()), format!(" {text}"))])
    }

    /// A type has the trait's function where it had its own.
    fn no_method_of_a_trait(&self, dice: &mut Dice) -> Option<Vec<Change>> {
        let own: Vec<Of<ast::Fn>> = self.functions_of_impls().into_iter().filter_map(|(file, .., own)| Some((file, own?))).collect();
        let (file, own) = dice.pick(&own)?;
        Some(vec![(*file, own.syntax().text_range(), its_lines(own.syntax()))])
    }

    /// One that each type has by the trait: it moves the others in the trait's
    /// tables.
    fn another_function_in_a_trait(&self, dice: &mut Dice) -> Option<Vec<Change>> {
        let traits: Vec<Of<ast::Trait>> = self.all();
        let (file, of) = dice.pick(&traits)?;
        let items: Vec<ast::AssocItem> = of.assoc_item_list()?.assoc_items().collect();
        let at: TextSize = dice.pick(&items)?.syntax().text_range().start();
        Some(vec![(*file, TextRange::empty(at), format!("fn added_{0}(&self) -> u32 {{ {0} }} ", self.number))])
    }

    fn no_function_in_a_trait(&self, dice: &mut Dice) -> Option<Vec<Change>> {
        let count_of = |name: &str| self.files.iter().map(|file| file.syntax().text().to_string().matches(name).count()).sum::<usize>();
        let is_unused = |one: &ast::Fn| is_in_trait(one) && one.name().is_some_and(|name| count_of(name.text()) == 1);
        let unused: Vec<Of<ast::Fn>> = self.all::<ast::Fn>().into_iter().filter(|(_, one)| is_unused(one)).collect();
        let (file, one) = dice.pick(&unused)?;
        Some(vec![(*file, one.syntax().text_range(), String::new())])
    }

    /// Each function with a body in a trait of this file, once for each `impl`
    /// of it: with that, and its own function of the name.
    fn functions_of_impls(&self) -> Vec<(usize, ast::Impl, ast::Fn, Option<ast::Fn>)> {
        let functions = |list: Option<ast::AssocItemList>| list.into_iter().flat_map(|list| list.assoc_items()).filter_map(|item| if let ast::AssocItem::Fn(one) = item { Some(one) } else { None }).collect::<Vec<ast::Fn>>();
        let name_of = |one: &ast::Fn| one.name().map(|name| name.text().to_string());
        let traits: Vec<Of<ast::Trait>> = self.all();
        let mut found = Vec::new();
        for (file, of) in self.all::<ast::Impl>() {
            let Some(given) = of.trait_() else { continue };
            let Some((_, given)) = traits.iter().find(|(_, one)| one.name().is_some_and(|name| given.syntax().text() == *name.text())) else { continue };
            let own: Vec<ast::Fn> = functions(of.assoc_item_list());
            for function in functions(given.assoc_item_list()).into_iter().filter(|one| one.body().is_some()) {
                let own: Option<ast::Fn> = own.iter().find(|one| name_of(one) == name_of(&function)).cloned();
                found.push((file, of.clone(), function, own));
            }
        }
        found
    }

    /// One more parameter of a function, and of all calls of it. Of a trait's: also
    /// of each type's own.
    fn another_parameter(&self, dice: &mut Dice) -> Option<Vec<Change>> {
        let functions: Vec<Of<ast::Fn>> = self.all();
        let named = |name: &str| functions.iter().filter(|(_, one)| one.name().is_some_and(|it| it.text() == name)).collect::<Vec<&Of<ast::Fn>>>();
        let is_told_by_name = |one: &ast::Fn| {
            let all: Vec<&Of<ast::Fn>> = one.name().map(|name| named(name.text())).unwrap_or_default();
            all.len() == 1 && !is_of_trait(one.syntax()) || is_in_trait(one) && all.iter().filter(|(_, other)| is_in_trait(other) || !is_of_trait(other.syntax())).count() == 1
        };
        let once: Vec<&Of<ast::Fn>> = functions.iter().filter(|(_, one)| one.attrs().next().is_none() && one.name().is_some_and(|name| name.text() != "main") && is_told_by_name(one)).collect();
        let name: String = dice.pick(&once)?.1.name()?.text().to_string();
        let in_list = |list: &SyntaxNode, has_some: bool, text: &str| (before_end(list), if has_some && !list.text().to_string().trim_end_matches(')').trim_end().ends_with(',') { format!(", {text}") } else { text.to_string() });
        let mut changes: Vec<Change> = Vec::new();
        for (file, function) in named(&name) {
            let list: ast::ParamList = function.param_list()?;
            let has_params: bool = list.params().next().is_some() || list.self_param().is_some();
            let (at, text) = in_list(list.syntax(), has_params, &format!("_added_{}: u16", self.number));
            changes.push((*file, at, text));
        }
        let calls = self.all::<ast::CallExpr>().into_iter().filter_map(|(file, call)| {
            let ast::Expr::PathExpr(path) = call.expr()? else { return None };
            (*path.path()?.segment()?.name_ref()?.text() == *name).then_some((file, call.arg_list()?))
        });
        let method_calls = self.all::<ast::MethodCallExpr>().into_iter().filter_map(|(file, call)| (*call.name_ref()?.text() == *name).then_some((file, call.arg_list()?)));
        for (file, list) in calls.chain(method_calls) {
            let (at, text) = in_list(list.syntax(), list.args().next().is_some(), "9");
            changes.push((file, at, text));
        }
        Some(changes)
    }

    /// One more variant, which nobody uses: a `match` that names all of them
    /// does not compile any more.
    fn another_variant(&self, dice: &mut Dice) -> Option<Vec<Change>> {
        let lists: Vec<Of<ast::VariantList>> = self.all();
        let (file, list) = dice.pick(&lists)?;
        Some(vec![(*file, after_brace(list.syntax()), format!(" Added{},", self.number))])
    }

    /// The body of a function where a statement can go.
    fn plain_body(&self, dice: &mut Dice) -> Option<(usize, SyntaxNode)> {
        let bodies = self.all::<ast::Fn>().into_iter().filter(|(_, one)| one.const_token().is_none()).filter_map(|(file, one)| Some((file, one.body()?.syntax().clone())));
        let at_the_top = bodies.filter(|(_, body)| body.ancestors().filter(|node| matches!(node.kind(), SyntaxKind::MODULE | SyntaxKind::FN)).count() == 1);
        dice.pick(&at_the_top.collect::<Vec<_>>()).cloned()
    }

    /// Calls `found` with the start of each list of fields that makes a value
    /// of the struct.
    fn at_values_of(&self, of: &ast::Struct, mut found: impl FnMut(usize, TextRange)) {
        let Some(name) = of.name() else { return };
        for (file, value) in self.all::<ast::RecordExpr>() {
            let named: Option<String> = value.path().and_then(|path| Some(path.segment()?.name_ref()?.text().to_string()));
            let is_own = || value.syntax().ancestors().find_map(ast::Impl::cast).and_then(|of| of.self_ty()).is_some_and(|ty| ty.syntax().text().to_string().starts_with(name.text()));
            if named.is_some_and(|named| named == *name.text() || (named == "Self" && is_own()))
                && let Some(list) = value.record_expr_field_list()
            {
                found(file, after_brace(list.syntax()));
            }
        }
    }
}

type Of<N> = (usize, N);

fn another_number_type(ty: &ast::Type) -> Option<&'static str> {
    const OTHER: [(&str, &str); 8] = [("u8", "u16"), ("u16", "u32"), ("u32", "u64"), ("u64", "u8"), ("i32", "i64"), ("i64", "i16"), ("f32", "f64"), ("usize", "u32")];
    Some(OTHER.iter().find(|(old, _)| ty.syntax().text() == *old)?.1)
}

fn record_fields(of: &ast::Struct) -> Option<ast::RecordFieldList> {
    match of.field_list()? {
        ast::FieldList::RecordFieldList(list) => Some(list),
        ast::FieldList::TupleFieldList(_) => None,
    }
}

fn before_any_field(list: &ast::RecordFieldList, dice: &mut Dice) -> TextRange {
    let fields: Vec<ast::RecordField> = list.fields().collect();
    match dice.below(fields.len() + 1).checked_sub(1) {
        Some(at) => TextRange::empty(fields[at].syntax().text_range().start()),
        None => after_brace(list.syntax()),
    }
}

/// In place of something that goes: what is below it stays on its line.
fn its_lines(of: &SyntaxNode) -> String {
    "\n".repeat(of.text().to_string().matches('\n').count())
}

fn after_brace(list: &SyntaxNode) -> TextRange {
    TextRange::empty(list.text_range().start() + TextSize::of('{'))
}

fn before_end(list: &SyntaxNode) -> TextRange {
    TextRange::empty(list.text_range().end() - TextSize::of(')'))
}

fn is_in_trait(function: &ast::Fn) -> bool {
    function.syntax().ancestors().nth(2).is_some_and(|of| ast::Trait::can_cast(of.kind()))
}

/// Also in an `impl` for one.
fn is_of_trait(item: &SyntaxNode) -> bool {
    let of: Option<SyntaxNode> = item.parent().filter(|it| it.kind() == SyntaxKind::ASSOC_ITEM_LIST).and_then(|list| list.parent());
    of.is_some_and(|of| ast::Impl::cast(of).is_none_or(|of| of.trait_().is_some()))
}

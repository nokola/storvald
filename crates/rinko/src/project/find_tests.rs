//! Which tests a project has.

use std::ops::ControlFlow;
use std::path::PathBuf;

use cfg::CfgOptions;
use hir::HasSource as _;
use hir_def::FunctionId;
use hir_ty::next_solver::GenericArgs;
use syntax::ast::{self, AstNode, HasAttrs, HasName};
use syntax::AstToken;

use super::made::{KeptInstance, kept};
use super::sources::Sources;
use super::targets::Kind;
use super::{main_of, mistakes};
use crate::world::{Instance, What};

/// One `#[test]`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Test {
    /// Its place in `TestedProject::programs`.
    pub program: usize,
    /// `parse::tests::a_number`: its path in the crate, as cargo writes it.
    pub name: String,
    /// What a player runs (`ToPlayer::Test`).
    pub function: String,
    /// Where it is written, the line counted from 1.
    pub place: Option<(PathBuf, u32)>,
    /// `#[ignore]`: the reason it gives, which may be empty.
    pub ignored: Option<String>,
    pub should_panic: Option<ShouldPanic>,
}

/// `#[should_panic]`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ShouldPanic {
    /// Words that have to be in what the panic says.
    pub expected: Option<String>,
}

impl Sources {
    /// Sorted as cargo runs them, each with what runs it.
    pub fn find_tests(&self) -> (Vec<Test>, Vec<KeptInstance>) {
        let db = &self.loaded.db;
        let mut found: Vec<(Test, KeptInstance)> = Vec::new();
        for (program, about) in self.metadata.programs.iter().enumerate().filter(|(_, about)| about.is_test) {
            let krate = self.loaded.programs[program];
            let before: usize = found.len();
            let functions = hir::Crate::from(krate).modules(db).into_iter().flat_map(|module| module.declarations(db)).filter_map(|item| match item {
                hir::ModuleDef::Function(function) if function.is_test(db) => Some(function),
                _ => None,
            });
            found.extend(functions.filter_map(|function| self.test_of(program, function, path_in_crate(db, function))));
            if found.len() == before && about.kind == Kind::Test {
                // `harness = false`: its `main` is the test.
                let main = main_of(db, krate).and_then(|main| if let What::Main(id) = main.what { Some(hir::Function::from(id)) } else { None });
                found.extend(main.and_then(|main| self.test_of(program, main, about.crate_name())));
            }
        }
        found.sort_by(|(a, _), (b, _)| (a.program, &a.name).cmp(&(b.program, &b.name)));
        found.into_iter().unzip()
    }

    /// `keep_prints` in `all_tests.rs`.
    pub fn find_keeper(&self) -> Option<KeptInstance> {
        let db = &self.loaded.db;
        let declared = hir::Crate::from(self.loaded.root).root_module(db).declarations(db);
        let keeper = declared.into_iter().find_map(|item| match item {
            hir::ModuleDef::Function(function) if function.name(db).as_str() == "keep_prints" => Some(function),
            _ => None,
        })?;
        Some(kept(Instance { what: What::Function(FunctionId::try_from(keeper).ok()?), args: GenericArgs::empty() }))
    }

    /// `None`: a macro of the compiler wrote it.
    fn test_of(&self, program: usize, function: hir::Function, name: String) -> Option<(Test, KeptInstance)> {
        let db = &self.loaded.db;
        let source = function.source(db)?;
        let instance = Instance { what: What::Main(FunctionId::try_from(function).ok()?), args: GenericArgs::empty() };
        let place = source.file_id.original_file_respecting_includes(db).file_id(db);
        let node = source.value.name().map_or_else(|| source.value.syntax().clone(), |name| name.syntax().clone());
        let line: Option<u32> = source.file_id.file_id().map(|_| mistakes::line_and_column(db, place, node.text_range().start().into()).0);
        let (ignored, should_panic) = said_by(&source.value, krate_cfg(db, function));
        let test = Test {
            program,
            name,
            function: self.in_world(|world| world.name(&instance)).to_string(),
            place: line.map(|line| (self.loaded.files.get(place).path.clone(), line)),
            ignored,
            should_panic,
        };
        Some((test, kept(instance)))
    }
}

fn krate_cfg(db: &ide_db::RootDatabase, function: hir::Function) -> &CfgOptions {
    let krate: base_db::Crate = function.module(db).krate(db).into();
    krate.cfg_options(db)
}

/// `parse::tests::a_number`.
fn path_in_crate(db: &ide_db::RootDatabase, function: hir::Function) -> String {
    let mut words: Vec<String> = vec![function.name(db).as_str().to_string()];
    words.extend(function.module(db).path_to_root(db).into_iter().filter_map(|module| Some(module.name(db)?.as_str().to_string())));
    words.reverse();
    words.join("::")
}

/// What its `#[ignore]` and its `#[should_panic]` say.
fn said_by(function: &ast::Fn, cfg: &CfgOptions) -> (Option<String>, Option<ShouldPanic>) {
    let (mut ignored, mut should_panic) = (None, None);
    hir_expand::attrs::expand_cfg_attr(function.attrs(), || cfg, |meta, _| {
        let path: Option<ast::Path> = match &meta {
            ast::Meta::PathMeta(it) => it.path(),
            ast::Meta::KeyValueMeta(it) => it.path(),
            ast::Meta::TokenTreeMeta(it) => it.path(),
            _ => None,
        };
        let words = || meta.syntax().descendants_with_tokens().filter_map(|it| it.into_token()).find_map(ast::String::cast).and_then(|text| Some(text.value().ok()?.into_owned()));
        match path.and_then(|path| path.as_single_name_ref()).as_ref().map(|name| name.text()) {
            Some("ignore") => ignored = Some(words().unwrap_or_default()),
            Some("should_panic") => should_panic = Some(ShouldPanic { expected: words() }),
            _ => {}
        }
        ControlFlow::<()>::Continue(())
    });
    (ignored, should_panic)
}

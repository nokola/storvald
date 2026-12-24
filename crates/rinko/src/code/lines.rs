//! Which source line each part of the code comes from, for a panic's trace.
//!
//! Only lines of the project's own functions are kept. Code of any other one,
//! copied in, has the line that calls it.

use cranelift_codegen::ir::SourceLoc;
use rinko_player::message::{Copied, Within};
use rinko_player::name::Name;
use rustc_hash::FxHashMap;

use super::maker::Maker;
use crate::steps::{ScopeId, Span};
use crate::world::{Instance, LineTable, StartLine};

#[derive(Default)]
pub(crate) struct Lines {
    /// Of the function itself. Empty: it is not the project's.
    pub file: Name,
    /// The project's functions among `Steps::scopes`.
    pub copied: Vec<Copied>,
    /// By `Within`, where each of them starts. `None`: it is not the project's.
    pub starts: Vec<Option<StartLine>>,
    /// What Cranelift's numbers for a place in the source stand for.
    pub places: Vec<(Within, u32)>,
    numbers: FxHashMap<Span, u32>,
    /// By `ScopeId`, for the function itself and the project's others.
    scopes: Vec<Option<(Within, LineTable)>>,
}

impl<'db> Maker<'_, 'db> {
    pub fn find_lines(&mut self) {
        let mut lines = Lines::default();
        for (index, instance) in std::iter::once(&self.instance).chain(self.steps.scopes.iter().map(|scope| &scope.instance)).enumerate() {
            let table: Option<LineTable> = self.is_of_project(instance).then(|| self.world.line_table(instance)).flatten();
            if index == 0 || table.is_some() {
                lines.starts.push(table.as_ref().map(LineTable::start_line));
            }
            let Some(table) = table else {
                lines.scopes.push(None);
                continue;
            };
            let file: Name = Name::of(table.file());
            let within: Within = match index.checked_sub(1).map(|index| self.steps.scopes[index]) {
                None => {
                    lines.file = file;
                    0
                }
                Some(scope) => {
                    // The function that calls it comes before it.
                    let (outer, line): (Within, u32) = self.line_in(&lines, scope.called_at);
                    lines.copied.push(Copied { name: self.world.name(instance), file, called_at: (line, outer) });
                    lines.copied.len() as Within
                }
            };
            lines.scopes.push(Some((within, table)));
        }
        self.lines = lines;
    }

    fn is_of_project(&self, instance: &Instance<'db>) -> bool {
        self.world.crate_of(instance).is_some_and(|krate| self.world.is_live(krate))
    }

    /// The line, and the function of the project that has it.
    fn line_in(&self, lines: &Lines, mut span: Span) -> (Within, u32) {
        loop {
            match &lines.scopes[span.scope.0 as usize] {
                Some((within, table)) => return (*within, table.line(span)),
                None if span.scope == ScopeId::default() => return (0, 0),
                None => span = self.steps.scopes[span.scope.0 as usize - 1].called_at,
            }
        }
    }

    /// The number that Cranelift gives back for the code made from now on.
    pub fn source_of(&mut self, span: Span) -> SourceLoc {
        if let Some(known) = self.lines.numbers.get(&span) {
            return SourceLoc::new(*known);
        }
        let place: (Within, u32) = self.line_in(&self.lines, span);
        self.lines.places.push(place);
        let number: u32 = self.lines.places.len() as u32 - 1;
        self.lines.numbers.insert(span, number);
        SourceLoc::new(number)
    }
}

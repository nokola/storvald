//! A whole `.gogo` file made of an example: a few lines of one, as a doc or a
//! chat shows them.
//!
//! Needed as one way to do it: the docs' tests compile each example so, and a
//! tool that shows what an example draws must show what they checked.

/// A `.gogo` file made of an example (`ExampleFile::of`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ExampleFile {
    pub text: String,
    /// For each line of `text`, the line of the example it is, from 1; 0 for one
    /// that the example does not have.
    pub lines: Vec<u32>,
    /// The example is boxes alone, put into a page made here.
    pub is_page_made: bool,
    /// The example has a box, or a page: it is not declarations alone, such as
    /// styles, values, widgets (`ExampleFile::of`).
    pub has_boxes: bool,
}

/// Top-level words that declare something and are never a file's root (the same
/// list `compile` skips when it looks for the root).
const DECLARATIONS: &[&str] = &["uses", "allow", "theme", "style", "text_theme", "widget", "control", "anim", "page_transition", "arrangement", "atlas", "transition", "when"];

/// The line over the boxes of an example that has no page.
const PAGE_STARTS: &str = "View example {";

/// The boxes that are as large as the room they get, and as high as nothing where
/// their place asks how high they want to be.
const FILLS_ITS_ROOM: &[&str] = &["Scroll", "List", "Tree", "Document", "Dock", "Layers", "Surface", "ChildPage", "Gradient"];

/// A top-level statement of an example: its first line, from 0, and its lines.
struct Statement<'a> {
    first: usize,
    lines: Vec<&'a str>,
}

impl ExampleFile {
    /// The file `example` stands for. One with a page of its own (a `View`, a
    /// `page` block), and one of declarations alone, is that file.
    /// Boxes alone are put into `View example { }`, in their order, and the
    /// declarations between them over it.
    ///
    /// A line that stands for parts left out (`// ...`, `…`) is taken out, and
    /// `{ ... }` holds nothing.
    pub fn of(example: &str) -> ExampleFile {
        let all: Vec<Statement<'_>> = statements(example);
        let is_declaration = |statement: &&Statement<'_>| {
            let word: &str = first_word(statement.lines[0]);
            statement.lines[0].trim_start().starts_with("//") || word.starts_with('$') || DECLARATIONS.contains(&word)
        };
        let boxes: Vec<&Statement<'_>> = all.iter().filter(|statement| !is_declaration(statement)).collect();
        let is_declared = |name: &str| all.iter().filter(|statement| matches!(first_word(statement.lines[0]), "control" | "widget")).any(|statement| statement.lines[0].split_whitespace().nth(1).is_some_and(|word| word.trim_end_matches('{') == name));
        let is_whole: bool = match boxes.as_slice() {
            [] => true,
            [root] => {
                let root: &str = first_word(root.lines[0]);
                matches!(root, "View" | "page") || is_declared(root)
            }
            _ => false,
        };
        let mut file: ExampleFile = ExampleFile { is_page_made: !is_whole, has_boxes: !boxes.is_empty(), ..ExampleFile::default() };
        if is_whole {
            all.iter().for_each(|statement| file.push_statement(statement, ""));
            return file;
        }
        all.iter().filter(is_declaration).for_each(|statement| file.push_statement(statement, ""));
        file.push(PAGE_STARTS, 0);
        boxes.iter().for_each(|statement| file.push_statement(statement, "    "));
        file.push("}", 0);
        file
    }

    /// The file that is `example` line by line, but for its lines that stand for
    /// parts left out: no page is made for boxes alone.
    ///
    /// Needed for an example that is wrong as a file: one with no page.
    pub fn as_written(example: &str) -> ExampleFile {
        let mut file: ExampleFile = ExampleFile::default();
        file.push_statement(&Statement { first: 0, lines: example.lines().collect() }, "");
        file
    }

    /// This file with its boxes one under another, with room around them, as a
    /// tool shows them; `None` for an example that has a page of its own.
    ///
    /// Needed because boxes straight in a page lie over each other, and a button
    /// alone in one is as large as the page.
    ///
    /// Gotcha: not every example builds so (a `margin=` on a box means nothing in
    /// a Column): the file as it was is the one to fall back to.
    ///
    /// Returns `None` too for a box alone that is as large as the room it gets, a
    /// list: in a Column it would be as high as nothing.
    pub fn in_column(&self) -> Option<ExampleFile> {
        let (before, boxes): (&str, &str) = self.text.strip_suffix("}\n").filter(|_| self.is_page_made)?.split_once(PAGE_STARTS)?;
        let mut of_page = boxes.lines().filter_map(|line| line.strip_prefix("    ")).filter(|line| !line.starts_with([' ', '}']) && !line.is_empty());
        if let (Some(alone), None) = (of_page.next(), of_page.next())
            && FILLS_ITS_ROOM.contains(&first_word(alone))
        {
            return None;
        }
        Some(ExampleFile { text: format!("{before}{PAGE_STARTS} Column width=fill, padding=12, spacing=12 {{{boxes}}} }}\n"), ..self.clone() })
    }

    /// This file with `first` over it: a theme whose values the example uses.
    pub fn with_first_lines(mut self, first: &str) -> ExampleFile {
        self.lines.splice(0..0, first.lines().map(|_| 0));
        self.text.insert_str(0, &first.lines().map(|line| format!("{line}\n")).collect::<String>());
        self
    }

    /// Whether the example says which files it `uses`.
    pub fn uses_files(&self) -> bool {
        self.text.lines().any(|line| line.trim_start().starts_with("uses "))
    }

    fn push(&mut self, line: &str, number: u32) {
        self.text.push_str(line);
        self.text.push('\n');
        self.lines.push(number);
    }

    fn push_statement(&mut self, statement: &Statement<'_>, indent: &str) {
        for (at, line) in statement.lines.iter().enumerate().filter_map(|(at, line)| Some((at, without_left_out(line)?))) {
            self.push(&format!("{indent}{line}"), (statement.first + at + 1) as u32);
        }
    }
}

/// `line` of an example with nothing where it says that parts are left out:
/// `{ ... }`. `None` for a line that says nothing else: `// ...`, `…`.
fn without_left_out(line: &str) -> Option<String> {
    (!is_left_out(line)).then(|| line.replace("{ ... }", "{ }").replace("{...}", "{ }").replace("{ … }", "{ }"))
}

/// Whether `line` stands for parts of the example that are left out.
fn is_left_out(line: &str) -> bool {
    let line: &str = line.trim();
    line == "// ..." || line == "…" || (line.starts_with("...") && line.ends_with("..."))
}

fn first_word(line: &str) -> &str {
    let line: &str = line.trim_start();
    let end: usize = line.char_indices().find(|(at, letter)| !(letter.is_alphanumeric() || *letter == '_' || (*at == 0 && *letter == '$'))).map_or(line.len(), |(at, _)| at);
    &line[..end]
}

/// The top-level statements of an example: each starts on a line at brace depth
/// zero and runs to the line before the next one. Braces inside comments and
/// strings do not count.
fn statements(example: &str) -> Vec<Statement<'_>> {
    let mut out: Vec<Statement<'_>> = Vec::new();
    let mut depth: i32 = 0;
    for (at, line) in example.lines().enumerate() {
        let is_start: bool = depth == 0 && !line.trim().is_empty() && !line.starts_with([' ', '\t', '}']) && !is_left_out(line);
        depth += braces(line);
        match out.last_mut() {
            Some(statement) if !is_start => statement.lines.push(line),
            // Blank lines, and lines that are moved in, before the first one.
            None if line.trim().is_empty() || is_left_out(line) => {}
            _ => out.push(Statement { first: at, lines: vec![line] }),
        }
    }
    out
}

/// How many more braces `line` opens than it closes.
fn braces(line: &str) -> i32 {
    let (mut depth, mut is_in_string, mut before): (i32, bool, char) = (0, false, ' ');
    let mut letters = line.chars();
    while let Some(letter) = letters.next() {
        match letter {
            '\\' if is_in_string => {
                letters.next();
            }
            '"' => is_in_string = !is_in_string,
            _ if is_in_string => {}
            '/' if before == '/' => break,
            '{' => depth += 1,
            '}' => depth -= 1,
            _ => {}
        }
        before = letter;
    }
    depth
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Boxes alone get a page, and each of its lines knows the example's line it
    /// is: a mistake is told with the line the reader sees.
    #[test]
    fn boxes_alone_are_put_into_a_page() {
        let file: ExampleFile = ExampleFile::of("$ink = #FFFFFF\n\nRow {\n    ...\n    Label a text=\"{\"\n}\nstyle Big font_size=20\nButton b { ... }\n");
        assert_eq!(file.text, "$ink = #FFFFFF\n\nstyle Big font_size=20\nView example {\n    Row {\n        Label a text=\"{\"\n    }\n    Button b { }\n}\n");
        assert_eq!(file.lines, [1, 2, 7, 0, 3, 5, 6, 8, 0]);
        assert!(file.is_page_made);
        let in_column: ExampleFile = file.in_column().expect("it has no page of its own");
        assert!(in_column.text.ends_with("style Big font_size=20\nView example { Column width=fill, padding=12, spacing=12 {\n    Row {\n        Label a text=\"{\"\n    }\n    Button b { }\n} }\n"), "{}", in_column.text);
        assert_eq!(in_column.lines, file.lines, "each line where it was");
        let with_theme: ExampleFile = file.clone().with_first_lines("$dim = #888888\n$gap = 8\n");
        assert!(with_theme.text.starts_with("$dim = #888888\n$gap = 8\n$ink"));
        assert_eq!(with_theme.lines[..4], [0, 0, 1, 2]);
    }

    /// A page, a control that the example declares, and declarations alone are a
    /// file already.
    #[test]
    fn a_whole_file_stays_as_it_is() {
        for whole in ["View v {\n    Label a text=\"x\"\n}\n", "page {\n    signal done\n    View v { }\n}\n", "widget Pill $label=\"\" {\n    Label text=$label\n}\nPill one label=\"a\"\n", "style Big font_size=20\n", "// The sizes.\n$gap = 8\n"] {
            let file: ExampleFile = ExampleFile::of(whole);
            assert_eq!(file.text, whole);
            assert!(!file.is_page_made && file.in_column().is_none());
            assert_eq!(file.lines, (1..=whole.lines().count() as u32).collect::<Vec<u32>>());
        }
        let as_written: ExampleFile = ExampleFile::as_written("Row {\n    ...\n}\n");
        assert_eq!((as_written.text.as_str(), as_written.lines), ("Row {\n}\n", vec![1, 3]));
        assert!(ExampleFile::of("uses \"look.gogo\"\nView v { }").uses_files());
        let [list, two] = ["List rows {\n    empty { }\n}\n", "List rows {\n    empty { }\n}\nButton add text=\"Add\"\n"].map(|example| ExampleFile::of(example).in_column());
        assert!(list.is_none() && two.is_some(), "a list alone has all of the page");
    }
}

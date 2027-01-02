//! Which lines of a Markdown text are code: the ones between two lines of three
//! backticks or more (or `~~~`).

/// What a line of a Markdown text is (`CodeFences::read`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum MarkdownLine {
    Words,
    /// It starts a block of code, or ends one.
    Fence,
    Code,
}

/// Reads a Markdown text a line at a time and tells its code from its words.
///
/// Needed for a block of code with such marks in it, as gogo code whose own text
/// is Markdown: counted as its end, they turn all words after it into code.
///
/// Gotcha: a block that starts four spaces in with no list around it is words to
/// Markdown, and a block to this.
#[derive(Default)]
pub(crate) struct CodeFences<'a> {
    /// The marks that started the block the last line read is in, and how far in
    /// they stand.
    open: Option<(&'a str, usize)>,
}

impl<'a> CodeFences<'a> {
    /// What `line`, the next one of the text, is.
    pub(crate) fn read(&mut self, line: &'a str) -> MarkdownLine {
        let own: &str = line.trim_start();
        let indent: usize = line.len() - own.len();
        let mark: char = own.chars().next().filter(|first| matches!(first, '`' | '~')).unwrap_or('`');
        let after: &str = own.trim_start_matches(mark);
        let marks: &str = &own[..own.len() - after.len()];
        match self.open {
            // At least as many of the same marks, no more than 3 spaces further in.
            Some((opened, at)) if marks.starts_with(opened) && indent <= at + 3 && after.trim().is_empty() => self.open = None,
            Some(_) => return MarkdownLine::Code,
            // "```one line```" is code in a line of words.
            None if marks.len() >= 3 && (mark == '~' || !after.contains('`')) => self.open = Some((marks, indent)),
            None => return MarkdownLine::Words,
        }
        MarkdownLine::Fence
    }

    /// The line that would end the block the text leaves open; `None` when it
    /// leaves none open.
    pub(crate) fn missing_end(&self) -> Option<String> {
        self.open.map(|(marks, indent)| format!("{}{marks}", " ".repeat(indent)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Red when marks in a block of code end it, or when code in a line of words
    /// starts one.
    #[test]
    fn a_block_of_code_ends_at_its_own_marks() {
        let read = |text: &str| -> (String, Option<String>) {
            let mut fences: CodeFences<'_> = CodeFences::default();
            let sorts: String = text.lines().map(|line| match fences.read(line) { MarkdownLine::Words => 'w', MarkdownLine::Fence => 'F', MarkdownLine::Code => 'c' }).collect();
            (sorts, fences.missing_end())
        };
        for (text, sorts, missing) in [
            ("a\n```rust\nb\n```\nc", "wFcFw", None),
            ("```gogo\nDocument d text=rich\"\"\"\n        ```sh\n        ls\n        ```\n    \"\"\"\n```\na", "FcccccFw", None),
            ("````md\n```\na\n```\n````\nb", "FcccFw", None),
            ("~~~\n```\n~~~~\na", "FcFw", None),
            ("- a\n  ```sh\n  ls\n     ```\nb", "wFcFw", None),
            ("```one line``` and words\na", "ww", None),
            ("- a\n  ```sh\n  ls", "wFc", Some("  ```")),
            ("```\na\n``` b", "Fcc", Some("```")),
            ("", "", None),
        ] {
            assert_eq!(read(text), (sorts.to_string(), missing.map(str::to_string)), "{text}");
        }
    }
}

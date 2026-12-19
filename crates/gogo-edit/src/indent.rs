//! How a text is indented: tabs, or a number of spaces.

use crate::letters;

/// How one level of indentation is written.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Indent {
    /// The columns of one level, and of a tab.
    pub width: usize,
    /// A tab each level; spaces otherwise.
    pub is_tabs: bool,
}

impl Indent {
    /// Four spaces, what a text that shows nothing else gets.
    pub const DEFAULT: Indent = Indent { width: 4, is_tabs: false };

    /// The spaces or tabs that reach `columns`.
    pub(crate) fn written(&self, columns: usize) -> String {
        if self.is_tabs {
            let mut out: String = "\t".repeat(columns / self.width);
            out.extend(std::iter::repeat_n(' ', columns % self.width));
            out
        } else {
            " ".repeat(columns)
        }
    }

    /// `spaces`, the start of a line, written this way, as wide as it was.
    pub(crate) fn rewritten(&self, spaces: &str) -> String {
        self.written(letters::column_at(spaces, 0, spaces.len(), self.width))
    }
}

/// The widths a guess picks from, the likelier one first when two fit as
/// many lines.
const WIDTHS: [usize; 7] = [2, 4, 6, 8, 3, 5, 7];

/// The widest of them.
const WIDEST: usize = 8;

/// How many lines a guess looks at.
const LINES_READ: usize = 10_000;

impl Indent {
    /// How most lines of `text` are indented; `unless_known` where it does
    /// not show.
    ///
    /// Each line is compared with the one before it: where it goes deeper or
    /// back by some spaces, that many are a level. A line lined up under the
    /// words of the one before (`let a = 1,` and `b` under `a`) says nothing.
    pub fn of(text: &str, unless_known: Indent) -> Indent {
        let (mut tabbed, mut spaced) = (0usize, 0usize);
        let mut steps: [usize; WIDEST + 1] = [0; WIDEST + 1];
        // The last line with something in it, and the length of its spaces.
        let (mut above, mut above_indent) = ("", 0);
        for line in text.lines().take(LINES_READ) {
            let indent: usize = letters::indent_end(line, 0);
            if indent == line.len() {
                continue;
            }
            if line[..indent].contains('\t') {
                tabbed += 1;
            } else if indent > 1 {
                spaced += 1;
            }
            let step: Step = step_between(&above[..above_indent], &line[..indent]);
            if step.is_spaces_alone && is_lined_up(above, line, step.deeper_by) && unless_known != (Indent { width: step.columns, is_tabs: false }) {
                continue;
            }
            if step.columns <= WIDEST {
                steps[step.columns] += 1;
            }
            (above, above_indent) = (line, indent);
        }
        let is_tabs: bool = if tabbed == spaced { unless_known.is_tabs } else { tabbed > spaced };
        if is_tabs {
            return Indent { width: unless_known.width, is_tabs };
        }
        let mut best: (usize, usize) = (0, unless_known.width);
        for width in WIDTHS {
            if steps[width] > best.0 {
                best = (steps[width], width);
            }
        }
        // Lists in a list step by four where one level is two.
        let width: usize = if best.1 == 4 && steps[2] > 0 && steps[2] * 3 >= steps[4] * 2 { 2 } else { best.1 };
        Indent { width, is_tabs }
    }
}

/// How the indentation of one line differs from that of the line above it.
struct Step {
    /// The spaces of one level; 0 when it does not show.
    columns: usize,
    /// No tab more or less.
    is_spaces_alone: bool,
    /// The spaces this line has after what both start with.
    deeper_by: usize,
}

fn step_between(above: &str, line: &str) -> Step {
    let same: usize = above.bytes().zip(line.bytes()).take_while(|(a, b)| a == b).count();
    let count = |spaces: &str| {
        let tabs: usize = spaces.bytes().filter(|byte| *byte == b'\t').count();
        (spaces.len() - tabs, tabs)
    };
    let ((above_spaces, above_tabs), (spaces, tabs)) = (count(&above[same..]), count(&line[same..]));
    let none: Step = Step { columns: 0, is_spaces_alone: false, deeper_by: 0 };
    if (above_spaces > 0 && above_tabs > 0) || (spaces > 0 && tabs > 0) {
        return none;
    }
    let (by_spaces, by_tabs) = (above_spaces.abs_diff(spaces), above_tabs.abs_diff(tabs));
    match by_tabs {
        0 => Step { columns: by_spaces, is_spaces_alone: true, deeper_by: spaces },
        _ if by_spaces % by_tabs == 0 => Step { columns: by_spaces / by_tabs, ..none },
        _ => none,
    }
}

/// Whether `line` stands under a word of the line above it, which ends with
/// a comma.
fn is_lined_up(above: &str, line: &str, deeper_by: usize) -> bool {
    deeper_by > 0 && above.ends_with(',') && above.as_bytes().get(deeper_by - 1) == Some(&b' ') && line.as_bytes().get(deeper_by).is_some_and(|byte| *byte != b' ')
}

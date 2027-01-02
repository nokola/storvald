//! What a compiler says, as Markdown.

/// `text` as Markdown that shows it as it is, but for what is in backticks,
/// which shows as code.
pub(crate) fn markdown_from_message(text: &str) -> String {
    let mut out: String = String::with_capacity(text.len());
    let mut is_code: bool = false;
    for letter in text.chars() {
        is_code ^= letter == '`';
        match letter {
            '\n' | '\r' => out.push(' '),
            '\\' | '*' | '_' | '[' | ']' | '<' | '>' | '&' | '~' | '#' | '|' if !is_code => out.extend(['\\', letter]),
            _ => out.push(letter),
        }
    }
    out
}

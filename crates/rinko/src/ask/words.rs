//! Parts what a shell gave `rinko ask` into commands.

/// The commands in the words a shell gave: a comma at the end of a word, or by
/// itself, ends one. A comma inside a word, or at the end of the last one, is
/// part of it: `type "Milk, eggs"`.
///
/// One word with spaces in it is a line of its own: `"press save, page"`.
/// Quotes in that hold a text together.
pub fn commands_in(words: &[String]) -> Vec<Vec<String>> {
    if let [line] = words
        && line.contains(char::is_whitespace)
    {
        let words: Vec<(String, bool)> = words_of_line(line);
        return split(words);
    }
    let last: usize = words.len().saturating_sub(1);
    split(words.iter().enumerate().map(|(at, word)| match word.strip_suffix(',') {
        // A text with spaces was quoted: its comma too.
        Some(before) if at < last && !before.contains(char::is_whitespace) => (before.to_string(), true),
        _ => (word.clone(), false),
    }))
}

/// Words, each with whether a command ends behind it.
fn split(words: impl IntoIterator<Item = (String, bool)>) -> Vec<Vec<String>> {
    let mut commands: Vec<Vec<String>> = vec![Vec::new()];
    for (word, is_last) in words {
        if let Some(command) = commands.last_mut().filter(|_| !(word.is_empty() && is_last)) {
            command.push(word);
        }
        if is_last {
            commands.push(Vec::new());
        }
    }
    commands.retain(|command| !command.is_empty());
    commands
}

fn words_of_line(line: &str) -> Vec<(String, bool)> {
    let mut words: Vec<(String, bool)> = Vec::new();
    let mut word: String = String::new();
    let (mut is_quoted, mut has_quotes): (bool, bool) = (false, false);
    let mut letters = line.chars().peekable();
    while let Some(letter) = letters.next() {
        let is_at_end: bool = letters.peek().is_none_or(|next| next.is_whitespace());
        match letter {
            '"' => (is_quoted, has_quotes) = (!is_quoted, true),
            ',' if !is_quoted && is_at_end => {
                words.push((std::mem::take(&mut word), true));
                has_quotes = false;
            }
            letter if letter.is_whitespace() && !is_quoted => {
                if !word.is_empty() || has_quotes {
                    words.push((std::mem::take(&mut word), false));
                }
                has_quotes = false;
            }
            letter => word.push(letter),
        }
    }
    if !word.is_empty() || has_quotes {
        words.push((word, false));
    }
    words
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A comma ends a command where a shell and a person mean it to, and is a
    /// letter of a text that was quoted.
    #[test]
    fn commas_part_commands_and_stay_in_texts() {
        let commands = |words: &[&str]| -> Vec<String> { commands_in(&words.iter().map(|word| word.to_string()).collect::<Vec<String>>()).iter().map(|command| command.join("|")).collect() };
        assert_eq!(commands(&["press", "save,", "wait", "0.5,", "page"]), ["press|save", "wait|0.5", "page"]);
        assert_eq!(commands(&["type", "Milk, eggs,", ",", "press", "120,300"]), ["type|Milk, eggs,", "press|120,300"]);
        assert_eq!(commands(&["type", "Hi,"]), ["type|Hi,"]);
        assert_eq!(commands(&["press save, type \"Milk, eggs\", page"]), ["press|save", "type|Milk, eggs", "page"]);
        assert_eq!(commands(&["press 120,300 , page"]), ["press|120,300", "page"]);
        assert_eq!(commands(&[",", ""]), [""]);
        assert_eq!(commands(&["page"]), ["page"]);
    }
}

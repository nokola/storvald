//! "Run" over a block of commands in a chat: what is typed into the terminal
//! for it (`AppState::run_code`).
//!
//! Needed between the block and the shell: typed as the block has them, the
//! second command would start also when the first one failed, and would answer
//! whatever that one asks.

use std::path::Path;

/// What the row and the tab of the terminal say that "Run" opens in a project.
/// The next "Run" finds it by this, also after Storvald started again.
pub const TITLE: &str = "Chat commands";

/// The shell a terminal runs, as far as what is typed depends on it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shell {
    /// PowerShell 7 and later.
    PowerShell,
    /// PowerShell 5, which comes with Windows: it has no `&&`.
    WindowsPowerShell,
    /// `bash`, `zsh`, `sh` and their like.
    Unix,
}

impl Shell {
    /// The one that `program` is.
    pub fn of(program: &Path) -> Shell {
        match program.file_stem().and_then(|name| name.to_str()) {
            Some("pwsh") => Shell::PowerShell,
            Some("powershell") => Shell::WindowsPowerShell,
            _ => Shell::Unix,
        }
    }

    /// The letter before a quote that makes it a plain letter.
    fn escape(self) -> char {
        if self == Shell::Unix { '\\' } else { '`' }
    }

    /// The letters that empty the line a person began, each pressed with Ctrl.
    ///
    /// Needed because Ctrl+C reaches a Unix shell as a signal beside what is
    /// typed: `bash` loses a letter typed right after it, and runs `m` for
    /// `rm`. Ctrl+E goes to the line's end and Ctrl+U deletes up to there, in
    /// `bash`, `zsh`, `fish` and a plain `sh`. PowerShell reads Ctrl+C as a
    /// key like any other, and has no Ctrl+U on Windows.
    pub fn empties_line_with(self) -> &'static [char] {
        if self == Shell::Unix { &['e', 'u'] } else { &['c'] }
    }

    /// The command that goes to `folder`.
    fn go_to(self, folder: &Path) -> String {
        let folder: String = folder.display().to_string();
        match self {
            Shell::Unix => format!("cd '{}'", folder.replace('\'', r"'\''")),
            // `[` in a path has no meaning of its own then.
            Shell::PowerShell | Shell::WindowsPowerShell => format!("cd -LiteralPath '{}'", folder.replace('\'', "''")),
        }
    }

    /// One line that runs `commands`, each once the one before it worked.
    fn one_after_another(self, commands: &[String]) -> String {
        if self != Shell::WindowsPowerShell {
            return commands.join(" && ");
        }
        let line: String = commands.join("; if ($?) { ");
        line + &" }".repeat(commands.len().saturating_sub(1))
    }
}

/// What to type for the block of commands `text`: one line, or the block as it
/// is. `back_to`: the folder to go to first, where the shell may be in another
/// one.
///
/// Gotcha: a block with more in it than commands, such as a loop over several
/// lines, is typed as it is written. A command of it that fails does not stop
/// the next one.
///
/// Returns `None` when there is nothing to run.
pub fn what_to_type(text: &str, shell: Shell, back_to: Option<&Path>) -> Option<String> {
    let text: String = without_keys(&without_prompts(text));
    let first: Option<String> = back_to.map(|folder| shell.go_to(folder));
    match commands_of(&text, shell) {
        Some(commands) if commands.is_empty() => None,
        Some(commands) => Some(shell.one_after_another(&first.into_iter().chain(commands).collect::<Vec<String>>())),
        None => Some(first.into_iter().chain([text.trim_end().to_string()]).collect::<Vec<String>>().join("\n")),
    }
}

/// Whether the shell may be in another folder once the block `text` has run.
pub fn leaves_folder(text: &str) -> bool {
    text.split(|letter: char| letter.is_whitespace() || ";&|(){}".contains(letter)).any(|word| ["cd", "chdir", "pushd", "popd", "set-location", "sl"].iter().any(|leaves| word.eq_ignore_ascii_case(leaves)))
}

/// The commands of a block that shows them after a `$ `, with what they wrote
/// between them; any other block as it is.
fn without_prompts(text: &str) -> String {
    let typed: Vec<&str> = text.lines().filter_map(|line| line.strip_prefix("$ ")).collect();
    if typed.is_empty() { text.to_string() } else { typed.join("\n") }
}

/// `text` with no letter in it that a shell takes for a key: a tab becomes
/// spaces, any other goes.
///
/// Needed because Tab has a shell complete a word, and Ctrl+C or Esc, which a
/// text can hold unseen, drop what was typed.
fn without_keys(text: &str) -> String {
    text.replace('\t', "    ").replace(|letter: char| letter.is_control() && letter != '\n', "")
}

/// The words that begin or end more than one command.
const OF_BLOCKS: [&str; 24] = [
    "begin", "case", "catch", "do", "done", "elif", "else", "elseif", "end", "esac", "fi", "finally", "for", "foreach", "function", "if", "param", "process", "select", "switch", "then", "try", "until", "while",
];

/// The commands of the block `text`, each in one line with no comment. One
/// that goes on over several lines (`\`, a backtick or `&&` at a line's end)
/// becomes one line, which every shell reads.
///
/// Returns `None` when a line may be no whole command: joined with the others
/// it would do something else.
fn commands_of(text: &str, shell: Shell) -> Option<Vec<String>> {
    let mut commands: Vec<String> = Vec::new();
    let mut does_go_on: bool = false;
    for line in text.lines() {
        let command: &str = without_comment(line, shell)?.trim_end();
        let is_inside: bool = command.starts_with([' ', '\t']);
        let command: &str = command.trim_start();
        if command.is_empty() && !does_go_on {
            continue;
        }
        let (command, goes_on): (&str, bool) = match command.strip_suffix(['\\', '`']) {
            // `cd C:\` ends, `git push \` goes on.
            Some(before) if before.ends_with([' ', '\t']) => (before.trim_end(), true),
            _ => (command, ["&&", "||", "|"].iter().any(|sign| command.ends_with(sign))),
        };
        let is_cut_short: bool = command.is_empty() || (!goes_on && (command.ends_with(['&', ';', '{', '(', '[', ',', '=']) || (shell == Shell::Unix && command.ends_with('\\'))));
        if is_cut_short {
            return None;
        }
        match commands.last_mut().filter(|_| does_go_on) {
            Some(before) => *before += &format!(" {command}"),
            None if is_inside || !begins_command(command) => return None,
            None => commands.push(command.to_string()),
        }
        does_go_on = goes_on;
    }
    (!does_go_on).then_some(commands)
}

/// Whether `line` begins with a command, and not with a value, a test, a part
/// of a loop or the rest of the line before.
fn begins_command(line: &str) -> bool {
    let word: &str = line.split(|letter: char| letter.is_whitespace() || letter == '(').next().unwrap_or_default();
    !line.starts_with(['$', '(', ')', '[', ']', '{', '}', '|', ';', '<', '>', '@']) && !line.starts_with("&&") && !OF_BLOCKS.iter().any(|of_block| word.eq_ignore_ascii_case(of_block))
}

/// `line` up to its comment.
///
/// Needed because a comment would take the commands after it in the one line,
/// and `zsh` has none in what is typed.
///
/// Returns `None` when a quote or a text of several lines (`<<`) begins in it
/// and does not end.
fn without_comment(line: &str, shell: Shell) -> Option<&str> {
    let mut in_quote: Option<char> = None;
    let mut before: char = ' ';
    for (at, letter) in line.char_indices() {
        let is_plain: bool = before == shell.escape() && in_quote != Some('\'');
        match (in_quote, letter) {
            (Some(quote), _) if letter == quote && !is_plain => in_quote = None,
            (None, '\'' | '"') if !is_plain => in_quote = Some(letter),
            (None, '#') if before.is_whitespace() => return Some(&line[..at]),
            (None, '<') if before == '<' => return None,
            _ => {}
        }
        before = letter;
    }
    in_quote.is_none().then_some(line)
}

/// What a chat's Claude is told of "Run", whose terminal runs `program`.
///
/// Needed because Claude writes commands for the shell of its own tool, and for
/// the folder that one is in.
pub fn note_for_claude(program: &Path) -> String {
    let shell: String = match Shell::of(program) {
        Shell::PowerShell => "PowerShell 7".to_string(),
        Shell::WindowsPowerShell => "Windows PowerShell 5".to_string(),
        Shell::Unix => program.file_name().unwrap_or_default().to_string_lossy().into_owned(),
    };
    format!(
        "The person reads you in Storvald. Commands for them to run go in a block of code of their own, marked `sh`, `bash`, `powershell` or `pwsh`: it has a \"Run\" button there. \"Run\" types them into {shell} in the project's folder, each once the one before it worked. Write them for that shell, and begin with `cd` for another folder."
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn typed(text: &str) -> Option<String> {
        what_to_type(text, Shell::Unix, None)
    }

    /// Red when a command starts though the one before it failed, or a comment
    /// takes the commands after it.
    #[test]
    fn commands_run_one_after_another() {
        let block: &str = "# Push it\ncd ../wgpu   # the fork\n\ngit push origin \"a#b\"\ncargo publish \\\n    -p one \\\n    -p two\nls |\n  wc -l\n";
        let all: &str = "cd ../wgpu && git push origin \"a#b\" && cargo publish -p one -p two && ls | wc -l";
        assert_eq!(typed(block).as_deref(), Some(all));
        assert_eq!(what_to_type(block, Shell::PowerShell, None).as_deref(), Some(all));
        assert_eq!(what_to_type("a\nb `\n  c\nd", Shell::WindowsPowerShell, None).as_deref(), Some("a; if ($?) { b c; if ($?) { d } }"));
        assert_eq!(typed("git status").as_deref(), Some("git status"));
        assert_eq!(typed("# Nothing yet\n\n"), None);
        assert_eq!(typed("git\tstatus\u{3}\r\nls\u{1b}").as_deref(), Some("git    status && ls"), "no key of a shell");
        assert_eq!(what_to_type("cd C:\\\ngit push", Shell::PowerShell, None).as_deref(), Some("cd C:\\ && git push"), "a path's own end");
        assert_eq!(what_to_type("type \"C:\\my games\\\"\ndir", Shell::PowerShell, None).as_deref(), Some("type \"C:\\my games\\\" && dir"));
    }

    /// Red when what Claude shows of a terminal is typed with its `$ `, or with
    /// what the commands wrote.
    #[test]
    fn what_a_prompt_shows_is_what_was_typed() {
        assert_eq!(typed("$ git status\nOn branch main\n$ git push\n").as_deref(), Some("git status && git push"));
    }

    /// Red when a loop, a test or a text of several lines is joined to
    /// something else.
    #[test]
    fn a_block_with_more_than_commands_is_typed_as_it_is() {
        let blocks: [&str; 9] = [
            "for name in a b; do\n  echo $name\ndone",
            "cat <<END > a.txt\nhello\nEND",
            "echo 'one\ntwo'",
            "$now = Get-Date\necho $now",
            "[ -f a ] && rm a\nls",
            "sleep 9 &\nls",
            "if (Test-Path a) {\n  rm a\n}",
            "cd src;\nls",
            "ls\n  -a",
        ];
        for block in blocks {
            assert_eq!(typed(&format!("{block}\n")).as_deref(), Some(block));
        }
        assert_eq!(what_to_type(blocks[0], Shell::Unix, Some(Path::new("/games"))), Some(format!("cd '/games'\n{}", blocks[0])));
    }

    /// Red when a block runs in the folder that the one before it went to.
    #[test]
    fn the_next_block_begins_in_the_projects_folder() {
        for block in ["cd ../wgpu\ngit push", "git pull&&cd web", "Set-Location web", "(cd web; ls)", "pushd web"] {
            assert!(leaves_folder(block), "{block}");
        }
        assert!(!leaves_folder("git push\nls cd.txt"));
        assert_eq!(what_to_type("ls", Shell::Unix, Some(Path::new("/it's"))).as_deref(), Some(r"cd '/it'\''s' && ls"));
        assert_eq!(what_to_type("ls", Shell::PowerShell, Some(Path::new("/it's"))).as_deref(), Some("cd -LiteralPath '/it''s' && ls"));
        assert_eq!(what_to_type("ls", Shell::WindowsPowerShell, Some(Path::new("/a"))).as_deref(), Some("cd -LiteralPath '/a'; if ($?) { ls }"));
        assert_eq!(what_to_type("# Nothing", Shell::Unix, Some(Path::new("/a"))), None);
    }

    #[test]
    fn claude_is_told_which_shell_it_writes_for() {
        for (program, name) in [("pwsh.exe", "PowerShell 7"), ("powershell.exe", "Windows PowerShell 5"), ("/bin/zsh", "zsh")] {
            assert!(note_for_claude(Path::new(program)).contains(&format!("types them into {name} in")), "{program}");
        }
    }
}

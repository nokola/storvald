# rinko-talk

What [Rinko](https://github.com/nokola/storvald/tree/main/crates/rinko) and a program that runs it say to each other. Rinko runs a Rust project and puts each save into the running program. With `--talk` it says what happens as JSON, one value a line, and can be told things the same way. An editor can show it like that, as [Storvald](https://github.com/nokola/storvald) does.

```rust,no_run
use std::io::{BufRead, BufReader, Write};
use std::process::{Command, Stdio};

use rinko_talk::run::{Ask, News};
use rinko_talk::{line_of, of_line};

fn main() -> std::io::Result<()> {
    let mut rinko = Command::new("rinko").args(["run", "my-app", "--talk"]).stdin(Stdio::piped()).stdout(Stdio::piped()).spawn()?;
    let mut to_rinko = rinko.stdin.take().unwrap();
    for line in BufReader::new(rinko.stdout.take().unwrap()).lines() {
        match of_line(&line?) {
            Some(News::Changed { milliseconds, .. }) => println!("Your change runs after {milliseconds} ms"),
            Some(News::ShowsAtNextStart(names)) if !names.is_empty() => println!("Start again to see your change in {}", names.join(", ")),
            Some(News::Mistakes { mistakes, .. }) => mistakes.iter().for_each(|it| println!("{}:{} {}", it.file.display(), it.line, it.text)),
            Some(News::Ended { .. }) => writeln!(to_rinko, "{}", line_of(&Ask::Quit))?,
            _ => {}
        }
    }
    Ok(())
}
```

- `run` has the lines of `rinko run --talk` and `rinko build --talk`, `test` those of `rinko test --talk`.
- Close Rinko's standard input, and it ends itself and what it runs.
- In another language, read and write the lines themselves: `{"changed":{"functions":1,"milliseconds":3.2}}` comes out, `{"set_text":{"file":"src/main.rs","text":"…"}}` or `"quit"` goes in.
- **Take the version your Rinko has.** The lines of 0.8 can be others than those of 0.7. One that this crate doesn't know is `None`: pass over it.

---
name: real-terminal-with-no-window
description: "See a real shell or the real `claude` in Storvald's terminal with no window: a throwaway test with OsPrograms and a picture"
metadata:
  type: reference
---

A terminal of Storvald runs and draws with no window, so you can look at a
real program in it yourself before the person does.

How to: write a throwaway test beside `crates/storvald/tests/terminal.rs`
(`mod place;`) that makes `Start { programs: Some(Arc::new(OsPrograms::default())), .. }`
on a `Place`'s folders, taps `RowKey::NewTerminal`, types with
`program.key`, sleeps 16 ms between frames, then saves
`Gpu::draw_program(..)` as a picture and prints
`program.app().terminals[0].text()`. Run it with `--include-ignored
--nocapture`, look at the picture, delete the test.

- `claude` typed there with no message sent uses none of the plan. In a
  folder that is not trusted it shows its question and nothing else.
- A folder picked for it must hold nothing private: the picture shows its
  path.
- The shell you run from sets variables too (`TERM` in Git Bash): a check
  that a variable reaches the program needs one that is set nowhere else
  (`CLAUDE_CODE_ALT_SCREEN_FULL_REPAINT`).

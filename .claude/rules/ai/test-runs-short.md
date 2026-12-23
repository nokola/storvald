# Test runs are short, and happen in this folder

The user, 2026-12-23: "I'd like faster tests", "I'm ok with breaking code in
own folder. Not ok with 45 min tests."

- Every test: `python3 scripts/test-all.py`. It runs the same tests as
  `cargo test --workspace --no-fail-fast`, several programs at once: about a
  minute, not three. On Windows Python is `python`.
- To see a test go red, break the code here, not in a copy: a copy builds
  every outside crate again. One break, that one test, two minutes at most.
  Then put the code back and look at `git diff`: the user builds from this
  folder.

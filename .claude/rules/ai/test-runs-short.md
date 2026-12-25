# Test runs are short, and happen in this folder

The user, 2026-12-23: "I'd like faster tests", "I'm ok with breaking code in
own folder. Not ok with 45 min tests."

- While you work: `python3 scripts/test-changed.py`. It runs the tests that
  can break by what differs from `origin/main`, Rinko's too. Its table names
  them by folder: when a change broke a test it left out, add that there.
- Before you report: `python3 scripts/test-all.py`, every test but Rinko's
  own. It runs the same tests as `cargo test --no-fail-fast`, several programs
  at once: about a minute, not three. On Windows Python is `python`.
- To see a test go red, break the code here, not in a copy: a copy builds
  every outside crate again. One break, that one test, two minutes at most.
  Then put the code back and look at `git diff`: the user builds from this
  folder.
- A test that writes files deletes them when it passes. In Storvald it takes
  its folder from `own_folder` (`crates/storvald/tests/place/own_folder.rs`).
  Needed because the tests had left 32,000 folders on the user's PC.

# Test runs are short, and happen in this folder

The user, 2026-12-23: "I'd like faster tests", "I'm ok with breaking code in
own folder. Not ok with 45 min tests."

The user, 2026-12-28, stopping a full run after a function was removed: "do
we need full run?", "can we update the rule with goal of speeding up
iterations and avoiding unnecessary testing?"

Run the smallest check that can catch what the change can break:

- Docs, comments, trackers, changelog: no test run. A doc with examples: the
  docs' tests.
- A change that can only fail to build (a removed or renamed function, a
  moved file): `cargo check --workspace --all-targets`, and a search for uses
  that are left.
- A change of behaviour: `python3 scripts/test-changed.py`, while you work
  and before you report. It runs the tests that can break by what differs
  from `origin/main`, Rinko's too. Its table names them by folder: when a
  change broke a test it left out, add that there. On Windows Python is
  `python`.
- Everything (`python3 scripts/test-all.py`, every test but Rinko's own,
  about a minute of tests after the build) only when `test-changed.py`'s
  table does not know the folder, or before a release.
- GitHub runs every test on three systems after each push. Read it in the
  background; fix a red job at once.
- The report says which of these ran and which did not.

- One build of everything at a time. After a change in gogo, the tests here
  take 20 GB while they compile and FanRust's 25 GB: run one, then the other.
  On 2027-01-02 both at once took all the memory of the user's PC. The compiler
  crashed, and so did the Storvald they worked in ("storvald was hung as I was
  clicking around tasks and crashed").

- To see a test go red, break the code here, not in a copy: a copy builds
  every outside crate again. One break, that one test, two minutes at most.
  Then put the code back and look at `git diff`: the user builds from this
  folder.
- A test that writes files deletes them when it passes. In Storvald it takes
  its folder from `own_folder` (`crates/storvald/tests/place/own_folder.rs`).
  Needed because the tests had left 32,000 folders on the user's PC.

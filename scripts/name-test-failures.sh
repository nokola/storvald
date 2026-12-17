#!/bin/sh
# Reads a `cargo test` output and writes each failing test, with its panic
# message, as an error note on the GitHub run.
#
# Needed because a run's log can be read only by the repository's admins,
# while its notes ("annotations") can be read by anyone, through the run's
# page and through GitHub's public API. A test that fails on Linux or
# macOS and passes on Windows is then found without asking for the log.
#
# GitHub keeps at most 10 error notes from one step: the first note names
# every failing test, the next ones hold the first panics. A test target
# that does not compile has no failing test, so its first `error` lines
# get a note of their own.
#
# Usage:  sh scripts/name-test-failures.sh test-output.txt
set -eu

awk '
# The text of a GitHub note: "%", CR and LF are written as %25, %0D, %0A.
function note_text(s) {
    sub(/\n+$/, "", s)
    gsub(/%/, "%25", s); gsub(/\r/, "%0D", s); gsub(/\n/, "%0A", s)
    return s
}
# A note title also stops at ":" and ",".
function note_title(s) {
    s = note_text(s); gsub(/:/, "%3A", s); gsub(/,/, "%2C", s)
    return s
}
{ sub(/\r$/, "") }

/^test .* \.\.\. FAILED$/ {
    failed[++failed_count] = $2
}
/^error: test failed, to rerun pass / {
    sub(/^error: test failed, to rerun pass /, "")
    targets[++target_count] = "cargo test " $0
}
/^error(\[E[0-9]+\])?: / && !/^error: test failed/ && !/^error: [0-9]+ targets? failed/ && build_count < 20 {
    build[++build_count] = $0
    keep_location = 1
    next
}
keep_location && /^ *--> / {
    build[++build_count] = $0
}
{ keep_location = 0 }

# A panic sits between "---- <test> stdout ----" and the next "----" line
# or the "failures:" line that closes the section.
/^---- .* stdout ----$/ {
    panic_name = $2
    panic_order[++panic_count] = panic_name
    panic_lines = 0
    next
}
/^failures:$/ { panic_name = "" }
panic_name != "" && !(panic_lines == 0 && /^$/) && !/^note: run with `RUST_BACKTRACE=1`/ && panic_lines < 25 {
    panic_text[panic_name] = panic_text[panic_name] $0 "\n"
    panic_lines++
}

END {
    if (failed_count > 0) {
        list = ""
        for (i = 1; i <= failed_count; i++) list = list failed[i] "\n"
        list = list "\n"
        for (i = 1; i <= target_count; i++) list = list targets[i] "\n"
        print "::error title=" note_title(failed_count " failing tests") "::" note_text(list)
        for (i = 1; i <= panic_count && i <= 8; i++) {
            name = panic_order[i]
            print "::error title=" note_title(name) "::" note_text(panic_text[name])
        }
    }
    if (build_count > 0) {
        text = ""
        for (i = 1; i <= build_count; i++) text = text build[i] "\n"
        print "::error title=" note_title("Build errors") "::" note_text(text)
    }
    if (failed_count == 0 && build_count == 0) {
        print "::error title=" note_title("No failing test found") "::" note_text("cargo test failed, and its output names no failing test and no build error: read the log.")
    }
}
' "$1"

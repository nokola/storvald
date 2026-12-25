#!/bin/bash
# Runs the Rinko in the Storvald `$1` as a person's PC does: on a project in a
# folder of its own, with nothing of this repository in reach. Saves a change while the
# project's program runs, and stops unless the program goes on with it. Then
# starts it a second time, and stops unless it runs before anything is read.
#
#     bash scripts/try-rinko.sh target/release/storvald
#
# Run by .github/workflows/test.yml before a Storvald is published. Needs Rust.
# Takes a `rinko` program too.
set -euo pipefail
place=$(mktemp -d)
trap 'end; rm -rf "$place"' EXIT
cp "$1" "$place/storvald.exe"
chmod +x "$place/storvald.exe"

# A crate of other people's, a derive, and a value that a change keeps.
mkdir -p "$place/moon/src"
cat > "$place/moon/Cargo.toml" <<'TOML'
[package]
name = "moon"
version = "0.1.0"
edition = "2024"

[dependencies]
serde = { version = "1", features = ["derive"] }
serde_json = "1"
TOML
cat > "$place/moon/src/main.rs" <<'RUST'
use std::time::Duration;

#[derive(serde::Serialize)]
struct Moon {
    stars: u32,
}

impl Moon {
    fn shine(&mut self) {
        self.stars += 1;
    }
}

fn main() {
    let mut moon = Moon { stars: 0 };
    loop {
        moon.shine();
        println!("{}", serde_json::to_string(&moon).unwrap());
        std::thread::sleep(Duration::from_millis(50));
    }
}
RUST

# Rinko ends when nobody talks to it any more.
start() {
    rm -f "$place/done"
    while [ ! -e "$place/done" ]; do sleep 0.2; done \
        | "$place/storvald.exe" rinko run --talk "$place/moon" > "$place/said.txt" 2> "$place/errors.txt" &
    rinko=$!
}
end() {
    touch "$place/done"
    wait
}

# Waits up to `$1` seconds, and no longer than Rinko runs, until it has said the
# words `$2`.
wait_for() {
    for _ in $(seq "$1"); do
        if grep -q "$2" "$place/said.txt"; then return; fi
        kill -0 "$rinko" 2> /dev/null || break
        sleep 1
    done
    echo "never came: $2"
    tail -n 20 "$place/said.txt" "$place/errors.txt"
    exit 1
}

# Saves the program with another number of stars each time.
save_step() {
    sed "s/+= .*;/+= $1;/" "$place/moon/src/main.rs" > "$place/main.rs"
    cat "$place/main.rs" > "$place/moon/src/main.rs"
    wait_for 60 '"changed"'
}

start
wait_for 900 '"started"'
wait_for 20 '{\\"stars\\":[0-9]'
save_step 1_000_000
# The first number after the change goes on from the last one before it: a
# program that had started again would say 1000000.
wait_for 20 '{\\"stars\\":1[0-9]\{6\}}'
if grep -q '{\\"stars\\":1000000}' "$place/said.txt"; then
    echo "the program started again"
    exit 1
fi
grep -E '"started"|"changed"' "$place/said.txt"
end

start
wait_for 60 '"started"'
if ! head -n 1 "$place/said.txt" | grep '"started"'; then
    echo "the second start did not show the program at once"
    head -n 5 "$place/said.txt"
    exit 1
fi
wait_for 20 '{\\"stars\\":1000000}'
save_step 1
wait_for 20 '{\\"stars\\":[0-9]*000001}'

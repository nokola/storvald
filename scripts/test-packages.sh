#!/bin/sh
# Packs each crate under crates/ the way `cargo publish` does, unpacks the
# packages, and runs `cargo test` in each one.
#
# Needed because a crates.io package carries one crate's folder and
# nothing around it. A test that reads `docs/` or `assets/` passes in the
# repository and fails for whoever downloads the crate, and nothing else
# notices: `cargo publish` builds the library and runs no test.
#
# `rinko` is installed from its package and runs a project live instead: its own
# tests take an hour, and are not in the package.
#
# Usage, from anywhere:  sh scripts/test-packages.sh   (needs `tar`)
#
# The packages are made from the files as they are now, committed or not.
# They are unpacked into target/package-tests; the build goes to
# target/package-tests-build, which is kept from one run to the next.
set -eu
cd "$(dirname "$0")/.."

# `rinko-player` has a version of its own.
version_of() {
    cargo pkgid -p "$1" | sed 's/.*[#@]//'
}

# Not those that go to nobody.
names=$(for dir in crates/*/; do
    grep -q '^publish = false' "$dir/Cargo.toml" || basename "$dir"
done)

packages=""
for name in $names; do
    packages="$packages -p $name"
done
# shellcheck disable=SC2086  # the list is split into words on purpose
cargo package $packages --no-verify --allow-dirty

out=target/package-tests
rm -rf "$out"
mkdir -p "$out/.cargo"
# Each package asks crates.io for the crates it needs. The ones made here
# are answered from the copies beside it, so that a version that is not
# published yet can be tested.
echo "[patch.crates-io]" > "$out/.cargo/config.toml"
for name in $names; do
    version=$(version_of "$name")
    tar -xzf "target/package/$name-$version.crate" -C "$out"
    echo "$name = { path = \"$name-$version\" }" >> "$out/.cargo/config.toml"
done
# Every unpacked file gets the time of this run.
#
# Needed because the files of a package carry one fixed time, whatever
# their content: cargo decides by that time whether to build again, so a
# second run at the same version tested the library built from the first
# run's sources against the new tests.
find "$out" -type f -exec touch {} +

CARGO_TARGET_DIR="$(pwd)/target/package-tests-build"
export CARGO_TARGET_DIR
for name in $names; do
    version=$(version_of "$name")
    if [ "$name" = rinko ]; then
        echo "=== the package of rinko $version runs a project live"
        (cd "$out" && cargo install --path "$name-$version" --root installed)
        # Rinko goes by CARGO_TARGET_DIR too: the project would be built in there.
        env -u CARGO_TARGET_DIR bash scripts/try-rinko.sh "$out/installed/bin/rinko"
        continue
    fi
    echo "=== cargo test on the package of $name $version"
    (cd "$out/$name-$version" && cargo test)
done
echo "=== the package of every crate works: $(echo $names)"

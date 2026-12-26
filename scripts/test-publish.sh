#!/bin/bash
# Tries what publishes a release (publish-release.sh, publish-system.sh and the
# workflow `stable`) from the first one on, with nothing sent anywhere: a
# stand-in for `gh` keeps each release as a folder, one for `git` says the
# version of the rules and skills, and the key is made here. Then what publishes
# the crates (new-crates.py, wait-for-tests.sh), with a folder for crates.io.
#
# Needed because a mistake in them shows after the merge, in a release that is
# gone or that no Storvald takes.
#
#     bash scripts/test-publish.sh
#
# Needs `openssl` 3, `unzip`, Python and cargo.
set -euo pipefail
root=$(cd "$(dirname "$0")/.." && pwd)
place=$(mktemp -d)
trap 'rm -rf "$place"' EXIT
# TMPDIR: what the scripts leave there goes with it.
export RELEASES="$place/releases" CHANGES="$place/changes.txt" TMPDIR="$place/tmp"
mkdir -p "$RELEASES" "$TMPDIR" "$place/bin" "$place/work"

# ---- the stand-ins

cat > "$place/bin/gh" <<'GH'
#!/bin/bash
# `gh release <what> <release> …`, as the scripts call it.
set -euo pipefail
what=$2 release=$RELEASES/$3
shift 3
if [ -e "$RELEASES/no-network" ]; then
    echo "error connecting to api.github.com" >&2
    exit 1
fi
if [ "$what" = create ]; then
    mkdir "$release"
elif [ ! -d "$release" ]; then
    echo "release not found" >&2
    exit 1
fi
case "$what" in
    view) ;;
    download)
        patterns=() to=
        while [ $# -gt 0 ]; do
            case "$1" in
                --pattern) patterns+=("$2") ;;
                --dir) to=$2 ;;
            esac
            shift 2
        done
        mkdir -p "$to"
        for pattern in "${patterns[@]:-*}"; do
            cp "$release"/$pattern "$to"
        done
        ;;
    upload)
        if [ -e "$release/$(basename "$1")" ] && [ "${2:-}" != --clobber ]; then
            echo "asset under the same name already exists" >&2
            exit 1
        fi
        cp "$1" "$release"
        ;;
    create)
        for file in "$@"; do
            case "$file" in dist/*) cp "$file" "$release" ;; esac
        done
        ;;
    delete) rm -r "$release" ;;
esac
GH
cat > "$place/bin/git" <<'GIT'
#!/bin/sh
# The count of the folder's changes is what the test wrote into a file.
case "$*" in
    *--count*) cat "$CHANGES" ;;
    rev-parse*) echo no-such-file ;;
esac
GIT
# On Windows `python3` may be a program that opens the store.
if ! python3 -c "" 2> /dev/null; then
    printf '#!/bin/sh\nexec python "$@"\n' > "$place/bin/python3"
fi
chmod +x "$place"/bin/*
export PATH="$place/bin:$PATH" GITHUB_SHA=0123456789abcdef

openssl genpkey -algorithm ed25519 -out "$place/key.pem" 2> /dev/null
openssl pkey -in "$place/key.pem" -pubout -out "$place/public.pem"

# ---- what the tests say

fail() {
    echo "FAILED: $*" >&2
    exit 1
}

# Runs script `$1` of scripts/ as GitHub does, in a checkout with the programs
# `$2` ("storvald-windows-x64.exe storvald-linux-x64") in dist/, each holding the
# words `$3`; the other arguments are the script's.
publish() {
    local script=$1 programs=$2 words=$3
    shift 3
    rm -rf "$place/work"
    mkdir -p "$place/work/dist" "$place/work/crates/storvald"
    cp -r "$root/scripts" "$root/CHANGELOG.md" "$root/Cargo.toml" "$place/work"
    cp -r "$root/crates/storvald/system" "$place/work/crates/storvald"
    for program in $programs; do
        echo "$program $words" > "$place/work/dist/$program"
    done
    (cd "$place/work" && sh "scripts/$script" "$@" > "$place/said.txt" 2>&1) || { cat "$place/said.txt"; return 1; }
}

release=$RELEASES/pre-release

# The names of what the release holds, but for the files it always has.
zips() {
    (cd "$release" && ls -- *.zip | tr '\n' ' ')
}

# The numbers, on one line.
numbers() {
    tr '\n' ' ' < "$1/latest.version.txt"
}

# The list of the release in folder `$1` is signed, and says what is there.
check_whole() {
    head -n -1 "$1/latest.jsonl" > "$place/said.jsonl"
    tail -n 1 "$1/latest.jsonl" | sed 's/.*:"\(.*\)"}/\1/' | python3 -c 'import sys; sys.stdout.buffer.write(bytes.fromhex(sys.stdin.read()))' > "$place/signature"
    openssl pkeyutl -verify -pubin -inkey "$place/public.pem" -rawin -in "$place/said.jsonl" -sigfile "$place/signature" > /dev/null || fail "the signature of $1"
    [ "$(grep -c signature "$1/latest.jsonl")" = 1 ] || fail "one signature in $1"
    python3 "$root/scripts/release-list.py" check "$1" || fail "$1 is not whole"
}

is() {
    [ "$1" = "$2" ] || fail "'$1', not '$2'"
}

three="storvald-windows-x64.exe storvald-linux-x64 storvald-macos-arm64"
three_zips="storvald-linux-x64.zip storvald-macos-arm64.zip storvald-windows-x64.zip "
echo 6 > "$CHANGES"

echo "with no key nothing is published"
publish publish-release.sh "$three" one pre-release 7
[ ! -e "$release" ] || fail "something was"
STORVALD_UPDATE_KEY=$(cat "$place/key.pem")
export STORVALD_UPDATE_KEY

echo "the first release"
publish publish-release.sh "$three" one pre-release 7
check_whole "$release"
is "$(numbers "$release")" "program: 7 system: 6 "
is "$(zips)" "$three_zips"

is "$(unzip -p "$release/storvald-windows-x64.zip" storvald.exe)" "storvald-windows-x64.exe one"
is "$(unzip -p "$release/storvald-linux-x64.zip" storvald)" "storvald-linux-x64 one"

echo "new rules come by themselves, and an older Storvald never comes back"
publish publish-release.sh "$three" two pre-release 8
is "$(numbers "$release")" "program: 8 system: 6 "
echo 7 > "$CHANGES"
publish publish-system.sh "" "" pre-release
check_whole "$release"
is "$(numbers "$release")" "program: 8 system: 7 "
publish publish-release.sh "$three" one pre-release 7
is "$(numbers "$release")" "program: 8 system: 7 "
is "$(unzip -p "$release/storvald-linux-x64.zip" storvald)" "storvald-linux-x64 two"

echo "a release that can't be read is not made anew"
touch "$RELEASES/no-network"
if publish publish-release.sh "$three" three pre-release 9 > /dev/null; then fail "it was made"; fi
rm "$RELEASES/no-network"
check_whole "$release"
is "$(numbers "$release")" "program: 8 system: 7 "

echo "stable is the pre-release as it is, and only a whole one"
sed -n '/run: |/,$p' "$root/.github/workflows/stable.yml" | sed '1d; s/^          //' > "$place/stable.sh"
stable() {
    rm -rf "$place/work/dist"
    (cd "$place/work" && bash -e "$place/stable.sh" > "$place/said.txt" 2>&1)
}
stable || { cat "$place/said.txt"; fail "stable"; }
check_whole "$RELEASES/stable"
is "$(numbers "$RELEASES/stable")" "program: 8 system: 7 "
is "$(cd "$RELEASES/stable" && ls -- *.zip | tr '\n' ' ')" "$(zips)"
echo more >> "$release/storvald-linux-x64.zip"
if stable; then fail "a release with another file than its list says became stable"; fi
grep -q "storvald-linux-x64.zip is not the one the list names" "$place/said.txt" || fail "it does not say why"

echo "a crate is published when its version is new"
index=$place/index
packages=$place/packages
on_crates_io() {
    mkdir -p "$index/${1:0:2}/${1:2:2}"
    echo "{\"name\":\"$1\",\"vers\":\"$2\"}" >> "$index/${1:0:2}/${1:2:2}/$1"
}
new_crates() {
    (cd "$root" && python3 scripts/new-crates.py "$index" "$packages")
}
version_of() {
    (cd "$root" && cargo pkgid -p "$1" | sed 's/.*[#@]//')
}
# It has a version of its own.
player=rinko-player-$(version_of rinko-player)
mkdir -p "$packages/rinko-player" "$place/$player"
cp -r "$root/crates/rinko-player/src" "$place/$player/src"
cp "$root/crates/rinko-player/Cargo.toml" "$place/$player/Cargo.toml.orig"
pack_player() {
    tar -czf "$packages/rinko-player/$player.crate" -C "$place" "$player"
}
pack_player
for dir in "$root"/crates/*/; do
    if ! grep -q '^publish = false' "$dir/Cargo.toml"; then
        name=$(basename "$dir")
        on_crates_io "$name" 0.0.1
        on_crates_io "$name" "$(version_of "$name")"
    fi
done
is "$(new_crates)" ""
rm "$index/go/go/gogo-ui" "$index/tu/rb/turbodot"
on_crates_io gogo-ui 0.0.1
on_crates_io turbodot 0.0.1
is "$(new_crates)" "-p gogo-ui -p turbodot"
rm "$index/go/go/gogo-ui"
if new_crates > /dev/null 2> "$place/said.txt"; then fail "turbodot goes out without a crate it needs"; fi
grep -q 'cargo publish -p gogo-ui' "$place/said.txt" || fail "it does not say what to do"
on_crates_io turbodot "$(version_of turbodot)"
is "$(new_crates 2> "$place/said.txt")" ""
grep -q 'cargo publish -p gogo-ui' "$place/said.txt" || fail "it says nothing of a crate that is not there"

echo "and never with an older one of a crate that has a version of its own"
on_crates_io gogo-ui 0.0.1
is "$(new_crates)" "-p gogo-ui"
echo "// Other code." >> "$place/$player/src/lib.rs"
pack_player
if new_crates > /dev/null 2> "$place/said.txt"; then fail "it goes out with an old rinko-player"; fi
grep -q 'Raise `version`' "$place/said.txt" || fail "it does not say what to do"

echo "and only when the tests passed"
cat > "$place/bin/gh" <<'GH'
#!/bin/sh
# `gh run list` and `gh run view`, as wait-for-tests.sh calls them.
case "$2" in
    list) [ "$STATUS" = none ] || echo "5 $STATUS" ;;
    view) printf '%b' "$JOBS" ;;
esac
GH
# Whether they did, for a run that is `$1` with the jobs `$2`.
have_passed() {
    STATUS=$1 JOBS=$2 TRIES=1 PAUSE=0 sh "$root/scripts/wait-for-tests.sh" "$GITHUB_SHA" > "$place/said.txt"
}
passed="success test (windows-latest)\nsuccess packages\nfailure publish\ncancelled build-mac (macos-latest)\n"
have_passed completed "$passed" || { cat "$place/said.txt"; fail "a Mac there was none of holds it up"; }
if have_passed in_progress "$passed"; then fail "it does not wait"; fi
if NOT_THERE=1 have_passed none "$passed"; then fail "a commit without a run of the tests passes"; fi
grep -q 'No tests ran' "$place/said.txt" || fail "it does not say that no tests ran"
if have_passed completed "${passed}failure test (ubuntu-latest)\n"; then fail "a red test does not stop it"; fi
grep -q 'failure test (ubuntu-latest)' "$place/said.txt" || fail "it does not say which"
if have_passed completed "${passed}cancelled test (ubuntu-latest)\n"; then fail "a test that did not run does not stop it"; fi

echo "all is as it should be"

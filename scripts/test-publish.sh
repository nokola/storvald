#!/bin/bash
# Tries what publishes a release (publish-release.sh, publish-system.sh,
# publish-rinko.sh and the workflow `stable`) from the first one on, with
# nothing sent anywhere: a stand-in for `gh` keeps each release as a folder, one
# for `git` says the versions, and the key is made here.
#
# Needed because a mistake in them shows after the merge, in a release that is
# gone or that no Storvald takes.
#
#     bash scripts/test-publish.sh
#
# Needs `openssl` 3, `unzip` and Python.
set -euo pipefail
root=$(cd "$(dirname "$0")/.." && pwd)
place=$(mktemp -d)
trap 'rm -rf "$place"' EXIT
# TMPDIR: what the scripts leave there goes with it.
export RELEASES="$place/releases" CHANGES="$place/changes" TMPDIR="$place/tmp"
mkdir -p "$RELEASES" "$CHANGES" "$TMPDIR" "$place/bin" "$place/work"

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
    delete-asset) rm "$release/$1" ;;
esac
GH
cat > "$place/bin/git" <<'GIT'
#!/bin/sh
# The count of a folder's changes is what the test wrote into a file.
case "$*" in
    *--count*rinko*) cat "$CHANGES/rinko" ;;
    *--count*) cat "$CHANGES/system" ;;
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
# `$2` ("storvald-windows-x64.exe rinko-linux-x64") in dist/, each holding the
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
echo 6 > "$CHANGES/system"
echo 12 > "$CHANGES/rinko"

echo "with no key nothing is published"
publish publish-release.sh "$three" one pre-release 7
publish publish-rinko.sh rinko-linux-x64 one pre-release
[ ! -e "$release" ] || fail "something was"
STORVALD_UPDATE_KEY=$(cat "$place/key.pem")
export STORVALD_UPDATE_KEY

echo "a Rinko waits for the first release"
if publish publish-rinko.sh rinko-linux-x64 one pre-release > /dev/null; then fail "it was published"; fi

echo "the first release"
publish publish-release.sh "$three" one pre-release 7
check_whole "$release"
is "$(numbers "$release")" "program: 7 system: 6 "
is "$(zips)" "$three_zips"

echo "Rinko comes into it, for the systems that built one"
publish publish-rinko.sh "rinko-windows-x64.exe rinko-linux-x64" one pre-release
check_whole "$release"
is "$(numbers "$release")" "program: 7 system: 6 rinko: 12 "
is "$(zips)" "rinko-12-linux-x64.zip rinko-12-windows-x64.zip $three_zips"
is "$(unzip -p "$release/rinko-12-windows-x64.zip" rinko.exe)" "rinko-windows-x64.exe one"
is "$(unzip -p "$release/rinko-12-linux-x64.zip" rinko)" "rinko-linux-x64 one"

echo "a system that was missing is added, and what is there stays"
publish publish-rinko.sh "rinko-windows-x64.exe rinko-macos-arm64" two pre-release
check_whole "$release"
is "$(zips)" "rinko-12-linux-x64.zip rinko-12-macos-arm64.zip rinko-12-windows-x64.zip $three_zips"
is "$(unzip -p "$release/rinko-12-windows-x64.zip" rinko.exe)" "rinko-windows-x64.exe one"
before=$(cat "$release/latest.jsonl")
publish publish-rinko.sh rinko-macos-arm64 three pre-release
is "$(cat "$release/latest.jsonl")" "$before"

echo "Rinko stays through a new Storvald and through new rules"
publish publish-release.sh "$three" two pre-release 8
check_whole "$release"
is "$(numbers "$release")" "program: 8 system: 6 rinko: 12 "
is "$(unzip -p "$release/rinko-12-windows-x64.zip" rinko.exe)" "rinko-windows-x64.exe one"
echo 7 > "$CHANGES/system"
publish publish-system.sh "" "" pre-release
check_whole "$release"
is "$(numbers "$release")" "program: 8 system: 7 rinko: 12 "
publish publish-release.sh "$three" one pre-release 7
is "$(numbers "$release")" "program: 8 system: 7 rinko: 12 "

echo "a newer Rinko takes the place of the older one, and never the other way"
echo 13 > "$CHANGES/rinko"
publish publish-rinko.sh "rinko-windows-x64.exe rinko-linux-x64" four pre-release
check_whole "$release"
is "$(numbers "$release")" "program: 8 system: 7 rinko: 13 "
is "$(zips)" "rinko-13-linux-x64.zip rinko-13-windows-x64.zip $three_zips"
echo 12 > "$CHANGES/rinko"
publish publish-rinko.sh rinko-macos-arm64 five pre-release
is "$(numbers "$release")" "program: 8 system: 7 rinko: 13 "

echo "a release that can't be read is not made anew"
touch "$RELEASES/no-network"
if publish publish-release.sh "$three" three pre-release 9 > /dev/null; then fail "it was made"; fi
rm "$RELEASES/no-network"
check_whole "$release"
is "$(numbers "$release")" "program: 8 system: 7 rinko: 13 "

echo "stable is the pre-release as it is, and only a whole one"
sed -n '/run: |/,$p' "$root/.github/workflows/stable.yml" | sed '1d; s/^          //' > "$place/stable.sh"
stable() {
    rm -rf "$place/work/dist"
    (cd "$place/work" && bash -e "$place/stable.sh" > "$place/said.txt" 2>&1)
}
stable || { cat "$place/said.txt"; fail "stable"; }
check_whole "$RELEASES/stable"
is "$(numbers "$RELEASES/stable")" "program: 8 system: 7 rinko: 13 "
is "$(cd "$RELEASES/stable" && ls -- *.zip | tr '\n' ' ')" "$(zips)"
rm "$release/rinko-13-linux-x64.zip"
if stable; then fail "a release without one of its files became stable"; fi
grep -q "rinko-13-linux-x64.zip is missing" "$place/said.txt" || fail "it does not say why"

echo "all is as it should be"

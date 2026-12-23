#!/bin/sh
# Builds and tests the TurboDot templates (`templates/turbodot-*`), each as the
# project of its own that a person gets.
#
#     sh scripts/test-templates.sh               with this repository's crates
#     sh scripts/test-templates.sh --published   with crates.io's
#
# TEMPLATE=turbodot-game tests that one alone. TEMPLATE_TEST_ARGS is handed on to
# `cargo test`: `-- --ignored` draws their pictures, which needs a graphics card.
#
# The first is for a change here, and before a release: does the next version
# break them? The second is what people get, and GitHub runs it at each push
# (.github/workflows/templates.yml).
#
# Copies them into target/templates and builds there, in one folder for both:
# they use the same crates.
set -eu
cd "$(dirname "$0")/.."

# Files both have, word for word: a fix in one is for the other too.
for file in .github/workflows/release.yml .gitignore .storvald/run.txt build.rs src/main.rs src/updates.rs ui/look.gogo ui/update_line.gogo; do
    if ! cmp -s "templates/turbodot-app/$file" "templates/turbodot-game/$file"; then
        echo "templates/turbodot-app/$file and templates/turbodot-game/$file differ: make them the same" >&2
        exit 1
    fi
done

out=target/templates
mkdir -p "$out"
for template in templates/${TEMPLATE:-turbodot-*}/; do
    name=$(basename "$template")
    rm -rf "${out:?}/$name"
    cp -R "$template" "$out/$name"
    # A workspace of its own: this repository is around it.
    printf '\n[workspace]\n' >> "$out/$name/Cargo.toml"
    if [ "${1:-}" != --published ]; then
        printf '\n[patch.crates-io]\n' >> "$out/$name/Cargo.toml"
        for crate in turbodot gogo-ui gogo-text gogo-wgpu gogo-edit; do
            echo "$crate = { path = \"../../../crates/$crate\" }" >> "$out/$name/Cargo.toml"
        done
    fi
    echo "=== $name"
    (cd "$out/$name" && CARGO_TARGET_DIR=../build cargo test ${TEMPLATE_TEST_ARGS:-})
done

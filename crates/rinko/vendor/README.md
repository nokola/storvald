# `ra_ap_hir_ty`, with three changes

rust-analyzer's crate that works out types, version 0.0.373 as crates.io has
it, and `ra_ap_hir_ty.patch`. `[patch.crates-io]` in `../Cargo.toml` and
in the repository's puts it in the place of crates.io's.

The changes are marked `RINKO` in its source:

1. **Each interner has answers of its own** (`next_solver/interner.rs`).
   rust-analyzer keeps what its trait solver worked out for all queries of a
   thread. A query that gets such an answer does not know what it was made
   from, and is not made again when an edit changes it: after `type Item = u32`
   became `u64`, live code still gave the value 4 bytes.
2. **A specialized `impl` leaves a type to a more general one**
   (`next_solver/solver.rs`), as in rustc. Without it `pages.iter().flatten()`
   can't run: `core` has three `impl`s of `FuseImpl` for `Fuse`, and only the
   most general one says what `Item` is.
3. **A constant among the arguments is a generic parameter's value**
   (`infer/callee.rs`): `vget_lane_u64(vector, 0)` means
   `vget_lane_u64::<0>(vector)`. rust-analyzer knows which argument it is, and
   leaves its value out of the type. Without it no `HashMap` works on a Mac.

## Take a newer version

All `ra_ap_*` crates have to be of one version: change them in `../Cargo.toml`
first. Then, here:

```sh
version=0.0.373
rm -r ra_ap_hir_ty
curl -L https://static.crates.io/crates/ra_ap_hir_ty/ra_ap_hir_ty-$version.crate | tar xz
mv ra_ap_hir_ty-$version ra_ap_hir_ty
patch -p1 -d ra_ap_hir_ty < ra_ap_hir_ty.patch
cd .. && cargo test --test same_as_rustc --test live
```

If the patch had to change, write it anew: `diff -ru` of crates.io's folder and
this one.

## Is a change still needed?

Take it out, and run `RINKO_ONLY=edits cargo test --test same_as_rustc` for
the first one, `RINKO_ONLY=everyday` for the second and
`RINKO_ONLY=constants_among_arguments` for the third. Green: rust-analyzer does
it by now. With none needed, delete this folder and the `[patch.crates-io]`.

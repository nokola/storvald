//! Places in the source of `core`, `alloc` and `std` that rust-analyzer can't
//! read, in words that it can.

/// What stands there, and what to put in its place. The meaning is the same,
/// and no line moves: a panic's place stays right.
const FIXES: [(&str, &str); 6] = [
    // It does not know this attribute, and so finds the macros of `alloc` that
    // have it too late for `alloc` itself to use them.
    ("#[rustc_diagnostic_opaque]", ""),
    // It looks for the name where the macro is used, not where it is written.
    (
        "const_eval_select(($($val,)*), compiletime, runtime)",
        "$crate::intrinsics::const_eval_select(($($val,)*), compiletime, runtime)",
    ),
    // Of two impls, one of them more special, it takes neither.
    ("FuseImpl::try_fold(self, acc, fold)", "<Self as FuseImpl<I>>::try_fold(self, acc, fold)"),
    ("FuseImpl::try_rfold(self, acc, fold)", "<Self as FuseImpl<I>>::try_rfold(self, acc, fold)"),
    // It does not look for the type that `type Name = impl …` stands for. Here
    // it is a closure that holds one `Capture`: a struct with one looks the
    // same in memory.
    (
        "pub(super) type LazyResolve = impl (FnOnce() -> Capture) + Send + Sync + UnwindSafe;",
        "pub(super) struct LazyResolve(Capture);",
    ),
    (
        "#[define_opaque(LazyResolve)]
    pub(super) fn lazy_resolve(mut capture: Capture) -> LazyResolve {
        move || {",
        "pub(super) fn lazy_resolve(capture: Capture) -> LazyResolve { LazyResolve(capture) }
    impl FnOnce<()> for LazyResolve { type Output = Capture;
        extern \"rust-call\" fn call_once(self, _: ()) -> Capture { let mut capture = self.0;",
    ),
];

/// The text of a file of the standard library as rust-analyzer should get it.
/// `None`: as it is.
pub fn readable(text: &str) -> Option<String> {
    let mut fixed: Option<String> = None;
    for (from, to) in FIXES {
        let now: &str = fixed.as_deref().unwrap_or(text);
        if now.contains(from) {
            fixed = Some(now.replace(from, to));
        }
    }
    fixed
}

//! Bytes that belong to something larger.

use std::fmt;
use std::ops::{Deref, Range};
use std::sync::Arc;

/// Some bytes of a message, in the memory that it came in. That one is freed
/// with the last of its parts.
///
/// Needed because the code of a large program is 20,000 functions: memory of
/// their own for each takes time, and leaves holes when it is freed.
///
/// WARNING: what stays for long needs an `own` copy. Else a few bytes hold on to
/// a message of 30 MB.
#[derive(Clone, Default)]
pub struct Part {
    whole: Arc<Vec<u8>>,
    range: Range<usize>,
}

impl Part {
    /// WARNING: panics where `whole` ends before `range` does.
    pub fn of(whole: &Arc<Vec<u8>>, range: Range<usize>) -> Part {
        assert!(range.start <= range.end && range.end <= whole.len());
        Part { whole: whole.clone(), range }
    }

    /// The same bytes in memory of their own.
    pub fn own(&self) -> Part {
        self.to_vec().into()
    }
}

impl Deref for Part {
    type Target = [u8];

    fn deref(&self) -> &[u8] {
        &self.whole[self.range.clone()]
    }
}

impl From<Vec<u8>> for Part {
    fn from(bytes: Vec<u8>) -> Part {
        Part { range: 0..bytes.len(), whole: Arc::new(bytes) }
    }
}

impl PartialEq for Part {
    fn eq(&self, other: &Part) -> bool {
        **self == **other
    }
}

impl fmt::Debug for Part {
    fn fmt(&self, to: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Debug::fmt(&**self, to)
    }
}

//! The way from a local to a part of what it holds.

use std::hash::{Hash, Hasher};
use std::ops::{Deref, DerefMut};

use smallvec::SmallVec;

use super::Part;

/// A list of parts, most often none or one.
///
/// Needed because a round keeps millions of steps, and each has a few of
/// these: it takes 16 bytes, and only a longer one has memory of its own.
#[derive(Clone, Debug, Default)]
pub struct Path<'db>(Parts<'db>);

#[derive(Clone, Debug, Default)]
enum Parts<'db> {
    #[default]
    None,
    One([Part<'db>; 1]),
    More(Box<SmallVec<[Part<'db>; 4]>>),
}

impl<'db> Path<'db> {
    pub fn new() -> Path<'db> {
        Path::default()
    }

    pub fn as_slice(&self) -> &[Part<'db>] {
        self
    }

    pub fn push(&mut self, part: Part<'db>) {
        match &mut self.0 {
            Parts::None => self.0 = Parts::One([part]),
            Parts::One([first]) => self.0 = Parts::More(Box::new(SmallVec::from_slice(&[*first, part]))),
            Parts::More(parts) => parts.push(part),
        }
    }

    pub fn pop(&mut self) -> Option<Part<'db>> {
        let last: Part<'db> = *self.last()?;
        self.truncate(self.len() - 1);
        Some(last)
    }

    pub fn truncate(&mut self, len: usize) {
        if len < self.len() {
            *self = self[..len].iter().copied().collect();
        }
    }
}

impl<'db> Deref for Path<'db> {
    type Target = [Part<'db>];

    fn deref(&self) -> &[Part<'db>] {
        match &self.0 {
            Parts::None => &[],
            Parts::One(one) => one,
            Parts::More(parts) => parts,
        }
    }
}

impl<'db> DerefMut for Path<'db> {
    fn deref_mut(&mut self) -> &mut [Part<'db>] {
        match &mut self.0 {
            Parts::None => &mut [],
            Parts::One(one) => one,
            Parts::More(parts) => parts,
        }
    }
}

impl PartialEq for Path<'_> {
    fn eq(&self, other: &Path<'_>) -> bool {
        **self == **other
    }
}

impl Eq for Path<'_> {}

impl Hash for Path<'_> {
    fn hash<H: Hasher>(&self, to: &mut H) {
        (**self).hash(to);
    }
}

impl<'db> Extend<Part<'db>> for Path<'db> {
    fn extend<I: IntoIterator<Item = Part<'db>>>(&mut self, parts: I) {
        parts.into_iter().for_each(|part| self.push(part));
    }
}

impl<'db> FromIterator<Part<'db>> for Path<'db> {
    fn from_iter<I: IntoIterator<Item = Part<'db>>>(parts: I) -> Path<'db> {
        let mut path = Path::new();
        path.extend(parts);
        path
    }
}

impl<'a, 'db> IntoIterator for &'a Path<'db> {
    type Item = &'a Part<'db>;
    type IntoIter = std::slice::Iter<'a, Part<'db>>;

    fn into_iter(self) -> Self::IntoIter {
        self.iter()
    }
}

impl<'a, 'db> IntoIterator for &'a mut Path<'db> {
    type Item = &'a mut Part<'db>;
    type IntoIter = std::slice::IterMut<'a, Part<'db>>;

    fn into_iter(self) -> Self::IntoIter {
        self.iter_mut()
    }
}

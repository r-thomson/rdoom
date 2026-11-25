use std::any::type_name;
use std::cmp::Ordering;
use std::fmt;
use std::hash::{Hash, Hasher};
use std::marker::PhantomData;
use std::num::NonZeroU32;
use std::ops;

/// An index that only fits collections of the right kind, so indexing the
/// wrong collection is a compile-time error.
///
/// An `Index<K>` has a kind `K`, which can be any type. An element type
/// implements `Indexed` to choose which kind of index indexes it. `Vec`s,
/// slices and arrays of that type then accept that kind of index, and no
/// other.
pub struct Index<K> {
	/// The index plus one, so `Option<Index>` needs no extra space.
	index: NonZeroU32,
	_marker: PhantomData<fn() -> K>,
}

/// Declares which kind of `Index` indexes collections of this type.
///
/// A type is often its own kind (`type Kind = Self`). Give parallel
/// collections' element types the same kind, so one index reaches every one of
/// them.
pub trait Indexed {
	type Kind;
}

impl<K> Index<K> {
	pub fn new(index: usize) -> Self {
		let index = u32::try_from(index)
			.ok()
			.and_then(|index| NonZeroU32::MIN.checked_add(index))
			.expect("index out of range");
		Index { index, _marker: PhantomData }
	}

	pub fn index(self) -> usize {
		(self.index.get() - 1) as usize
	}
}

impl<K> Clone for Index<K> {
	fn clone(&self) -> Self {
		*self
	}
}

impl<K> Copy for Index<K> {}

impl<K> PartialEq for Index<K> {
	fn eq(&self, other: &Self) -> bool {
		self.index == other.index
	}
}

impl<K> Eq for Index<K> {}

impl<K> PartialOrd for Index<K> {
	fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
		Some(self.cmp(other))
	}
}

impl<K> Ord for Index<K> {
	fn cmp(&self, other: &Self) -> Ordering {
		self.index.cmp(&other.index)
	}
}

impl<K> Hash for Index<K> {
	fn hash<H: Hasher>(&self, state: &mut H) {
		self.index.hash(state);
	}
}

impl<K> fmt::Debug for Index<K> {
	fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
		let kind = type_name::<K>().rsplit("::").next().unwrap();
		write!(f, "Index<{kind}>({})", self.index())
	}
}

// Indexing for vectors

impl<T: Indexed> ops::Index<Index<T::Kind>> for Vec<T> {
	type Output = T;

	fn index(&self, index: Index<T::Kind>) -> &T {
		&self[index.index()]
	}
}

impl<T: Indexed> ops::IndexMut<Index<T::Kind>> for Vec<T> {
	fn index_mut(&mut self, index: Index<T::Kind>) -> &mut T {
		&mut self[index.index()]
	}
}

// Indexing for slices and arrays

impl<T: Indexed> ops::Index<Index<T::Kind>> for [T] {
	type Output = T;

	fn index(&self, index: Index<T::Kind>) -> &T {
		&self[index.index()]
	}
}

impl<T: Indexed> ops::IndexMut<Index<T::Kind>> for [T] {
	fn index_mut(&mut self, index: Index<T::Kind>) -> &mut T {
		&mut self[index.index()]
	}
}

#[cfg(test)]
#[allow(clippy::useless_vec)]
mod tests {
	use super::*;

	#[derive(Debug, PartialEq)]
	struct Foo(i32);

	impl Indexed for Foo {
		type Kind = Foo;
	}

	type FooId = Index<Foo>;

	#[test]
	fn index_vec() {
		let mut vec = vec![Foo(1), Foo(2), Foo(3)];
		let i = FooId::new(1);

		vec[i].0 = 5;
		assert_eq!(vec[i], Foo(5));
	}

	#[test]
	fn index_slices_and_arrays() {
		let mut array = [Foo(1), Foo(2), Foo(3)];
		let i = FooId::new(1);

		array[i].0 = 5;
		assert_eq!(array[i], Foo(5));

		let slice = &mut array[0..3];
		slice[i].0 += 1;
		assert_eq!(slice[i], Foo(6));
		assert_eq!(array[i], Foo(6));
	}

	#[test]
	fn debug() {
		assert_eq!(format!("{:?}", FooId::new(3)), "Index<Foo>(3)");
	}

	#[test]
	fn option_has_no_overhead() {
		assert_eq!(size_of::<FooId>(), 4);
		assert_eq!(size_of::<Option<FooId>>(), 4);
	}
}

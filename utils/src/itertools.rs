//! Extra iterator adaptors.

use std::iter::{Fuse, FusedIterator};

pub trait IteratorExt: Iterator {
	/// Returns an iterator that pairs each item with the next, and the last item
	/// with the first.
	///
	/// Each item is cloned, so iterate over references if needed.
	///
	/// ```
	/// use utils::itertools::IteratorExt;
	///
	/// let pairs: Vec<_> = [1, 2, 3].into_iter().circular_pairwise().collect();
	/// assert_eq!(pairs, [(1, 2), (2, 3), (3, 1)]);
	/// ```
	fn circular_pairwise(self) -> CircularPairwise<Self>
	where
		Self: Sized,
		Self::Item: Clone,
	{
		CircularPairwise { inner: self.fuse(), first: None, prev: None }
	}
}

impl<I: Iterator> IteratorExt for I {}

#[derive(Debug, Clone)]
pub struct CircularPairwise<I: Iterator> {
	inner: Fuse<I>,
	first: Option<I::Item>,
	prev: Option<I::Item>,
}

impl<I: Iterator> Iterator for CircularPairwise<I>
where
	I::Item: Clone,
{
	type Item = (I::Item, I::Item);

	fn next(&mut self) -> Option<Self::Item> {
		if self.prev.is_none() {
			// Not started yet, or already finished
			let first = self.inner.next()?;
			self.first = Some(first.clone());
			self.prev = Some(first);
		}

		let prev = self.prev.take()?;
		match self.inner.next() {
			Some(item) => {
				self.prev = Some(item.clone());
				Some((prev, item))
			}
			None => self.first.take().map(|first| (prev, first)),
		}
	}

	fn size_hint(&self) -> (usize, Option<usize>) {
		let (lower, upper) = self.inner.size_hint();
		// If we're mid-iteration, we need to add one for the closing pair
		let closing = usize::from(self.first.is_some());
		(lower.saturating_add(closing), upper.and_then(|upper| upper.checked_add(closing)))
	}
}

impl<I: Iterator> FusedIterator for CircularPairwise<I> where I::Item: Clone {}

#[cfg(test)]
mod tests {
	use super::*;
	use std::cell::Cell;

	#[test]
	fn empty_iterator_has_no_pairs() {
		assert_eq!(std::iter::empty::<i32>().circular_pairwise().count(), 0);
	}

	#[test]
	fn single_item_pairs_with_itself() {
		let mut pairs = [7].iter().circular_pairwise();
		assert_eq!(pairs.next(), Some((&7, &7)));
		assert_eq!(pairs.next(), None);
		assert_eq!(pairs.next(), None);
	}

	#[test]
	fn runs_adaptors_once_per_item() {
		let calls = Cell::new(0);
		let iterator = (0..4).inspect(|_| calls.set(calls.get() + 1));
		assert_eq!(iterator.circular_pairwise().count(), 4);
		assert_eq!(calls.get(), 4);
	}

	#[test]
	fn size_hint_counts_remaining_pairs() {
		let mut pairs = [1, 2, 3].iter().circular_pairwise();
		assert_eq!(pairs.size_hint(), (3, Some(3)));
		pairs.next();
		assert_eq!(pairs.size_hint(), (2, Some(2)));
		pairs.next();
		pairs.next();
		assert_eq!(pairs.size_hint(), (0, Some(0)));
	}
}

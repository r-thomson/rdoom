use std::fmt;
use std::hash::{Hash, Hasher};
use std::marker::PhantomData;
use std::mem;
use std::num::NonZeroU32;
use std::ops::{Index, IndexMut};

/// A generational arena that stores values in a contiguous array. Values are
/// referenced via `Key`, which is returned on insert. Free slots are safely
/// reused, keeping the in-memory representation compact.
pub struct Arena<T> {
	slots: Vec<Slot<T>>,
	/// Index of the most recently freed slot.
	free_head_index: Option<u32>,
}

/// Handle to a value in an `Arena`. If the value has been removed, the handle
/// will resolve to nothing.
pub struct Key<T> {
	index: u32,
	generation: NonZeroU32,
	_marker: PhantomData<fn() -> T>,
}

struct Slot<T> {
	generation: NonZeroU32,
	entry: Entry<T>,
}

enum Entry<T> {
	Occupied(T),
	Free { next_free_index: Option<u32> },
}

#[allow(dead_code)]
impl<T> Arena<T> {
	pub const fn new() -> Self {
		Arena { slots: Vec::new(), free_head_index: None }
	}

	pub fn contains(&self, key: Key<T>) -> bool {
		self.get(key).is_some()
	}

	pub fn get(&self, key: Key<T>) -> Option<&T> {
		match self.slots.get(key.index as usize)? {
			Slot { generation, entry: Entry::Occupied(value) } if *generation == key.generation => {
				Some(value)
			}
			_ => None,
		}
	}

	pub fn get_mut(&mut self, key: Key<T>) -> Option<&mut T> {
		match self.slots.get_mut(key.index as usize)? {
			Slot { generation, entry: Entry::Occupied(value) } if *generation == key.generation => {
				Some(value)
			}
			_ => None,
		}
	}

	pub fn insert(&mut self, value: T) -> Key<T> {
		let index = match self.free_head_index {
			Some(free_head_index) => {
				let slot = &mut self.slots[free_head_index as usize];
				let Entry::Free { next_free_index } = slot.entry else { unreachable!() };
				slot.entry = Entry::Occupied(value);
				self.free_head_index = next_free_index;
				free_head_index
			}
			None => {
				// No free slot, so extend the array
				let next_index = u32::try_from(self.slots.len()).expect("Arena is full");
				let slot = Slot { generation: NonZeroU32::MIN, entry: Entry::Occupied(value) };
				self.slots.push(slot);
				next_index
			}
		};

		Key { index, generation: self.slots[index as usize].generation, _marker: PhantomData }
	}

	/// Returns an iterator over every (key, value) pair, in no particular order.
	pub fn iter(&self) -> impl Iterator<Item = (Key<T>, &T)> {
		self.slots.iter().enumerate().filter_map(|(index, slot)| match &slot.entry {
			Entry::Occupied(value) => Some((
				Key { index: index as u32, generation: slot.generation, _marker: PhantomData },
				value,
			)),
			Entry::Free { .. } => None,
		})
	}

	/// Returns an iterator over every (key, value) pair, in no particular order.
	pub fn iter_mut(&mut self) -> impl Iterator<Item = (Key<T>, &mut T)> {
		self.slots.iter_mut().enumerate().filter_map(|(index, slot)| match &mut slot.entry {
			Entry::Occupied(value) => Some((
				Key { index: index as u32, generation: slot.generation, _marker: PhantomData },
				value,
			)),
			Entry::Free { .. } => None,
		})
	}

	/// Returns an iterator over every value, in no particular order.
	pub fn values(&self) -> impl Iterator<Item = &T> {
		self.slots.iter().filter_map(|slot| match &slot.entry {
			Entry::Occupied(value) => Some(value),
			Entry::Free { .. } => None,
		})
	}

	/// Returns an iterator over every value, in no particular order.
	pub fn values_mut(&mut self) -> impl Iterator<Item = &mut T> {
		self.slots.iter_mut().filter_map(|slot| match &mut slot.entry {
			Entry::Occupied(value) => Some(value),
			Entry::Free { .. } => None,
		})
	}

	pub fn remove(&mut self, key: Key<T>) -> Option<T> {
		let slot = self.slots.get_mut(key.index as usize)?;
		if slot.generation != key.generation || matches!(slot.entry, Entry::Free { .. }) {
			return None;
		}

		let free = Entry::Free { next_free_index: self.free_head_index };
		let Entry::Occupied(value) = mem::replace(&mut slot.entry, free) else { unreachable!() };

		// On overflow, wrap around to the first generation, skipping zero
		slot.generation = slot.generation.checked_add(1).unwrap_or(NonZeroU32::MIN);
		self.free_head_index = Some(key.index);
		Some(value)
	}
}

impl<T> Index<Key<T>> for Arena<T> {
	type Output = T;

	#[track_caller]
	fn index(&self, key: Key<T>) -> &T {
		match self.get(key) {
			Some(value) => value,
			None => panic!("Arena does not contain {key:?}"),
		}
	}
}

impl<T> IndexMut<Key<T>> for Arena<T> {
	#[track_caller]
	fn index_mut(&mut self, key: Key<T>) -> &mut T {
		match self.get_mut(key) {
			Some(value) => value,
			None => panic!("Arena does not contain {key:?}"),
		}
	}
}

impl<T> Default for Arena<T> {
	fn default() -> Self {
		Arena::new()
	}
}

impl<T> Clone for Key<T> {
	fn clone(&self) -> Self {
		*self
	}
}

impl<T> Copy for Key<T> {}

impl<T> PartialEq for Key<T> {
	fn eq(&self, other: &Self) -> bool {
		self.index == other.index && self.generation == other.generation
	}
}

impl<T> Eq for Key<T> {}

impl<T> Hash for Key<T> {
	fn hash<H: Hasher>(&self, state: &mut H) {
		self.index.hash(state);
		self.generation.hash(state);
	}
}

impl<T> fmt::Debug for Key<T> {
	fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
		write!(f, "Key({}.{})", self.index, self.generation)
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn insert_new_slot() {
		let mut arena = Arena::new();
		let a = arena.insert("a");
		let b = arena.insert("b");

		assert!(arena.contains(a));
		assert!(arena.contains(b));
		assert_eq!(arena.get(a), Some(&"a"));
		assert_eq!(arena.get(b), Some(&"b"));
	}

	#[test]
	fn insert_reused_slot() {
		let mut arena = Arena::new();
		let a = arena.insert("a");
		arena.remove(a);
		let b = arena.insert("b");

		assert_eq!(b.index, a.index);
		assert_ne!(b.generation, a.generation);
		assert!(!arena.contains(a));
		assert!(arena.contains(b));
		assert_eq!(arena.get(a), None);
		assert_eq!(arena.get(b), Some(&"b"));
		assert_eq!(arena.remove(a), None);
	}

	#[test]
	fn removed_key_resolves_to_nothing() {
		let mut arena = Arena::new();
		let a = arena.insert("a");

		assert_eq!(arena.remove(a), Some("a"));
		assert!(!arena.contains(a));
		assert_eq!(arena.get(a), None);
		assert_eq!(arena.remove(a), None);
	}

	#[test]
	fn insert_and_remove_multiple() {
		let mut arena = Arena::new();
		let a = arena.insert("a");
		let b = arena.insert("b");
		arena.remove(a);
		arena.remove(b);
		let c = arena.insert("c");
		let d = arena.insert("d");
		let e = arena.insert("e");

		assert_eq!(arena.get(a), None);
		assert_eq!(arena.get(b), None);
		assert_eq!(arena.get(c), Some(&"c"));
		assert_eq!(arena.get(d), Some(&"d"));
		assert_eq!(arena.get(e), Some(&"e"));
	}

	#[test]
	fn iter_pairs_live_keys_with_values() {
		let mut arena = Arena::new();
		let a = arena.insert(1);
		let b = arena.insert(2);
		arena.remove(a);
		let c = arena.insert(3);

		let mut pairs: Vec<(Key<i32>, i32)> =
			arena.iter().map(|(key, &value)| (key, value)).collect();
		pairs.sort_by_key(|&(_, value)| value);
		assert_eq!(pairs, [(b, 2), (c, 3)]);

		let mut pairs: Vec<(Key<i32>, i32)> =
			arena.iter_mut().map(|(key, &mut value)| (key, value)).collect();
		pairs.sort_by_key(|&(_, value)| value);
		assert_eq!(pairs, [(b, 2), (c, 3)]);
	}

	#[test]
	fn values_skips_removed_values() {
		let mut arena = Arena::new();
		let a = arena.insert(1);
		arena.insert(2);
		arena.insert(3);
		arena.remove(a);

		let mut values: Vec<i32> = arena.values().copied().collect();
		values.sort();
		assert_eq!(values, [2, 3]);

		let mut values: Vec<i32> = arena.values_mut().map(|value| *value).collect();
		values.sort();
		assert_eq!(values, [2, 3]);
	}

	#[test]
	fn index_live_key() {
		let mut arena = Arena::new();
		let a = arena.insert(1);

		assert_eq!(arena[a], 1);
		arena[a] = 2;
		assert_eq!(arena[a], 2);
	}

	#[test]
	#[should_panic]
	fn index_removed_key_panics() {
		let mut arena = Arena::new();
		let a = arena.insert(1);
		arena.remove(a);
		let _ = arena[a];
	}

	#[test]
	#[should_panic]
	fn index_mut_removed_key_panics() {
		let mut arena = Arena::new();
		let a = arena.insert(1);
		arena.remove(a);
		arena[a] = 2;
	}

	#[test]
	fn option_key_has_no_overhead() {
		assert_eq!(mem::size_of::<Option<Key<()>>>(), mem::size_of::<Key<()>>());
	}
}

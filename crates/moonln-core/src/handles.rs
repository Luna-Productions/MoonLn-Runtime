//! Generation-checked handle table.
//!
//! A host never holds a pointer into runtime memory: it holds an index plus a
//! generation. Removing an object bumps the generation, so a handle kept past its
//! object's life resolves to [`Status::STALE_HANDLE`] instead of a dangling
//! reference (ADR-0003, `R-03`).

use moonln_abi_types::{Handle, Status};

use crate::error::Error;

/// Slots and generations for objects of one kind.
#[derive(Debug)]
pub struct Table<T> {
    slots: Vec<Slot<T>>,
    free: Vec<u32>,
}

#[derive(Debug)]
struct Slot<T> {
    generation: u32,
    value: Option<T>,
}

impl<T> Table<T> {
    /// An empty table.
    pub fn new() -> Self {
        Self {
            slots: Vec::new(),
            free: Vec::new(),
        }
    }

    /// Stores `value` and returns its handle.
    pub fn insert(&mut self, value: T) -> Handle {
        if let Some(index) = self.free.pop() {
            let slot = &mut self.slots[index as usize];
            slot.value = Some(value);
            return Handle {
                index,
                generation: slot.generation,
            };
        }
        // `Handle` carries a `u32` index, so the slot count must fit. Reaching the
        // limit needs 2^32 live-or-retired slots, which is unreachable in practice;
        // an explicit failure is still better than a silent truncation.
        let index = u32::try_from(self.slots.len())
            .expect("handle index space is exhausted: the table holds 2^32 slots");
        self.slots.push(Slot {
            generation: 1,
            value: Some(value),
        });
        Handle {
            index,
            generation: 1,
        }
    }

    /// Borrows the object a handle names.
    ///
    /// Errors with [`Status::STALE_HANDLE`] when the handle names an empty slot,
    /// a slot reused by another object, or an index this table never handed out.
    pub fn get(&self, handle: Handle) -> Result<&T, Error> {
        self.resolve(handle)
    }

    /// Borrows the object a handle names, mutably.
    pub fn get_mut(&mut self, handle: Handle) -> Result<&mut T, Error> {
        let index = self.checked_index(handle)?;
        Ok(self.slots[index]
            .value
            .as_mut()
            .expect("checked_index proved the slot is occupied"))
    }

    /// Removes the object a handle names and invalidates the handle.
    pub fn remove(&mut self, handle: Handle) -> Result<T, Error> {
        let index = self.checked_index(handle)?;
        let slot = &mut self.slots[index];
        let value = slot.value.take().expect("checked_index proved occupancy");
        // Bumping on removal is what makes a stale handle detectable: the next
        // object in this slot gets a generation the old handle does not name.
        // Generation 0 is the all-zero handle a host uses for "none", so a slot
        // whose generation cannot advance is retired rather than reused: reusing it
        // would let `Handle::default()` resolve to a live object.
        if let Some(next) = slot.generation.checked_add(1) {
            slot.generation = next;
            self.free.push(handle.index);
        }
        Ok(value)
    }

    /// Number of live objects.
    pub fn len(&self) -> usize {
        self.slots
            .iter()
            .filter(|slot| slot.value.is_some())
            .count()
    }

    /// Whether the table holds no live object.
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    fn resolve(&self, handle: Handle) -> Result<&T, Error> {
        let index = self.checked_index(handle)?;
        Ok(self.slots[index]
            .value
            .as_ref()
            .expect("checked_index proved the slot is occupied"))
    }

    fn checked_index(&self, handle: Handle) -> Result<usize, Error> {
        let stale = || {
            Error::new(
                Status::STALE_HANDLE,
                format!(
                    "handle {}/{} does not name a live object",
                    handle.index, handle.generation
                ),
            )
        };
        let slot = self.slots.get(handle.index as usize).ok_or_else(stale)?;
        if slot.generation != handle.generation || slot.value.is_none() {
            return Err(stale());
        }
        Ok(handle.index as usize)
    }
}

impl<T> Default for Table<T> {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
impl<T> Table<T> {
    /// Forces a slot's generation and returns the handle that names it, so
    /// exhaustion is testable without 4 billion removals. Test-only: production
    /// code can only reach this state by bumping.
    fn force_generation(&mut self, handle: Handle, generation: u32) -> Handle {
        self.slots[handle.index as usize].generation = generation;
        Handle {
            index: handle.index,
            generation,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Table;

    #[test]
    fn a_handle_resolves_to_its_object() {
        let mut table = Table::new();
        let handle = table.insert(7_i64);
        assert_eq!(*table.get(handle).expect("live"), 7);
        assert_eq!(table.len(), 1);
    }

    #[test]
    fn a_removed_handle_is_stale_not_dangling() {
        let mut table = Table::new();
        let handle = table.insert(7_i64);
        assert_eq!(table.remove(handle).expect("live"), 7);
        let error = table.get(handle).expect_err("removed");
        assert_eq!(error.status, moonln_abi_types::Status::STALE_HANDLE);
        assert!(table.is_empty());
    }

    #[test]
    fn a_reused_slot_does_not_revive_the_old_handle() {
        let mut table = Table::new();
        let first = table.insert(1_i64);
        table.remove(first).expect("live");
        let second = table.insert(2_i64);
        assert_eq!(second.index, first.index, "the slot is reused");
        assert_ne!(second.generation, first.generation);
        assert_eq!(*table.get(second).expect("live"), 2);
        assert_eq!(
            table.get(first).expect_err("stale").status,
            moonln_abi_types::Status::STALE_HANDLE
        );
    }

    #[test]
    fn an_index_never_issued_is_stale() {
        let mut table = Table::new();
        table.insert(1_i64);
        let foreign = moonln_abi_types::Handle {
            index: 99,
            generation: 1,
        };
        assert_eq!(
            table.get(foreign).expect_err("stale").status,
            moonln_abi_types::Status::STALE_HANDLE
        );
    }

    #[test]
    fn mutation_through_a_handle_reaches_the_object() {
        let mut table = Table::new();
        let handle = table.insert(1_i64);
        *table.get_mut(handle).expect("live") = 5;
        assert_eq!(*table.get(handle).expect("live"), 5);
    }

    #[test]
    fn an_exhausted_slot_is_retired_instead_of_wrapping_to_zero() {
        let mut table = Table::new();
        let handle = table.insert(1_i64);
        let handle = table.force_generation(handle, u32::MAX);
        assert_eq!(table.remove(handle).expect("live"), 1);

        let next = table.insert(2_i64);
        assert_ne!(
            next.index, handle.index,
            "a slot whose generation cannot advance must never be reused"
        );
        assert_eq!(next.generation, 1, "a fresh slot starts at generation 1");
        assert_eq!(*table.get(next).expect("live"), 2);
    }

    #[test]
    fn the_all_zero_handle_never_names_a_live_object() {
        // `Handle::default()` is 0/0, which hosts use for "no handle". If a live
        // object could carry generation 0, that sentinel would resolve to it.
        let mut table = Table::new();
        let handle = table.insert(1_i64);
        assert_eq!(handle.index, 0, "the first object takes slot 0");
        assert_ne!(handle.generation, 0);
        assert_eq!(
            table
                .get(moonln_abi_types::Handle::default())
                .unwrap_err()
                .status,
            moonln_abi_types::Status::STALE_HANDLE
        );
    }
}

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
        let index = self.slots.len() as u32;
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
        slot.generation = slot.generation.wrapping_add(1);
        self.free.push(handle.index);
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
}

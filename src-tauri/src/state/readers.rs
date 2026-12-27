//! The library's connections that only read.

use gu_core::locked;
use gu_library::{Library, Restriction};
use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Mutex, MutexGuard, TryLockError};

/// How many screens can read at the same time.
const COUNT: usize = 3;

/// SQLite reads on one connection at a time: with a single one, a slow list or a game file on a
/// sleeping disk kept every other screen waiting, and so did a write. Each of these has its own
/// lock, and sees what was written as soon as it is.
pub(super) struct Readers {
    all: Vec<Mutex<Library>>,
    next: AtomicUsize,
}

impl Readers {
    /// The library must exist: open the one that writes first.
    pub fn open(db: &Path, r: Restriction) -> gu_library::Result<Self> {
        let one = |_| {
            let mut lib = Library::open_read_only(db)?;
            lib.set_restriction(r);
            Ok(Mutex::new(lib))
        };
        Ok(Self {
            all: (0..COUNT).map(one).collect::<gu_library::Result<_>>()?,
            next: AtomicUsize::new(0),
        })
    }

    /// One that is free, else the next in turn.
    pub fn get(&self) -> MutexGuard<'_, Library> {
        for reader in &self.all {
            match reader.try_lock() {
                Ok(lib) => return lib,
                Err(TryLockError::Poisoned(e)) => return e.into_inner(),
                Err(TryLockError::WouldBlock) => {}
            }
        }
        locked(&self.all[self.next.fetch_add(1, Ordering::Relaxed) % COUNT])
    }

    /// What the mode hides (kid mode), for all of them.
    pub fn set_restriction(&self, r: Restriction) {
        for reader in &self.all {
            locked(reader).set_restriction(r);
        }
    }
}

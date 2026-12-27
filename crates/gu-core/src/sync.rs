//! Locks.

use std::sync::{Mutex, MutexGuard};

/// The lock, even if a thread that held it panicked: what it protects is still the best known
/// state, and one failed task must not stop the app.
pub fn locked<T: ?Sized>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_panic_does_not_close_the_lock() {
        let m = Mutex::new(1);
        let failed = std::thread::scope(|s| {
            s.spawn(|| {
                let _held = m.lock();
                panic!("while it holds the lock");
            })
            .join()
        });
        assert!(failed.is_err());
        *locked(&m) += 1;
        assert_eq!(*locked(&m), 2);
    }
}

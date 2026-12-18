//! Small helpers shared by the oneshot, the channel, and the driver.

use std::sync::{Mutex, MutexGuard, PoisonError};

/// Locks `mutex`, ignoring poison: every critical section here leaves its state consistent, and a
/// panic elsewhere must not turn into a second panic in a destructor.
pub(crate) fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

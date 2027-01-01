//! Locks that outlive a failure. When a thread stops while it holds one, the others must still be able to finish their work, tell
//! the player what went wrong and leave: a second failure on the way out would end the program without a word.
use std::{sync::{Condvar, Mutex, MutexGuard}, time::Duration};
pub trait Hold<T> { fn hold(&self) -> MutexGuard<'_, T>; }
impl<T> Hold<T> for Mutex<T> { #[inline] fn hold(&self) -> MutexGuard<'_, T> { self.lock().unwrap_or_else(|e| e.into_inner()) } }
pub trait Rest {
    /// Waits to be called.
    fn rest<'a, T>(&self, g: MutexGuard<'a, T>) -> MutexGuard<'a, T>;
    /// The same, for this long at most.
    fn rest_for<'a, T>(&self, g: MutexGuard<'a, T>, most: Duration) -> MutexGuard<'a, T>;
}
impl Rest for Condvar {
    fn rest<'a, T>(&self, g: MutexGuard<'a, T>) -> MutexGuard<'a, T> { self.wait(g).unwrap_or_else(|e| e.into_inner()) }
    fn rest_for<'a, T>(&self, g: MutexGuard<'a, T>, most: Duration) -> MutexGuard<'a, T> { self.wait_timeout(g, most).unwrap_or_else(|e| e.into_inner()).0 }
}

//! # Mutex locking and unlocking functions.
//! ## Authors
//! * © Stephen Marz - 1 July 2026

use core::{
    cell::UnsafeCell,
    mem::MaybeUninit,
    ops::{Deref, DerefMut},
    ptr::read_volatile,
    sync::atomic::{AtomicBool, AtomicU8, Ordering},
};

// ==============================================================================
// Mutex
// ==============================================================================

#[derive(Debug)]
pub struct Mutex<T: ?Sized> {
    locked: AtomicBool,
    data: UnsafeCell<T>,
}

/// RAII guard returned by [`Mutex::lock`] and [`Mutex::try_lock`].
///
/// Releasing the guard (via `drop` or end of scope) performs two operations
/// in this exact order:
///
/// 1. Releases the spinlock (`locked = false`).
/// 2. Restores the interrupt state saved when the lock was acquired.
#[derive(Debug)]
pub struct MutexGuard<'a, T: ?Sized> {
    mutex: &'a Mutex<T>,
}

// SAFETY: Mutex<T> is Send + Sync if T: Send — the spinlock
// mechanism provides the necessary mutual exclusion across cores and ISRs.
unsafe impl<T: ?Sized + Send> Send for Mutex<T> {}
unsafe impl<T: ?Sized + Send> Sync for Mutex<T> {}

// SAFETY: MutexGuard gives exclusive access — safe to send if T: Send.
// Sync requires T: Sync since multiple threads could observe the guard's
// Deref target simultaneously (in theory; in practice the lock prevents this).
unsafe impl<T: ?Sized + Send> Send for MutexGuard<'_, T> {}
unsafe impl<T: ?Sized + Sync> Sync for MutexGuard<'_, T> {}

impl<T> Mutex<T> {
    /// Creates a new, unlocked mutex wrapping `value`.
    ///
    /// `const fn` — suitable for use in `static` initializers.
    pub const fn new(value: T) -> Self {
        Mutex {
            locked: AtomicBool::new(false),
            data: UnsafeCell::new(value),
        }
    }

    /// Creates a new mutex that is **pre-locked**.
    ///
    /// Useful for sequencing: one core creates the mutex locked, performs
    /// setup work, then calls [`force_unlock`](Mutex::force_unlock) to
    /// release a waiting core.
    pub const fn new_locked(value: T) -> Self {
        Mutex {
            locked: AtomicBool::new(true),
            data: UnsafeCell::new(value),
        }
    }

    /// Force-unlock the mutex without going through a guard.
    ///
    /// # Safety
    ///
    /// The caller must guarantee no other core holds the lock and that the
    /// protected data is in a consistent state. Intended for:
    /// - Deadlock recovery.
    /// - Releasing a `new_locked` mutex after setup is complete.
    pub unsafe fn force_unlock(&self) {
        self.locked.store(false, Ordering::Release);
    }
}

impl<T: ?Sized> Mutex<T> {
    /// Acquire the mutex, spinning until the lock is obtained.
    ///
    /// Interrupts are NOT disabled. The returned [`MutexGuard`] will release
    /// the lock when dropped.
    ///
    /// # Deadlock
    ///
    /// If the same core attempts to acquire a mutex it already holds (directly
    /// or via an interrupt handler), it will spin forever. This is the same
    /// behavior as Linux spinlocks.
    pub fn lock(&self) -> MutexGuard<'_, T> {
        while self
            .locked
            .compare_exchange_weak(false, true, Ordering::Acquire, Ordering::Relaxed)
            .is_err()
        {
            // Yield the pipeline while the lock is contended.
            // On x86-64: emits `pause` (reduces speculation, saves power).
            // On RISC-V: emits `nop` or a fence hint depending on the toolchain.
            core::hint::spin_loop();
        }

        MutexGuard { mutex: self }
    }

    /// Attempt to acquire the mutex without spinning.
    ///
    /// Returns `Some(guard)` if the lock was free and is now held, or `None`
    /// if the lock was already taken.
    pub fn try_lock(&self) -> Option<MutexGuard<'_, T>> {
        if self
            .locked
            .compare_exchange(false, true, Ordering::Acquire, Ordering::Relaxed)
            .is_ok()
        {
            Some(MutexGuard { mutex: self })
        } else {
            // cs drops here and interrupts restored before we return None.
            None
        }
    }

    /// Returns `true` if the mutex is currently locked.
    ///
    /// This is inherently racy — the state may change between the load and
    /// any subsequent operation. Suitable only for diagnostics / assertions.
    pub fn is_locked(&self) -> bool {
        self.locked.load(Ordering::Relaxed)
    }
}

// ==============================================================================
// MutexGuard — Drop, Deref, DerefMut
// ==============================================================================

impl<T: ?Sized> core::convert::AsRef<T> for MutexGuard<'_, T> {
    /// Returns a reference to the underlying data.
    ///
    /// The returned reference is valid for the lifetime of the guard.
    fn as_ref(&self) -> &T {
        unsafe { &*self.mutex.data.get() }
    }
}

impl<T: ?Sized> core::convert::AsMut<T> for MutexGuard<'_, T> {
    /// Returns a mutable reference to the underlying data.
    ///
    /// The returned reference is valid for the lifetime of the guard.
    fn as_mut(&mut self) -> &mut T {
        // SAFETY: We hold the spinlock, so we have exclusive mutable access.
        unsafe { &mut *self.mutex.data.get() }
    }
}

impl<T: ?Sized> Drop for MutexGuard<'_, T> {
    /// Release the spinlock.
    ///
    /// This runs BEFORE `_cs` is dropped, guaranteeing:
    ///   1. Spinlock released  (this impl)
    ///   2. Interrupts restored (`_cs` field drop)
    ///
    /// Equivalent to `spin_unlock_irqrestore(&lock, flags)`.
    fn drop(&mut self) {
        // Release ordering ensures all writes inside the critical section
        // are visible to the next core that acquires the lock.
        self.mutex.locked.store(false, Ordering::Release);
        // _cs is dropped after this function returns, restoring IRQ state.
    }
}

impl<T: ?Sized> Deref for MutexGuard<'_, T> {
    type Target = T;

    fn deref(&self) -> &T {
        // SAFETY: We hold the spinlock, so we have exclusive access.
        self.as_ref()
    }
}

impl<T: ?Sized> DerefMut for MutexGuard<'_, T> {
    fn deref_mut(&mut self) -> &mut T {
        // SAFETY: We hold the spinlock, so we have exclusive mutable access.
        self.as_mut()
    }
}

/// ### Watch a variable until it changes
///
/// Spin loop keeps reading value until it changes to the given value.
pub fn spin_watch<T>(val: &T, change_to: T)
where
    T: PartialEq,
{
    unsafe {
        while read_volatile(val) != change_to {
            core::hint::spin_loop();
        }
    }
}

// Three-state machine stored in the atomic:
const UNINITIALIZED: u8 = 0;
const INITIALIZING: u8 = 1;
const INITIALIZED: u8 = 2;

/// A write-once static cell.
///
/// `T` must be `Send` for `OnceLock<T>` to be `Send + Sync`; i.e. safe
/// to share across cores. Your `Console` already implements both.
#[derive(Debug)]
pub struct OnceLock<T> {
    state: AtomicU8,
    data: UnsafeCell<MaybeUninit<T>>,
}

// SAFETY:
//   The atomic state machine ensures at most one writer and that all readers
//   see a fully initialized value. T must be Send for cross-core sharing.
unsafe impl<T: Send> Send for OnceLock<T> {}
unsafe impl<T: Send + Sync> Sync for OnceLock<T> {}

impl<T> Default for OnceLock<T> {
    fn default() -> Self {
        Self::new()
    }
}

impl<T> OnceLock<T> {
    /// Create an uninitialized cell.
    ///
    /// This is `const` so it can be used directly in a `static`:
    /// ```rust
    /// static FOO: OnceLock<Console> = OnceLock::new();
    /// ```
    pub const fn new() -> Self {
        Self {
            state: AtomicU8::new(UNINITIALIZED),
            data: UnsafeCell::new(MaybeUninit::uninit()),
        }
    }

    /// Create a cell that is already initialized with `value`.
    ///
    /// This is not `const` because it calls `write()` on the `UnsafeCell`, which is not a `const fn`.
    /// ```rust
    /// let cell = OnceLock::new_with(Console::new(device));
    /// ```
    pub fn new_with(value: T) -> Self {
        let cell = Self::new();
        // SAFETY: We have exclusive access to the cell during construction.
        unsafe {
            (*cell.data.get()).write(value);
        }
        cell.state.store(INITIALIZED, Ordering::Release);
        cell
    }

    /// Initialize the cell with `value`.
    ///
    /// Returns `Ok(())` if this call won the race and initialized the cell.
    /// Returns `Err(value)` if the cell was already initialized or another
    /// core is currently initializing it, and the value is returned to the
    /// caller so it can be dropped or reused.
    ///
    /// # Panics
    ///
    /// Does not panic. All failure modes return `Err`.
    pub fn set(&self, value: T) -> Result<(), T> {
        // Attempt to claim the INITIALIZING slot.
        match self.state.compare_exchange(
            UNINITIALIZED,
            INITIALIZING,
            Ordering::AcqRel,
            Ordering::Acquire,
        ) {
            Ok(_) => {
                // We won the race — write the value.
                unsafe { (*self.data.get()).write(value) };
                // Publish: flip to INITIALIZED. Release ensures the write
                // above is visible to any core that observes INITIALIZED.
                self.state.store(INITIALIZED, Ordering::Release);
                Ok(())
            }
            Err(_) => {
                // Either already initialized or another core is mid-init.
                Err(value)
            }
        }
    }

    /// Returns a reference to the value if initialized, or `None`.
    ///
    /// The `Acquire` load synchronizes with the `Release` store in `set()`,
    /// so the returned reference is always fully initialized.
    pub fn get(&self) -> Option<&T> {
        if self.state.load(Ordering::Acquire) == INITIALIZED {
            // SAFETY: state == INITIALIZED guarantees the write in set()
            // completed and is visible due to Acquire/Release pairing.
            Some(unsafe { (*self.data.get()).assume_init_ref() })
        } else {
            None
        }
    }

    /// Gets the mutable reference to the underlying value.
    ///
    /// Returns `None` if the cell is uninitialized.
    ///
    /// This method never blocks. Since it borrows the `OnceLock` mutably,
    /// it is statically guaranteed that no active borrows to the `OnceLock`
    /// exist, including from other threads.
    pub fn get_mut(&mut self) -> Option<&mut T> {
        if self.initialized() {
            // Safe b/c checked initialized and we have a unique access
            Some(unsafe { (*self.data.get_mut()).assume_init_mut() })
        } else {
            None
        }
    }

    /// Returns a reference to the value, initializing it with `f` if needed.
    ///
    /// If two cores race here, only one will call `f` — the other will spin
    /// until the first core finishes, then return the initialized value.
    ///
    /// This is the right call when you want a guaranteed reference back:
    /// ```rust (notest)
    /// let console = CONSOLE.get_or_init(|| Console::new(init_uart(BASE)));
    /// ```
    pub fn get_or_init<F: FnOnce() -> T>(&self, f: F) -> &T {
        // Fast path — already initialized.
        if self.state.load(Ordering::Acquire) == INITIALIZED {
            return unsafe { (*self.data.get()).assume_init_ref() };
        }

        // Try to claim INITIALIZING.
        if self
            .state
            .compare_exchange(
                UNINITIALIZED,
                INITIALIZING,
                Ordering::AcqRel,
                Ordering::Acquire,
            )
            .is_ok()
        {
            // We won — initialize.
            unsafe { (*self.data.get()).write(f()) };
            self.state.store(INITIALIZED, Ordering::Release);
        } else {
            // Another core is initializing — spin until it finishes.
            // In a kernel this is extremely short (a handful of cycles).
            while self.state.load(Ordering::Acquire) != INITIALIZED {
                core::hint::spin_loop();
            }
        }

        unsafe { (*self.data.get()).assume_init_ref() }
    }

    /// Takes the value out of the cell, leaving it uninitialized.
    ///
    /// Returns `Some(value)` if the cell was initialized, or `None` if it was uninitialized.
    ///
    /// This method never blocks. Since it borrows the `OnceLock` mutably,
    /// it is statically guaranteed that no active borrows to the `OnceLock`
    /// exist, including from other threads.
    pub fn take(&mut self) -> Option<T> {
        if self.initialized() {
            self.state.store(UNINITIALIZED, Ordering::Release);
            // SAFETY: `self.data` is initialized and contains a valid `T`.
            // `self.state` is reset, so `initialized()` will be false again
            // which prevents the value from being read twice.
            unsafe { Some((*self.data.get()).assume_init_read()) }
        } else {
            None
        }
    }

    /// Returns `true` if the cell has been initialized.
    pub fn initialized(&self) -> bool {
        self.state.load(Ordering::Acquire) == INITIALIZED
    }
}

impl<T> Drop for OnceLock<T> {
    fn drop(&mut self) {
        // `get_mut` bypasses atomics since we have exclusive access via &mut.
        if self.initialized() {
            // SAFETY: we have &mut self so no other references exist.
            unsafe { (*self.data.get()).assume_init_drop() };
        }
    }
}

pub type OnceMutex<T> = OnceLock<Mutex<T>>;

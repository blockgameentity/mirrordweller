//! Keeping what the process holds close to what it uses.
//!
//! glibc gives every thread its own heap and keeps freed memory in it. With some
//! forty threads that came to more than the app itself uses, so they share two
//! heaps, and large blocks go back to the system as soon as they are free.

#[cfg(all(target_os = "linux", target_env = "gnu"))]
mod glibc {
    use std::ffi::c_int;

    const M_TRIM_THRESHOLD: c_int = -1;
    const M_MMAP_THRESHOLD: c_int = -3;
    const M_ARENA_MAX: c_int = -8;
    const LARGE: c_int = 128 * 1024;

    extern "C" {
        fn mallopt(param: c_int, value: c_int) -> c_int;
        fn malloc_trim(pad: usize) -> c_int;
    }

    pub fn keep_small() {
        for (param, value) in [
            (M_ARENA_MAX, 2),
            (M_TRIM_THRESHOLD, LARGE),
            (M_MMAP_THRESHOLD, LARGE),
        ] {
            // SAFETY: glibc's own setter, with parameters and values it documents.
            unsafe { mallopt(param, value) };
        }
    }

    pub fn give_back() {
        // SAFETY: takes no pointers and locks the heaps it walks.
        unsafe { malloc_trim(0) };
    }
}

/// Call first thing in `main`: heaps already handed to threads stay.
pub fn keep_small() {
    #[cfg(all(target_os = "linux", target_env = "gnu"))]
    glibc::keep_small();
}

/// Returns what is free to the system. Takes a few milliseconds, so not on the
/// window's thread.
pub fn give_back() {
    #[cfg(all(target_os = "linux", target_env = "gnu"))]
    glibc::give_back();
}

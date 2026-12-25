#[cfg(any(test, target_env = "musl"))]
mod compare;
#[cfg(any(test, target_env = "musl"))]
mod copy;
#[cfg(all(test, not(target_env = "musl")))]
pub mod counted;

#[cfg(target_env = "musl")]
mod exported {
    use std::ffi::{c_int, c_void};

    #[cfg(target_arch = "x86_64")]
    #[unsafe(no_mangle)]
    unsafe extern "C" fn memcpy(to: *mut c_void, from: *const c_void, count: usize) -> *mut c_void {
        unsafe { super::copy::forward(to.cast(), from.cast(), count) }
        to
    }

    #[unsafe(no_mangle)]
    unsafe extern "C" fn memmove(to: *mut c_void, from: *const c_void, count: usize) -> *mut c_void {
        unsafe { super::copy::either_way(to.cast(), from.cast(), count) }
        to
    }

    #[unsafe(no_mangle)]
    unsafe extern "C" fn memcmp(left: *const c_void, right: *const c_void, count: usize) -> c_int {
        unsafe { super::compare::order(left.cast(), right.cast(), count) }
    }

    #[unsafe(no_mangle)]
    unsafe extern "C" fn bcmp(left: *const c_void, right: *const c_void, count: usize) -> c_int {
        unsafe { super::compare::order(left.cast(), right.cast(), count) }
    }
}

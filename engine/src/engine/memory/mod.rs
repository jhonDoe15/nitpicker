#[cfg(any(test, target_env = "musl"))]
mod compare;
#[cfg(any(test, target_env = "musl"))]
mod copy;

#[cfg(target_env = "musl")]
mod exported {
    use std::ffi::c_int;

    #[cfg(target_arch = "x86_64")]
    #[unsafe(no_mangle)]
    unsafe extern "C" fn memcpy(to: *mut u8, from: *const u8, count: usize) -> *mut u8 {
        unsafe { super::copy::forward(to, from, count) }
        to
    }

    #[unsafe(no_mangle)]
    unsafe extern "C" fn memmove(to: *mut u8, from: *const u8, count: usize) -> *mut u8 {
        unsafe { super::copy::either_way(to, from, count) }
        to
    }

    #[unsafe(no_mangle)]
    unsafe extern "C" fn memcmp(left: *const u8, right: *const u8, count: usize) -> c_int {
        unsafe { super::compare::order(left, right, count) }
    }

    #[unsafe(no_mangle)]
    unsafe extern "C" fn bcmp(left: *const u8, right: *const u8, count: usize) -> c_int {
        unsafe { super::compare::order(left, right, count) }
    }
}

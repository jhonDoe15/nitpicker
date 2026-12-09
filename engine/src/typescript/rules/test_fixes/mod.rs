//! Test-code rules that offer an ESLint fix.
mod hermetic_git;
mod no_test_retry;
mod object_keys;
mod tsconfig_pins;

pub use hermetic_git::check as hermetic_git_in_tests;
pub use no_test_retry::check as no_test_retry;
pub use tsconfig_pins::check as test_tsconfig_pins_lib_and_types;

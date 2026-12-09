//! The test timeout rules: `no-raised-test-timeout` for timeouts a test file declares past the ceilings of its test
//! project, The ceilings come from the project's timeout policy, which the JavaScript side resolves into settings.
pub mod raised;
mod raised_fix;

//! The test timeout rules: `no-raised-test-timeout` for timeouts a test file declares past the ceilings of its test
//! project, and `require-test-process-timeout` for synchronous subprocesses a test starts without a timeout. The
//! ceilings come from the project's timeout policy, which the JavaScript side resolves into settings.
pub mod process;
mod process_fix;
pub mod raised;
mod raised_fix;

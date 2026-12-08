//! Rules about child processes, promises, timers, listeners, streams, fan-out and resource release. They all read
//! the ESTree-shaped view.
mod debounce;
mod handles;
mod lifecycles;
mod registrations;
mod registry;
mod cleanup;
mod descriptors;
mod disposal;
mod lifetimes;
mod backoff;
mod processes;
mod release;
mod timers;
mod time;
mod unique_names;
mod walk;

use super::Rule;

pub const RULES: &[(&str, Rule)] = &[
    ("no-cleanup-skipped-on-failure", cleanup::skipped_on_failure::check),
    ("no-task-outliving-resource", lifetimes::no_task_outliving_resource::check),
    ("no-unclosed-file-descriptor", descriptors::no_unclosed_file_descriptor::check),
    ("no-use-after-await-when-disposed", disposal::no_use_after_await_when_disposed::check),
    ("no-growing-process-arguments", processes::arguments::no_growing_process_arguments::check),
    ("no-head-cut-error-output", processes::messages::no_head_cut_error_output::check),
    ("no-overflowing-backoff", backoff::no_overflowing_backoff::check),
    ("no-release-outside-finally", release::outside_finally::check),
    ("no-uncleared-timeout", timers::uncleared_timeout::check),
    ("no-unguarded-registry-delete", registry::unguarded_delete::check),
    ("no-per-call-registration", registrations::per_call::check),
    ("no-per-call-debounce", debounce::per_call::check),
    ("release-listeners-on-close", handles::release_listeners_on_close::check),
    ("no-cleanup-skipped-on-failure", cleanup::skipped_on_failure::check),
    ("no-overflowing-backoff", backoff::no_overflowing_backoff::check),
    ("no-time-only-unique-name", unique_names::no_time_only_unique_name),
    ("no-utc-date-as-local-date", time::no_utc_date_as_local_date::check),
];

//! Rules about child processes, promises, timers, listeners, streams, fan-out and resource release. They all read
//! the ESTree-shaped view.
mod backoff;
mod batches;
mod cancellation;
mod child_heaps;
mod concurrency;
mod cleanup;
mod debounce;
mod descriptors;
mod disposal;
pub(crate) mod globals;
mod executors;
mod function_values;
mod handles;
mod heavy_steps;
mod lifecycles;
mod lifetimes;
mod processes;
mod registrations;
mod races;
mod registry;
mod release;
mod stream_rows;
mod sync_apis;
mod time;
mod timers;
mod unique_names;
mod walk;
mod wall_clock;

use super::Rule;

pub const RULES: &[(&str, Rule)] = &[
    ("no-all-or-nothing-batch", batches::no_all_or_nothing_batch::check),
    ("no-buffered-growing-output", processes::output::no_buffered_growing_output::check),
    ("no-child-exit-event", processes::events::no_child_exit_event::check),
    ("no-child-wait-after-local-work", heavy_steps::no_child_wait_after_local_work::check),
    ("no-cleanup-skipped-on-failure", cleanup::skipped_on_failure::check),
    ("no-growing-process-arguments", processes::arguments::no_growing_process_arguments::check),
    ("no-head-cut-error-output", processes::messages::no_head_cut_error_output::check),
    ("no-overflowing-backoff", backoff::no_overflowing_backoff::check),
    ("no-per-call-debounce", debounce::per_call::check),
    ("no-per-call-registration", registrations::per_call::check),
    ("no-release-outside-finally", release::outside_finally::check),
    ("no-status-only-spawn-check", processes::results::no_status_only_spawn_check::check),
    ("no-stderr-as-failure", processes::results::no_stderr_as_failure::check),
    ("no-collected-stream-rows", stream_rows::no_collected_stream_rows::check),
    ("no-sync-node-api-in-async", sync_apis::no_sync_node_api_in_async::check),
    ("no-task-outliving-resource", lifetimes::no_task_outliving_resource::check),
    ("no-time-only-unique-name", unique_names::no_time_only_unique_name),
    ("no-unbatched-heavy-run", heavy_steps::no_unbatched_heavy_run::check),
    ("no-uncleared-timeout", timers::uncleared_timeout::check),
    ("no-unclosed-file-descriptor", descriptors::no_unclosed_file_descriptor::check),
    ("no-unguarded-option-list", processes::arguments::no_unguarded_option_list::check),
    ("no-unguarded-registry-delete", registry::unguarded_delete::check),
    ("no-use-after-await-when-disposed", disposal::no_use_after_await_when_disposed::check),
    ("no-utc-date-as-local-date", time::no_utc_date_as_local_date::check),
    ("no-wall-clock-elapsed", wall_clock::no_wall_clock_elapsed::check),
    ("no-wrapper-only-timeout", processes::wrappers::no_wrapper_only_timeout::check),
    ("promise-wait-deadline", executors::promise_wait_deadline::check),
    ("release-listeners-on-close", handles::release_listeners_on_close::check),
    ("require-abort-signal-forwarding", cancellation::require_abort_signal_forwarding::check),
    ("require-go-collector-setting", child_heaps::require_go_collector_setting::check),
    ("require-jvm-heap-goal", child_heaps::require_jvm_heap_goal::check),
    ("require-process-timeout", processes::timeouts::require_process_timeout::check),
    ("require-promise-reject", executors::require_promise_reject::check),
    ("timeout-abandons-operation", races::timeout_abandons_operation::check),
    ("unbounded-fan-out", concurrency::unbounded_fan_out::check),
    ("unbounded-reactive-fan-out", concurrency::unbounded_reactive_fan_out::check),
];

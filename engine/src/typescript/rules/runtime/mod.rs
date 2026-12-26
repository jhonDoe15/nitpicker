//! Rules about child processes, promises, timers, listeners, streams, fan-out and resource release. They all read
//! the ESTree-shaped view.
mod backoff;
pub(crate) mod batches;
mod cancellation;
mod catch_names;
pub(crate) mod child_heaps;
mod cleanup;
pub mod concurrency;
mod debounce;
mod descriptors;
mod disposal;
mod executors;
mod function_values;
pub(crate) mod globals;
mod handles;
mod heavy_steps;
pub(crate) mod lifecycles;
mod lifetimes;
pub(crate) mod memo;
mod memory_peaks;
mod native_handles;
pub(crate) mod processes;
pub mod races;
mod registrations;
mod registry;
mod release;
pub(crate) mod stream_rows;
pub(crate) mod subscriptions;
pub(in crate::typescript::rules) mod sync_apis;
mod time;
mod timers;
pub(crate) mod unique_names;
mod walk;
mod wall_clock;
pub(crate) mod waterfalls;

use super::{Context, Rule};

/// The rule, run with no reference lookups cached from another file: the cache is keyed by addresses, which the next
/// file can reuse.
macro_rules! fresh {
    ($check:path) => {
        |context: &mut Context<'_, '_>| {
            processes::resolve::forget_references();
            $check(context);
            processes::resolve::forget_references();
        }
    };
}

pub const RULES: &[(&str, Rule)] = &[
    (
        "no-all-or-nothing-batch",
        fresh!(batches::no_all_or_nothing_batch::check),
    ),
    (
        "no-buffered-growing-output",
        fresh!(processes::output::no_buffered_growing_output::check),
    ),
    (
        "no-child-exit-event",
        fresh!(processes::events::no_child_exit_event::check),
    ),
    (
        "no-child-wait-after-local-work",
        fresh!(heavy_steps::no_child_wait_after_local_work::check),
    ),
    (
        "no-cleanup-skipped-on-failure",
        fresh!(cleanup::skipped_on_failure::check),
    ),
    (
        "no-growing-process-arguments",
        fresh!(processes::arguments::no_growing_process_arguments::check),
    ),
    (
        "no-head-cut-error-output",
        fresh!(processes::messages::no_head_cut_error_output::check),
    ),
    (
        "no-inherited-git-environment",
        fresh!(processes::repository::no_inherited_git_environment::check),
    ),
    ("no-overflowing-backoff", fresh!(backoff::no_overflowing_backoff::check)),
    (
        "no-parse-held-across-project-read",
        fresh!(memory_peaks::no_parse_held_across_project_read::check),
    ),
    ("no-per-call-debounce", fresh!(debounce::per_call::check)),
    ("no-per-call-registration", fresh!(registrations::per_call::check)),
    ("no-release-outside-finally", fresh!(release::outside_finally::check)),
    (
        "no-status-only-spawn-check",
        fresh!(processes::results::no_status_only_spawn_check::check),
    ),
    (
        "no-stderr-as-failure",
        fresh!(processes::results::no_stderr_as_failure::check),
    ),
    (
        "no-collected-stream-rows",
        fresh!(stream_rows::no_collected_stream_rows::check),
    ),
    (
        "no-sync-node-api-in-async",
        fresh!(sync_apis::no_sync_node_api_in_async::check),
    ),
    (
        "no-task-outliving-resource",
        fresh!(lifetimes::no_task_outliving_resource::check),
    ),
    (
        "no-sequential-independent-reads",
        fresh!(waterfalls::reads::no_sequential_independent_reads::check),
    ),
    (
        "no-time-only-unique-name",
        fresh!(unique_names::no_time_only_unique_name),
    ),
    (
        "no-unbatched-heavy-run",
        fresh!(heavy_steps::no_unbatched_heavy_run::check),
    ),
    ("no-uncleared-timeout", fresh!(timers::uncleared_timeout::check)),
    (
        "no-unclosed-file-descriptor",
        fresh!(descriptors::no_unclosed_file_descriptor::check),
    ),
    (
        "no-unguarded-option-list",
        fresh!(processes::arguments::no_unguarded_option_list::check),
    ),
    (
        "no-unguarded-registry-delete",
        fresh!(registry::unguarded_delete::check),
    ),
    (
        "no-unreleased-solver",
        fresh!(native_handles::no_unreleased_solver::check),
    ),
    (
        "no-use-after-await-when-disposed",
        fresh!(disposal::no_use_after_await_when_disposed::check),
    ),
    (
        "no-utc-date-as-local-date",
        fresh!(time::no_utc_date_as_local_date::check),
    ),
    (
        "no-wall-clock-elapsed",
        fresh!(wall_clock::no_wall_clock_elapsed::check),
    ),
    (
        "no-wrapper-only-timeout",
        fresh!(processes::wrappers::no_wrapper_only_timeout::check),
    ),
    ("promise-wait-deadline", fresh!(executors::promise_wait_deadline::check)),
    (
        "release-listeners-on-close",
        fresh!(handles::release_listeners_on_close::check),
    ),
    (
        "require-abort-signal-forwarding",
        fresh!(cancellation::require_abort_signal_forwarding::check),
    ),
    (
        "require-go-collector-setting",
        fresh!(child_heaps::require_go_collector_setting::check),
    ),
    (
        "require-jvm-heap-goal",
        fresh!(child_heaps::require_jvm_heap_goal::check),
    ),
    (
        "require-process-timeout",
        fresh!(processes::timeouts::require_process_timeout::check),
    ),
    (
        "require-promise-reject",
        fresh!(executors::require_promise_reject::check),
    ),
    (
        "timeout-abandons-operation",
        fresh!(races::timeout_abandons_operation::check),
    ),
    ("unbounded-fan-out", fresh!(concurrency::unbounded_fan_out::check)),
    (
        "unbounded-reactive-fan-out",
        fresh!(concurrency::unbounded_reactive_fan_out::check),
    ),
];

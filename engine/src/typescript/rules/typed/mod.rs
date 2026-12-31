//! Rules that ask the compiler about types. They run one file after another against one session of the
//! compiler's API server, opened for the project's tsconfig; a file outside that program gets a
//! `!types` row, and the rules of `TYPES_IF_AVAILABLE` answer there from names, imports and syntax.
pub mod callbacks;
pub mod caller_objects;
pub mod contracts;
pub mod deferred;
pub mod effects;
pub mod handles;
pub mod immutability;
pub mod items;
pub mod lookups;
pub mod numbers;
pub mod offsets;
pub mod presence;
pub mod questions;
pub mod regex;
pub mod relations;
pub mod retries;
pub mod rows;
pub mod served;
pub mod sessions;
pub mod streams;
pub mod time;
pub mod type_aware;
pub mod type_check;
pub mod types;
pub mod unions;
pub mod unknown;
pub mod values;
pub mod versions;

use super::Rule;
use super::arguments;
use super::chunks;
use super::collection_joins;
use super::collections;
use super::contracts as contract_rules;
use super::defaults;
use super::delegation;
use super::deleted_items;
use super::domain;
use super::dual_writes;
use super::empty_lists;
use super::entity_versions;
use super::equal_forms;
use super::forwarding;
use super::handlers;
use super::held_scopes;
use super::io_loops;
use super::jobs;
use super::json_values;
use super::lazy_relations;
use super::lookup_keys;
use super::lookups as lookup_rules;
use super::number_input;
use super::optional_filters;
use super::patterns;
use super::presence as presence_rules;
use super::presence_truthiness;
use super::promises;
use super::react;
use super::record_scope;
use super::rendering;
use super::resolvers;
use super::runtime;
use super::saved_rows;
use super::service_locator;
use super::signatures;
use super::spreads;
use super::stale_retries;
use super::test_assertions;
use super::time_zones;
use super::truthiness;
use super::union_members;
use super::unknown_types;
use super::whole_rows;
use super::widening;
use super::writes;

pub const TYPED: &[(&str, Rule)] = &[
    (
        "contract-infrastructure-type",
        contract_rules::contract_infrastructure_type::check,
    ),
    ("exhaustive-union-predicate", union_members::exhaustive_union_check),
    ("handler-entity-type", handlers::handler_entity_type),
    ("no-ambiguous-lookup-key", lookup_keys::no_ambiguous_lookup_key::check),
    ("no-unguarded-cyclic-recursion", super::recursion::cyclic::check),
    ("no-known-value-widening", widening::check),
    ("no-accumulator-concat", collections::no_accumulator_concat::check),
    ("no-array-spread-arguments", spreads::no_array_spread_arguments::check),
    (
        "no-blank-number-coercion",
        number_input::no_blank_number_coercion::check,
    ),
    ("no-chunkwise-stream-text", chunks::no_chunkwise_stream_text::check),
    ("no-cached-rejection", runtime::memo::no_cached_rejection::check),
    (
        "no-dropped-delegate-result",
        delegation::no_dropped_delegate_result::check,
    ),
    (
        "no-dropped-subscription-handle",
        runtime::subscriptions::no_dropped_subscription_handle::check,
    ),
    ("no-dropped-test-callback", test_assertions::dropped_callback::check),
    (
        "no-early-wait-on-started-work",
        super::runtime::waterfalls::early_waits::no_early_wait_on_started_work::check,
    ),
    ("no-empty-every-signal", empty_lists::no_empty_every_signal::check),
    (
        "no-expanding-replacement-string",
        patterns::replacements::no_expanding_replacement_string::check,
    ),
    ("no-falsy-default", defaults::no_falsy_default::check),
    (
        "no-forwarding-method-alias",
        forwarding::no_forwarding_method_alias::check,
    ),
    ("no-forwarding-wrapper", forwarding::no_forwarding_wrapper::check),
    (equal_forms::FULL_LIST, equal_forms::no_full_list_for_early_answer),
    (equal_forms::KEY_LIST, equal_forms::no_key_list_lookup),
    ("no-in-presence-check", presence_rules::no_in_presence_check::check),
    ("no-local-time-zone", time_zones::no_local_time_zone::check),
    (
        "no-loaded-rows-saved-back",
        saved_rows::no_loaded_rows_saved_back::check,
    ),
    ("no-lookup-as-presence", presence_rules::no_lookup_as_presence::check),
    ("no-multiple-collection-joins", collection_joins::check),
    (
        "no-mutating-method-in-domain",
        domain::no_mutating_method_in_domain::check,
    ),
    ("no-parameter-mutation", signatures::no_parameter_mutation::check),
    ("no-optional-orm-filter", optional_filters::check),
    ("no-query-per-parent", resolvers::no_query_per_parent::check),
    ("no-service-locator", service_locator::check),
    ("no-presence-truthiness", presence_truthiness::check),
    ("no-decided-condition", super::decided::check),
    (
        "no-remote-call-in-transaction",
        held_scopes::remote_in_scope::no_remote_call_in_transaction,
    ),
    (
        "no-remote-call-under-lock",
        held_scopes::remote_in_scope::no_remote_call_under_lock,
    ),
    ("no-io-in-loop", io_loops::no_io_in_loop::no_io_in_loop),
    ("no-lossy-json-stringify", json_values::no_lossy_json_stringify::check),
    (
        "no-lookup-per-element",
        lookup_rules::no_lookup_per_element::no_lookup_per_element,
    ),
    (
        "no-lazy-relation-in-loop",
        lazy_relations::no_lazy_relation_in_loop::no_lazy_relation_in_loop,
    ),
    (
        "no-retry-without-idempotency",
        writes::no_retry_without_idempotency::no_retry_without_idempotency,
    ),
    ("no-dual-write", dual_writes::no_dual_write::no_dual_write),
    (
        "no-stale-retry-after-conflict",
        stale_retries::no_stale_retry_after_conflict::no_stale_retry_after_conflict,
    ),
    (
        "no-unisolated-job-loop",
        jobs::no_unisolated_job_loop::no_unisolated_job_loop,
    ),
    ("no-shadowed-spread-key", spreads::no_shadowed_spread_key::check),
    ("no-string-as-regex", patterns::no_string_as_regex::check),
    ("no-swapped-arguments", arguments::no_swapped_arguments::check),
    ("no-unhandled-void-promise", promises::no_unhandled_void_promise::check),
    ("no-union-order-dependence", union_members::no_union_order_check),
    ("no-unknown-in-domain", unknown_types::no_unknown_in_domain::check),
    ("no-unguarded-deleted-items", deleted_items::check),
    ("no-unmapped-exception", handlers::unmapped_exception),
    ("no-unscoped-record-access", record_scope::check),
    (
        "no-unversioned-orm-entity",
        entity_versions::no_unversioned_orm_entity::check,
    ),
    (
        "no-whole-rows-for-one-value",
        whole_rows::no_whole_rows_for_one_value::check,
    ),
    (
        "strict-boolean-expressions",
        truthiness::strict_boolean_expressions::check,
    ),
    ("simpler-boolean-logic", super::boolean_logic::check),
    ("shorter-boolean-logic", super::shorter_logic::check),
    (
        "react-no-dropped-effect-handle",
        react::handles::dropped_effect_handle::check,
    ),
    (
        "react-x/no-leaked-conditional-rendering",
        rendering::no_leaked_conditional_rendering::check,
    ),
    (super::functional::immutable::RULE, super::functional::immutable::check),
];

/// The typed rules that also answer without types, every type unknown, on a file outside the TypeScript project.
pub const TYPES_IF_AVAILABLE: [&str; 20] = [
    "no-accumulator-concat",
    "no-array-spread-arguments",
    "no-dropped-delegate-result",
    "no-dual-write",
    "no-io-in-loop",
    "no-known-value-widening",
    "no-loaded-rows-saved-back",
    "no-local-time-zone",
    "no-lookup-per-element",
    "no-query-per-parent",
    "no-remote-call-in-transaction",
    "no-remote-call-under-lock",
    "no-retry-without-idempotency",
    "no-service-locator",
    "no-stale-retry-after-conflict",
    "no-unisolated-job-loop",
    "no-unknown-in-domain",
    "no-whole-rows-for-one-value",
    "shorter-boolean-logic",
    "simpler-boolean-logic",
];

/// The parts of untyped rules that need types: they add findings where the compiler answers, and a file it does not
/// answer for keeps the findings of the untyped part.
pub const TYPED_PARTS: &[(&str, Rule)] = &[(
    "unbounded-fan-out",
    runtime::concurrency::unbounded_fan_out::check_other_files,
)];

/// Rows that only another tool's caller reads: they run only when `--rules` names them.
pub const PROBES: &[(&str, Rule)] = &[
    (super::deprecated_keys::RULE, super::deprecated_keys::check),
    (type_aware::RULE, type_aware::check),
];

pub fn is_typed(name: &str) -> bool {
    TYPED.iter().chain(PROBES).any(|(typed, _)| *typed == name)
}

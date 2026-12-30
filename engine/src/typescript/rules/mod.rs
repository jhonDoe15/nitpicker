//! Lint rules on the shared parse. Ids, messages and positions are those of the ESLint-plugin rule of the same name.
mod api_shape;
mod arguments;
mod atomic_updates;
pub mod beside;
mod boolean_logic;
mod boundaries;
mod browser_tests;
mod btoa_text;
mod chunks;
mod client_retries;
mod collection_joins;
mod collection_merges;
mod collections;
mod comments;
mod compiler_api;
mod complexity;
mod config_lookups;
pub(in crate::typescript) mod contracts;
pub mod convention_evidence;
mod database;
mod dataloaders;
pub mod decided;
mod defaults;
mod delegation;
mod deleted_items;
mod dependencies;
mod deprecated_keys;
mod deserialization;
mod domain;
mod dual_writes;
mod effect_code;
pub(in crate::typescript) mod effects;
mod empty_lists;
mod entity_versions;
mod equal_forms;
mod errors;
mod escaping;
mod eslint_core;
mod esquery;
mod events;
mod existence;
mod falsy_errors;
mod fan_out;
mod foreign_keys;
mod formatjs;
mod forwarding;
mod functional;
mod gates;
mod generated_code;
mod halves;
mod handlers;
mod hashes;
mod header_values;
mod held_scopes;
mod html_text;
mod http_values;
pub(in crate::typescript) mod io_loops;
mod jobs;
mod json_values;
mod jsx_a11y;
mod layout;
mod lazy_relations;
mod lifecycles;
mod listeners;
mod listings;
mod literals;
mod log_calls;
pub mod logic_terms;
mod lookup_keys;
mod lookups;
mod loop_repeats;
mod lossy_decoding;
mod managed_resources;
mod manifests;
mod middleware_order;
mod module_state;
mod module_values;
pub(crate) mod modules;
pub mod naming;
mod number_input;
mod on_here;
mod operands;
mod optional_filters;
mod orm_sites;
mod parsing;
mod path_joins;
mod patterns;
mod persistence;
mod placeholders;
mod positional_elements;
mod presence;
mod presence_truthiness;
mod program_index;
mod promises;
mod queries;
mod query_rows;
mod query_text;
mod react;
mod react_hooks;
mod react_tests;
mod react_web_api;
mod react_x;
mod record_scope;
mod recursion;
mod redirects;
pub(crate) mod regexp;
mod rendering;
mod repeated_runs;
mod repeated_work;
pub(crate) mod request_inputs;
mod request_text;
mod resolvers;
mod response_json;
mod route_auth;
pub mod rule_times;
mod runtime;
mod saved_rows;
mod secrets;
mod security_values;
mod selectors;
mod service_locator;
mod shell_commands;
mod shorter_logic;
mod signatures;
mod source_text;
mod spacing;
mod spreads;
mod sql;
mod stale_retries;
mod streams;
mod subscriptions;
pub mod support;
mod syntax_bans;
mod teardown_filters;
mod temp_staging;
mod terminal;
mod test_assertions;
mod test_checks;
mod test_dom;
mod test_environment;
mod test_fixes;
mod test_images;
mod test_isolation;
mod test_quality;
mod test_restore;
mod test_runtime;
mod test_timeouts;
mod test_values;
pub mod testing_library;
mod text_splits;
mod time;
mod time_zones;
mod timeouts;
mod tls;
mod transactions;
mod tree_sitter;
mod truthiness;
pub mod typed;
mod typescript_eslint;
mod ui_frameworks;
mod union_members;
mod unknown_types;
pub mod urls;
mod value_caches;
mod value_checks;
mod value_collections;
mod vitest;
mod whole_lists;
mod whole_rows;
mod widening;
mod wildcards;
mod wrapped;
mod writes;

use super::ParsedFile;
use crate::engine::finding::Finding;
use oxc_semantic::{Semantic, SemanticBuilder};
use oxc_span::Span;
use rayon::prelude::*;

pub struct Context<'a, 's> {
    pub file: &'s ParsedFile<'a>,
    pub semantic: &'s Semantic<'a>,
    /// The ESTree-shaped view and its scopes, built when a selected rule asks for them.
    pub estree: Option<(&'s support::view::View, &'s support::scope::Scopes<'a, 's>)>,
    /// The ids of the rules this run reports.
    pub selected: &'s [&'static str],
    /// Settings given for this file alone, as `key=value`.
    pub settings: &'s [Setting],
    /// The compiler's answers about the file, for the rules that ask about types.
    pub types: Option<&'s std::cell::RefCell<typed::types::Types>>,
    display: &'s str,
    scope: std::cell::OnceCell<testing_library::scope::Scope>,
    pub(crate) findings: Vec<Reported>,
    /// Why a rule left the whole file to ESLint, which then lints it with every rule.
    refused: Option<String>,
}

/// A finding, where its range ends when the rule reports a range and not a point, and the policy questions the
/// caller answers before it keeps the finding: each a kind of question and the value it is asked about.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Reported {
    pub finding: Finding,
    pub end: Option<(usize, usize)>,
    pub conditions: Vec<(String, String)>,
    /// The fix and suggestions, in ESLint's units.
    pub offered: support::fixes::Offered,
    /// Where a disable directive has to reach, when that is not the reported range.
    pub silenced_over: Option<[(usize, usize); 2]>,
    /// The file's lone surrogate halves, when a text of the finding quotes one.
    pub halves: Option<crate::typescript::strings::Halves>,
}

impl From<Finding> for Reported {
    fn from(finding: Finding) -> Reported {
        Reported {
            finding,
            end: None,
            conditions: Vec::new(),
            offered: Default::default(),
            silenced_over: None,
            halves: None,
        }
    }
}

impl<'a> Context<'a, '_> {
    pub fn setting(&self, key: &str) -> Option<&str> {
        self.settings
            .iter()
            .find_map(|setting| setting.strip_prefix(key).and_then(|rest| rest.strip_prefix('=')))
    }

    pub fn display(&self) -> &str {
        self.display
    }

    /// Leaves the file to ESLint, as a file the engine does not parse is, when a rule cannot answer for it.
    pub fn leave_to_javascript(&mut self, reason: &str) {
        self.refused.get_or_insert_with(|| reason.to_string());
    }

    /// Whether the preset counts this file as a React test, and the module it takes its testing utilities from.
    pub fn react_test_scope(&self) -> Option<&testing_library::scope::Scope> {
        let (view, _) = self.estree?;
        Some(
            self.scope
                .get_or_init(|| testing_library::scope::of(view.program(), self.file.path, self.display)),
        )
    }

    pub fn text(&self, span: Span) -> &'a str {
        self.file.slice(span.start, span.end)
    }

    pub fn report_at(&mut self, rule: &str, start: u32, message: String) {
        self.report_range(rule, start, None, message);
    }

    /// Line and 1-based UTF-16 column, as ESLint counts them: it drops a byte order mark before it counts.
    pub fn place(&self, offset: u32) -> (usize, usize) {
        let line = self.file.lines.line(offset) as usize;
        let column = self.file.lines.column_utf16(self.file.text, offset) as usize + 1;
        let mark = usize::from(line == 1 && self.file.text.starts_with('\u{feff}') && offset > 0);
        (line, column - mark)
    }

    /// Reports from `start`, up to `end` when the rule reports a range and not a point.
    pub fn report_range(&mut self, rule: &str, start: u32, end: Option<u32>, message: String) {
        self.report_when(rule, start, end, message, Vec::new());
    }

    /// Reports between two places given as ESLint's lines and 1-based columns, for a rule that works out its own `loc`.
    pub fn report_between(&mut self, rule: &str, (line, column): (usize, usize), end: (usize, usize), message: String) {
        let rule = reported_name(rule);
        let finding = Finding {
            file: self.display.to_string(),
            line,
            column,
            rule,
            message,
            symbol: None,
            priority: None,
            arguments: None,
            end: None,
        };
        self.findings.push(Reported {
            finding,
            end: Some(end),
            conditions: Vec::new(),
            offered: Default::default(),
            silenced_over: None,
            halves: None,
        });
    }

    /// Reports at line 0, column 0, the place typescript-eslint gives a problem of the whole project.
    pub fn report_before_first_line(&mut self, rule: &str, message: String) {
        let rule = reported_name(rule);
        let finding = Finding {
            file: self.display.to_string(),
            line: 0,
            column: 1,
            rule,
            message,
            symbol: None,
            priority: None,
            arguments: None,
            end: None,
        };
        self.findings.push(Reported {
            finding,
            end: Some((0, 1)),
            conditions: Vec::new(),
            offered: Default::default(),
            silenced_over: None,
            halves: None,
        });
    }

    /// Reports only if the caller answers yes to every condition, a question of policy the engine leaves to it.
    pub fn report_when(
        &mut self,
        rule: &str,
        start: u32,
        end: Option<u32>,
        message: String,
        conditions: Vec<(String, String)>,
    ) {
        self.report_offering(
            rule,
            (start, end),
            message,
            conditions,
            &support::fixes::Fixes::default(),
        );
    }

    /// Reports from `start`, up to `end` when given, with the fix and suggestions the ESLint rule offers.
    pub fn report_fixing(
        &mut self,
        rule: &str,
        (start, end): (u32, Option<u32>),
        message: String,
        fixes: &support::fixes::Fixes,
    ) {
        self.report_offering(rule, (start, end), message, Vec::new(), fixes);
    }

    /// Like `report_fixing`, kept only if the caller answers yes to every condition.
    pub fn report_fixing_when(
        &mut self,
        rule: &str,
        (start, end): (u32, Option<u32>),
        message: String,
        conditions: Vec<(String, String)>,
        fixes: &support::fixes::Fixes,
    ) {
        self.report_offering(rule, (start, end), message, conditions, fixes);
    }

    fn report_offering(
        &mut self,
        rule: &str,
        (start, end): (u32, Option<u32>),
        message: String,
        conditions: Vec<(String, String)>,
        fixes: &support::fixes::Fixes,
    ) {
        let (line, column) = self.place(start);
        let rule = reported_name(rule);
        let finding = Finding {
            file: self.display.to_string(),
            line,
            column,
            rule,
            message,
            symbol: None,
            priority: None,
            arguments: None,
            end: None,
        };
        let offered = support::fixes::offer(self.file.text, &self.file.lines, fixes);
        self.findings.push(Reported {
            finding,
            end: end.map(|end| self.place(end)),
            conditions,
            offered,
            silenced_over: None,
            halves: None,
        });
    }
}

/// The rule name a finding carries: ESLint's own rules by their ESLint names, plugin rules with their prefix.
fn reported_name(rule: &str) -> String {
    match rule.strip_prefix("eslint/") {
        Some(core) => core.to_string(),
        None if rule.contains('/') => rule.to_string(),
        None => format!("nitpicker/{rule}"),
    }
}

pub type Rule = fn(&mut Context);

/// Rules written against the ESTree-shaped view.
const ON_VIEW: &[&str] = &[
    "no-nested-client-retry",
    "require-atomic-updates",
    "no-undefined-orm-filter",
    "no-misplaced-middleware",
    "naming-convention",
    "no-magic-numbers",
    "no-lossy-json-stringify",
    "no-query-per-parent",
    "no-service-locator",
    "no-presence-truthiness",
    "no-decided-condition",
    "require-readable-spacing",
    "no-known-value-widening",
    "no-ambiguous-lookup-key",
    "no-multiple-collection-joins",
    "no-unindexed-foreign-key",
    "no-dataloader-batch-mismatch",
    "no-keyword-regex-over-source",
    "no-unchecked-positional-element",
    "no-unknown-tree-sitter-field",
    "require-tree-sitter-error-check",
    "require-compiler-file-name",
    "require-moved-tsconfig-type-roots",
    "require-staged-parent-node-modules",
    "no-ui-framework-in-domain",
    "no-hand-quoted-generated-code",
    "no-single-shape-manifest-field",
    "no-aggregate-package-for-one-member",
    "no-placeholder-implementation",
    "no-promise-chain",
    "no-default-export",
    "no-null",
    "no-falsy-error-check",
    "no-dropped-log-arguments",
    "no-interpolated-log-message",
    "no-unsafe-path-join",
    "no-shell-string-command",
    "no-module-level-mutable-state",
    "no-repeated-string-literal",
    "no-undefined-only-env-check",
    "no-single-folder-config-lookup",
    "no-unvalidated-schema-field",
    "no-handwritten-boundary-guard",
    "no-singular-and-plural-prop",
    "no-tri-state-boolean",
    "no-compatibility-shim",
    "no-comments",
    "no-generic-name",
    "no-dev-dependency-in-production",
    "container-pause-requires-finally-unpause",
    "no-pipe-dropping-errors",
    "bounded-container-teardown",
    "no-cache-after-guard-fallback",
    "no-unguarded-recursion-entry",
    "no-case-mismatched-lookup",
    "no-unguarded-json-parse",
    "no-host-port-colon-split",
    "no-newline-only-line-split",
    "no-string-length-as-byte-count",
    "no-surrogate-splitting-cut",
    "no-truncating-pair-split",
    "no-truncating-split-limit",
    "no-whole-list-json-text",
    "no-mapped-copy-for-single-pass",
    "no-loop-invariant-copy",
    "no-accumulating-group-spread",
    "no-replacing-collection-merge",
    "no-repeated-call",
    "no-constant-lookup-in-loop",
    "no-pair-generator-per-cell",
    "no-package-lookup-per-item",
    "no-pattern-compiled-in-loop",
    "no-repeated-keyed-scan",
    "no-filtered-positional-pairing",
    "no-stat-per-listed-entry",
    "no-read-all-before-pass",
    "no-work-before-early-exit",
    "no-repeated-parse-per-item",
    "no-subtree-search-per-ancestor",
    "no-recursive-walk-per-visited-node",
    "no-malformed-query-text",
    "no-branch-in-composition-root",
    "no-process-access-outside-composition-root",
    "no-managed-resource-construction-outside-composition-roots",
    "react-mutation-drops-failure",
    "react-controlled-input",
    "react-field-has-label",
    "react-no-effect-data-fetching",
    "react-effect-needs-dependencies",
    "react-no-effect-event-handling",
    "react-no-effect-derived-state",
    "react-no-leaked-effect-resource",
    "no-operand-slip",
    "no-operand-depth-recursion",
    "cognitive-complexity",
    "no-real-time-random-or-network",
    "no-wall-clock-bound-in-tests",
    "no-mocking-subject-under-test",
    "no-production-imports-in-setup-files",
    "no-uncollected-tests",
    "no-fixed-port-in-tests",
    "no-unhandled-request-passthrough",
    "no-uncleared-shared-mock",
    "no-worker-state-in-concurrent-tests",
    "no-weak-assertion",
    "no-float-equality-in-tests",
    "no-unpinned-assertion",
    "no-uninjectable-delay",
    "no-listing-order-in-assertions",
    "no-shared-temp-path-in-tests",
    "integration-test-uses-approved-harness",
    "no-first-test-charged-setup",
    "no-fixed-sleep-synchronization",
    "no-partial-output-assertion",
    "contract-infrastructure-type",
    "no-self-recursion",
    "exhaustive-union-predicate",
    "handler-entity-type",
    "hover-test-needs-keyboard",
    "no-accumulator-concat",
    "no-add-only-collection",
    "no-array-spread-arguments",
    "no-assertion-in-loop",
    "no-blank-number-coercion",
    "no-btoa-on-runtime-text",
    "no-cache-write-in-transaction",
    "no-case-mixed-header-merge",
    "no-case-sensitive-path-compare",
    "no-check-then-write",
    "no-chunkwise-stream-text",
    "no-copied-constant",
    "no-copy-pasted-tests",
    "no-disabled-tls-verification",
    "no-directory-passing-existence-check",
    "no-double-decode",
    "no-dropped-delegate-result",
    "no-dual-write",
    "no-dynamic-import-of-path",
    "no-eager-relation",
    "no-empty-every-signal",
    "no-error-response-without-status",
    "no-expanding-replacement-string",
    "no-external-executables-in-unit-tests",
    "no-falsy-default",
    "no-forwarding-method-alias",
    "no-forwarding-wrapper",
    "no-git-repository-per-test",
    "no-hardcoded-secret",
    "no-in-presence-check",
    "no-in-memory-query",
    "no-incomplete-escaping",
    "no-internal-module-mocks",
    "no-interval-polling-in-tests",
    "no-io-in-loop",
    "no-lazy-relation-in-loop",
    "no-local-time-zone",
    "no-loaded-rows-saved-back",
    "no-lookup-as-presence",
    "no-lookup-per-element",
    "no-lossy-utf8-decode",
    "no-many-to-many-cascade-remove",
    "no-mutating-method-in-domain",
    "no-non-latin1-header-value",
    "no-node-process-per-test",
    "no-orm-query-logging",
    "no-orm-schema-sync",
    "no-process-globals-outside-main-guard",
    "no-parameter-mutation",
    "no-raw-http-value",
    "no-remote-call-in-transaction",
    "no-remote-call-under-lock",
    "no-retry-without-idempotency",
    "no-route-without-auth",
    "no-secret-in-log",
    "no-send-without-return",
    "no-server-or-worker-per-test",
    "no-shadowed-spread-key",
    "no-shared-test-state",
    "no-slash-only-redirect-guard",
    "no-sql-string-building",
    "no-stale-retry-after-conflict",
    "no-string-as-regex",
    "no-swapped-arguments",
    "no-switched-off-tests",
    "no-unatomic-writes",
    "no-unbounded-query-array",
    "no-unchecked-response-json",
    "no-unchecked-url-sink",
    "no-uncoerced-request-input",
    "no-unencoded-url-part",
    "no-unescaped-css-selector",
    "no-unescaped-filter-value",
    "no-unescaped-html-interpolation",
    "no-unescaped-pattern-translation",
    "no-unfiltered-soft-delete-read",
    "no-unhandled-void-promise",
    "no-union-order-dependence",
    "no-unisolated-job-loop",
    "no-unknown-in-domain",
    "no-unmapped-exception",
    "no-unordered-query",
    "no-unowned-async-assertion",
    "no-unpaged-listing",
    "no-unresolved-relative-url",
    "no-unsafe-deserialization",
    "no-unstripped-remote-text",
    "no-untrimmed-request-text",
    "no-unversioned-orm-entity",
    "no-wait-for-with-fake-timers",
    "no-weak-hash",
    "no-whole-rows-for-one-value",
    "preserve-error-cause",
    "react-no-dropped-effect-handle",
    "react-x/no-leaked-conditional-rendering",
    "react-test-no-implementation-details",
    "report-module-load-effects",
    "require-client-timeout",
    "require-error-listener",
    "require-http-timeout",
    "settle-pending-on-close",
    "strict-boolean-expressions",
    "simpler-boolean-logic",
    "shorter-boolean-logic",
    "structured-catch-logging",
    "test-must-use-production-runtime",
    "time-unit-mismatch",
    "no-test-retry",
    "hermetic-git-in-tests",
    "test-tsconfig-pins-lib-and-types",
    "no-raised-test-timeout",
    "require-test-process-timeout",
    "fake-timers-require-restore",
    "no-unused-dom-environment",
    "no-dropped-test-callback",
    "no-cached-rejection",
    "no-dropped-subscription-handle",
    "no-early-wait-on-started-work",
    "no-silent-catch",
    "no-log-and-rethrow",
    "no-moving-image-in-tests",
    deprecated_keys::RULE,
];

pub const ALL: &[(&str, Rule)] = &[
    ("no-mocking-subject-under-test", test_environment::mocked_subject::check),
    (
        "no-production-imports-in-setup-files",
        test_environment::setup_imports::check,
    ),
    ("no-real-time-random-or-network", test_environment::real_world::check),
    ("no-uncollected-tests", test_environment::uncollected::check),
    ("no-wall-clock-bound-in-tests", test_environment::wall_clock::check),
    ("no-unused-dom-environment", test_dom::check),
    (
        "integration-test-uses-approved-harness",
        test_checks::approved_harness::check,
    ),
    ("no-first-test-charged-setup", test_checks::charged_setup::check),
    ("no-fixed-sleep-synchronization", test_checks::fixed_sleep::check),
    ("no-partial-output-assertion", test_checks::partial_output::check),
    ("no-float-equality-in-tests", test_values::float_equality::check),
    ("no-fixed-port-in-tests", test_isolation::fixed_port::check),
    ("no-moving-image-in-tests", test_images::check),
    ("no-unhandled-request-passthrough", test_isolation::network_mock::check),
    ("no-uncleared-shared-mock", test_isolation::shared_mock::check),
    ("no-undefined-orm-filter", teardown_filters::check),
    ("no-misplaced-middleware", middleware_order::check),
    (
        "no-worker-state-in-concurrent-tests",
        test_isolation::worker_state::check,
    ),
    ("no-listing-order-in-assertions", test_values::listing_order::check),
    ("no-shared-temp-path-in-tests", test_values::temp_paths::check),
    ("no-uninjectable-delay", test_values::uninjectable_delay::check),
    ("no-unpinned-assertion", test_values::unpinned::check),
    ("no-weak-assertion", test_values::weak::check),
    ("cognitive-complexity", complexity::cognitive_complexity::check),
    ("hermetic-git-in-tests", test_fixes::hermetic_git_in_tests),
    (
        "hover-test-needs-keyboard",
        react_tests::hover_test_needs_keyboard::check,
    ),
    ("no-case-mismatched-lookup", lookups::case_mismatched::check),
    ("no-unguarded-json-parse", parsing::unguarded_json::check),
    ("no-host-port-colon-split", text_splits::concepts::host_port_split),
    ("no-newline-only-line-split", text_splits::concepts::newline_only_split),
    ("no-string-length-as-byte-count", text_splits::byte_count::check),
    ("no-surrogate-splitting-cut", text_splits::surrogate_cut::check),
    ("no-truncating-pair-split", text_splits::pair_split::check),
    ("no-truncating-split-limit", text_splits::split_limit::check),
    ("no-whole-list-json-text", whole_lists::json_text::check),
    ("no-mapped-copy-for-single-pass", whole_lists::single_pass::check),
    ("no-loop-invariant-copy", repeated_runs::loop_copy::check),
    ("no-accumulating-group-spread", repeated_runs::group_spread::check),
    (
        "no-replacing-collection-merge",
        collection_merges::replacing_merge::check,
    ),
    ("no-repeated-call", repeated_work::calls::repeated_call::check),
    (
        "no-constant-lookup-in-loop",
        repeated_work::lookups::constant_lookup::check,
    ),
    (
        "no-package-lookup-per-item",
        repeated_work::lookups::package_lookup_per_item::check,
    ),
    ("no-pattern-compiled-in-loop", repeated_work::globs::compiled::check),
    ("no-repeated-keyed-scan", repeated_work::scans::keyed_scan::check),
    ("no-filtered-positional-pairing", repeated_work::scans::pairing::check),
    (
        "no-pair-generator-per-cell",
        repeated_work::pairs::pair_generator::check,
    ),
    ("no-stat-per-listed-entry", repeated_work::files::stat_per_entry::check),
    ("no-read-all-before-pass", repeated_work::files::read_all::check),
    ("no-work-before-early-exit", repeated_work::exits::early_exit::check),
    (
        "no-repeated-parse-per-item",
        repeated_work::per_item::parse_per_item::check,
    ),
    (
        "no-subtree-search-per-ancestor",
        repeated_work::per_item::subtree_search::check,
    ),
    (
        "no-recursive-walk-per-visited-node",
        repeated_work::visited_walks::check,
    ),
    ("no-add-only-collection", lifecycles::no_add_only_collection::check),
    ("no-assertion-in-loop", test_assertions::loop_assertions::check),
    ("no-btoa-on-runtime-text", btoa_text::check),
    ("no-case-mixed-header-merge", urls::headers::check),
    ("no-case-sensitive-path-compare", urls::paths::compare::check),
    ("no-copied-constant", test_assertions::no_copied_constant::check),
    ("no-copy-pasted-tests", test_quality::copy_pasted::check),
    ("no-disabled-tls-verification", tls::check),
    ("no-sql-string-building", sql::check),
    ("no-non-latin1-header-value", header_values::check),
    ("no-route-without-auth", route_auth::check),
    ("no-nested-client-retry", client_retries::check),
    ("require-client-timeout", timeouts::clients::check),
    ("require-http-timeout", timeouts::http::check),
    ("require-test-process-timeout", test_timeouts::process::check),
    ("no-directory-passing-existence-check", existence::check),
    ("no-double-decode", urls::decoding::check),
    ("no-dynamic-import-of-path", urls::paths::imports::check),
    ("no-eager-relation", persistence::no_eager_relation::check),
    (
        "no-error-response-without-status",
        handlers::error_response_without_status,
    ),
    (
        "bounded-container-teardown",
        test_runtime::containers::bounded_container_teardown,
    ),
    (
        "container-pause-requires-finally-unpause",
        test_runtime::containers::container_pause_requires_finally_unpause,
    ),
    ("fake-timers-require-restore", test_restore::check),
    (
        "no-external-executables-in-unit-tests",
        test_runtime::no_external_executables_in_unit_tests::check,
    ),
    (
        "no-git-repository-per-test",
        test_runtime::per_test::rules::no_git_repository_per_test,
    ),
    ("no-hardcoded-secret", secrets::hardcoded::check),
    ("no-incomplete-escaping", escaping::incomplete::check),
    (
        "no-internal-module-mocks",
        test_runtime::no_internal_module_mocks::check,
    ),
    ("no-interval-polling-in-tests", test_runtime::interval_polling::check),
    (
        "no-listen-on-all-interfaces",
        listeners::no_listen_on_all_interfaces::check,
    ),
    ("no-lossy-utf8-decode", lossy_decoding::check),
    (
        "no-many-to-many-cascade-remove",
        persistence::no_many_to_many_cascade_remove::check,
    ),
    (
        "no-node-process-per-test",
        test_runtime::per_test::rules::no_node_process_per_test,
    ),
    ("no-orm-query-logging", database::no_orm_query_logging::check),
    ("no-orm-schema-sync", database::no_orm_schema_sync::check),
    ("no-production-console", modules::no_production_console::check),
    ("no-throw", errors::no_throw::check),
    ("no-comments", comments::no_comments::check),
    ("no-tri-state-boolean", api_shape::tri_state_boolean::check),
    ("no-compatibility-shim", api_shape::compatibility_shim::check),
    ("no-singular-and-plural-prop", api_shape::singular_and_plural::check),
    ("no-handwritten-boundary-guard", boundaries::handwritten_guard::check),
    (
        "no-unvalidated-schema-field",
        boundaries::unvalidated_schema_field::check,
    ),
    ("file-name-casing", naming::file_name_casing::check),
    ("no-generic-name", naming::no_generic_name::check),
    ("require-atomic-updates", atomic_updates::check),
    ("no-magic-numbers", wrapped::magic_numbers::check),
    ("naming-convention", wrapped::naming_convention::check),
    (
        "no-dev-dependency-in-production",
        dependencies::no_dev_dependency_in_production::check,
    ),
    ("no-module-level-mutable-state", module_state::mutable_state::check),
    ("no-repeated-string-literal", literals::repeated_string::check),
    ("no-undefined-only-env-check", config_lookups::undefined_only_env::check),
    ("no-unknown-main-folder", layout::unknown_main_folder::check),
    ("no-single-folder-config-lookup", config_lookups::single_folder::check),
    ("no-falsy-error-check", falsy_errors::check),
    ("no-dropped-log-arguments", log_calls::dropped::check),
    ("no-interpolated-log-message", log_calls::interpolated::check),
    ("no-unsafe-path-join", path_joins::check),
    ("no-shell-string-command", shell_commands::check),
    ("no-promise-chain", syntax_bans::no_promise_chain),
    ("no-default-export", syntax_bans::no_default_export),
    ("no-null", syntax_bans::no_null),
    ("no-placeholder-implementation", placeholders::check),
    (
        "no-aggregate-package-for-one-member",
        dependencies::aggregate_package::check,
    ),
    ("no-single-shape-manifest-field", manifests::check),
    ("no-hand-quoted-generated-code", generated_code::check),
    ("no-ui-framework-in-domain", ui_frameworks::check),
    ("no-keyword-regex-over-source", source_text::check),
    ("no-unchecked-positional-element", positional_elements::check),
    (
        "no-unknown-tree-sitter-field",
        tree_sitter::no_unknown_tree_sitter_field,
    ),
    (
        "require-tree-sitter-error-check",
        tree_sitter::require_tree_sitter_error_check,
    ),
    ("require-compiler-file-name", compiler_api::check),
    (
        "require-moved-tsconfig-type-roots",
        temp_staging::require_moved_tsconfig_type_roots,
    ),
    (
        "require-staged-parent-node-modules",
        temp_staging::require_staged_parent_node_modules,
    ),
    ("no-module-level-let", modules::no_module_level_let::check),
    ("no-process-globals-outside-main-guard", modules::process_globals::check),
    (
        "no-branch-in-composition-root",
        modules::branch_in_composition_root::check,
    ),
    (
        "no-process-access-outside-composition-root",
        modules::process_access_outside_root::check,
    ),
    (
        "no-managed-resource-construction-outside-composition-roots",
        managed_resources::check,
    ),
    ("no-raised-test-timeout", test_timeouts::raised::check),
    ("no-raw-http-value", http_values::check),
    ("no-secret-in-log", secrets::in_log::check),
    ("no-self-recursion", recursion::no_self_recursion::check),
    (
        "no-cache-after-guard-fallback",
        recursion::guards::cache_after_guard_fallback::check,
    ),
    (
        "no-unguarded-recursion-entry",
        recursion::guards::unguarded_recursion_entry::check,
    ),
    ("no-operand-slip", operands::check),
    ("no-operand-depth-recursion", recursion::operand_depth::check),
    ("no-pipe-dropping-errors", streams::pipes::check),
    ("no-send-without-return", handlers::send_without_return),
    (
        "no-server-or-worker-per-test",
        test_runtime::per_test::rules::no_server_or_worker_per_test,
    ),
    ("no-shared-test-state", test_quality::no_shared_test_state::check),
    ("no-silent-catch", errors::no_silent_catch::check),
    ("no-log-and-rethrow", errors::catches::no_log_and_rethrow::check),
    ("no-slash-only-redirect-guard", redirects::check),
    ("no-switched-off-tests", test_assertions::switched_off::check),
    ("no-test-helpers-in-source", test_quality::helpers_in_source::check),
    ("no-test-retry", test_fixes::no_test_retry),
    (
        "no-unbounded-query-array",
        queries::arrays::no_unbounded_query_array::check,
    ),
    ("no-in-memory-query", queries::in_memory::no_in_memory_query::check),
    (
        "no-cache-write-in-transaction",
        transactions::cache_writes::no_cache_write_in_transaction::check,
    ),
    ("no-check-then-write", transactions::checks::no_check_then_write::check),
    ("no-unatomic-writes", transactions::no_unatomic_writes::check),
    (
        "no-unfiltered-soft-delete-read",
        queries::soft_delete::no_unfiltered_soft_delete_read::check,
    ),
    ("no-unchecked-response-json", response_json::check),
    ("no-unchecked-url-sink", urls::links::check),
    ("no-unencoded-url-part", urls::unencoded::check),
    ("no-unescaped-css-selector", selectors::check),
    ("no-unescaped-filter-value", wildcards::filters::check),
    ("no-unescaped-html-interpolation", html_text::check),
    ("no-unescaped-pattern-translation", wildcards::translation::check),
    ("no-unordered-query", queries::order::no_unordered_query::check),
    ("no-malformed-query-text", query_text::check),
    ("no-unowned-async-assertion", test_assertions::unowned_async::check),
    ("no-unpaged-listing", listings::no_unpaged_listing::check),
    ("no-dataloader-batch-mismatch", dataloaders::check),
    ("no-unindexed-foreign-key", foreign_keys::check),
    ("no-unresolved-relative-url", urls::relative::check),
    ("no-unsafe-deserialization", deserialization::check),
    ("no-unstripped-remote-text", terminal::check),
    ("no-uncoerced-request-input", request_inputs::check),
    ("no-untrimmed-request-text", request_text::check),
    (
        "no-wait-for-with-fake-timers",
        test_runtime::no_wait_for_with_fake_timers::check,
    ),
    ("no-weak-hash", hashes::check),
    ("preserve-error-cause", errors::preserve_error_cause::check),
    ("react-mutation-drops-failure", react::mutations::check),
    ("react-controlled-input", react::forms::check_controlled_input),
    ("react-field-has-label", react::forms::check_field_has_label),
    ("react-no-effect-data-fetching", react::effects::data_fetching::check),
    ("react-effect-needs-dependencies", react::effects::dependencies::check),
    ("react-no-effect-event-handling", react::effects::event_handling::check),
    ("react-no-effect-derived-state", react::effects::derived_state::check),
    ("react-no-leaked-effect-resource", react::effects::resources::check),
    (
        "react-test-no-implementation-details",
        react_tests::no_implementation_details::check,
    ),
    ("report-module-load-effects", modules::load_effects::check),
    ("require-error-listener", events::require_error_listener::check),
    ("settle-pending-on-close", lifecycles::settle_pending_on_close::check),
    (
        "structured-catch-logging",
        errors::logging::structured_catch_logging::check,
    ),
    (
        "test-must-use-production-runtime",
        test_runtime::production_runtime::check,
    ),
    (
        "test-tsconfig-pins-lib-and-types",
        test_fixes::test_tsconfig_pins_lib_and_types,
    ),
    ("time-unit-mismatch", time::units::check),
    ("require-readable-spacing", spacing::check),
];

pub(crate) fn known() -> impl Iterator<Item = (&'static str, Rule)> {
    ALL.iter()
        .copied()
        .chain(runtime::RULES.iter().copied())
        .chain(value_caches::RULES.iter().copied())
        .chain(value_checks::RULES.iter().copied())
        .chain(value_collections::RULES.iter().copied())
        .chain(react::RULES.iter().copied())
        .chain(effect_code::RULES.iter().copied())
        .chain(
            testing_library::RULES
                .iter()
                .map(|name| (*name, testing_library::check as Rule)),
        )
        .chain(
            browser_tests::RULES
                .iter()
                .map(|name| (*name, browser_tests::check as Rule)),
        )
        .chain(regexp::RULES.iter().map(|name| (*name, regexp::check as Rule)))
        .chain(jsx_a11y::RULES.iter().map(|name| (*name, jsx_a11y::check as Rule)))
        .chain(react_x::RULES.iter().map(|name| (*name, react_x::check as Rule)))
        .chain(
            react_web_api::RULES
                .iter()
                .map(|name| (*name, react_web_api::check as Rule)),
        )
        .chain(
            react_hooks::RULES
                .iter()
                .map(|name| (*name, react_hooks::check as Rule)),
        )
        .chain(vitest::RULES.iter().map(|name| (*name, vitest::check as Rule)))
        .chain(
            vitest::JEST_RULES
                .iter()
                .chain(&vitest::NODE_TEST_RULES)
                .chain(&vitest::MOCHA_RULES)
                .map(|name| (*name, vitest::check as Rule)),
        )
        .chain(typed::TYPED.iter().copied())
        .chain(eslint_core::RULES.iter().copied())
        .chain(typescript_eslint::RULES.iter().copied())
        .chain(functional::RULES.iter().copied())
        .chain(formatjs::RULES.iter().map(|name| (*name, formatjs::check as Rule)))
}

pub struct Selection {
    names: Vec<&'static str>,
    rules: Vec<Rule>,
    typed: Vec<Rule>,
    /// Whether a rule of the selection reports nothing without types, so that its files go to ESLint then.
    needs_types: bool,
    view: bool,
    /// Whether the typed pass runs the untyped rules too, so that each file is read and parsed once.
    together: bool,
}

/// The names of `only` that are no rule of the engine.
pub fn unknown(only: &[String]) -> Vec<&str> {
    only.iter()
        .map(String::as_str)
        .filter(|wanted| {
            !wanted.starts_with("custom/")
                && !known()
                    .chain(typed::PROBES.iter().copied())
                    .any(|(name, _)| name == *wanted)
        })
        .collect()
}

pub fn selected(only: Option<&[String]>) -> Selection {
    let probes = typed::PROBES.iter().copied().filter(|_| only.is_some());
    let chosen: Vec<_> = known()
        .chain(probes)
        .filter(|(name, _)| only.is_none_or(|names| names.iter().any(|wanted| wanted == name)))
        .collect();
    let mut rules: Vec<Rule> = Vec::new();
    for (_, rule) in chosen.iter().filter(|(name, _)| !typed::is_typed(name)) {
        if !rules.iter().any(|kept| std::ptr::fn_addr_eq(*kept, *rule)) {
            rules.push(*rule);
        }
    }
    let mut typed: Vec<Rule> = chosen
        .iter()
        .filter(|(name, _)| typed::is_typed(name))
        .map(|(_, rule)| *rule)
        .collect();
    let needs_types = !typed.is_empty();
    typed.extend(
        typed::TYPED_PARTS
            .iter()
            .filter(|(part, _)| chosen.iter().any(|(name, _)| name == part))
            .map(|(_, rule)| *rule),
    );
    let view = chosen.iter().any(|(name, _)| {
        ON_VIEW.contains(name)
            || runtime::RULES
                .iter()
                .chain(value_caches::RULES)
                .chain(value_checks::RULES)
                .chain(value_collections::RULES)
                .chain(react::RULES)
                .chain(effect_code::RULES)
                .any(|(rule, _)| rule == name)
            || name.starts_with("testing-library/")
            || name.starts_with("cypress/")
            || name.starts_with("playwright/")
            || name.starts_with("regexp/")
            || name.starts_with("vitest/")
            || name.starts_with("jest/")
            || name.starts_with("node-test/")
            || name.starts_with("mocha/")
            || name.starts_with("jsx-a11y/")
            || name.starts_with("eslint/")
            || name.starts_with("@typescript-eslint/")
            || react_x::RULES.contains(name)
            || react_web_api::RULES.contains(name)
            || react_hooks::RULES.contains(name)
            || name.starts_with("functional/")
            || name.starts_with("formatjs/")
    });
    Selection {
        names: chosen.iter().map(|(name, _)| *name).collect(),
        rules,
        typed,
        needs_types,
        view,
        together: false,
    }
}

impl Selection {
    /// The selection for sessions that run every rule of it.
    pub fn in_sessions(self) -> Selection {
        Selection { together: true, ..self }
    }

    pub fn len(&self) -> usize {
        self.names.len()
    }

    /// Whether the typed pass has a rule to run: a typed rule of the engine, or a custom rule that asks for types.
    pub fn has_typed(&self) -> bool {
        !self.typed.is_empty() || crate::custom::typescript::needs_types()
    }

    /// Whether the pass runs on the file: always with a rule of the engine in it, else only when a custom rule of
    /// the pass would, so that a file no rule targets gives no row.
    fn runs_on(&self, file: &Listed, typed: bool) -> bool {
        let engine = if typed {
            !self.typed.is_empty()
        } else {
            !self.rules.is_empty()
        };
        engine || crate::custom::typescript::targets(&file.path, &file.display, typed)
    }
    pub fn names(&self) -> &[&'static str] {
        &self.names
    }

    /// The findings of the untyped rules, and the rules of each file that wait for the typed pass.
    fn untyped<File: std::borrow::Borrow<Listed> + Sync>(
        &self,
        files: &[File],
        has_compiler: bool,
    ) -> (Vec<Reported>, std::collections::HashMap<String, String>) {
        let rules = (&self.names[..], &self.rules[..], self.view);
        let found = files
            .par_iter()
            .flat_map_iter(|file| guarded(file.borrow(), rules, has_compiler))
            .collect();
        typed::deferred::split(found)
    }

    /// What the typed pass reports on files it has no types for, for the reason given.
    fn without_types(&self, files: &[&Listed], reason: &str) -> Vec<Reported> {
        if !self.together {
            return without_types(files, &self.names, reason);
        }
        let (mut findings, deferred) = self.untyped(files, true);
        let files: Vec<Listed> = files
            .iter()
            .map(|file| typed::deferred::listed(file, deferred.get(&file.display)))
            .collect();
        findings.extend(without_types(&files.iter().collect::<Vec<_>>(), &self.names, reason));
        findings
    }
}

/// The marker row that leaves a file to ESLint; its message says why, for counting fallbacks per project.
fn unparsed(display: &str, rule: &str, reason: &str) -> Vec<Reported> {
    vec![
        Finding {
            file: display.to_string(),
            line: 1,
            column: 1,
            rule: rule.into(),
            message: reason.to_string(),
            symbol: None,
            priority: None,
            arguments: None,
            end: None,
        }
        .into(),
    ]
}

/// Callers know this reason by its words.
const OUTSIDE_PROJECT: &str = "the file is not in the TypeScript project";

const MODULE_REFUSED: &str = "await read as a name at the top level of a module";

/// The typed rules on a file, with the untyped rules that were deferred on it.
fn lint_typed(file: &Listed, selection: &Selection, types: &std::cell::RefCell<typed::types::Types>) -> Vec<Reported> {
    let selected = &selection.names[..];
    let Listed {
        path,
        display,
        settings,
    } = file;
    let text = match crate::engine::encoding::read_typescript(path) {
        Ok(text) => text,
        Err(error) => return unparsed(display, "!parse", &format!("cannot read the file: {error}")),
    };
    let left = |reason: &str| {
        if selection.together {
            selection.without_types(&[file], reason)
        } else {
            left_without_types((path, &text), display, settings, selected, reason)
        }
    };
    if !types.borrow_mut().enter(path, &text) {
        return left(OUTSIDE_PROJECT);
    }
    let untyped = selection.rules.iter().filter(|_| selection.together);
    let rules: Vec<Rule> = untyped
        .chain(&selection.typed)
        .copied()
        .chain(typed::deferred::rules(settings))
        .collect();
    let findings = lint_text((path, &text), display, settings, (selected, &rules, true), types);
    let refused = types.borrow().refused.clone();
    match refused {
        Some(reason) => left(reason.lines().next().unwrap_or_default()),
        None => findings,
    }
}

/// The untyped rules on a file. When the run has a compiler, a rule that asks for a type is left to the typed pass.
fn lint_untyped(
    file: &Listed,
    (selected, rules, view): (&[&'static str], &[Rule], bool),
    has_compiler: bool,
) -> Vec<Reported> {
    let Listed {
        path,
        display,
        settings,
    } = file;
    let text = match crate::engine::encoding::read_typescript(path) {
        Ok(text) => text,
        Err(error) => return unparsed(display, "!parse", &format!("cannot read the file: {error}")),
    };
    let types = if has_compiler {
        typed::types::Types::deferring(path, &text)
    } else {
        typed::types::Types::blind(path, &text)
    };
    lint_text(
        (path, &text),
        display,
        settings,
        (selected, rules, view),
        &std::cell::RefCell::new(types),
    )
}

fn lint_text(
    (path, text): (&str, &str),
    display: &str,
    settings: &[Setting],
    (selected, rules, view): (&[&'static str], &[Rule], bool),
    types: &std::cell::RefCell<typed::types::Types>,
) -> Vec<Reported> {
    let on_here = on_here::OnHere::of(settings, selected, rules);
    let (selected, rules) = on_here
        .as_ref()
        .map_or((selected, rules), |on_here| (&on_here.names[..], &on_here.rules[..]));
    let lint = |file: &super::ParsedFile| lint_parsed(file, display, settings, (selected, rules, view), types);
    let findings = super::with_parsed(path, text, lint)
        .or_else(|| super::with_parsed_module(path, text, lint))
        .unwrap_or_else(|| unparsed(display, "!parse", MODULE_REFUSED));
    match &on_here {
        Some(on_here) => on_here.kept(findings),
        None => findings,
    }
}

/// The `!types` row of a file without types, and what the typed rules that need none to answer and the rules deferred
/// on it report without them. A file that does not parse gets its `!parse` row from the untyped rules.
fn left_without_types(
    (path, text): (&str, &str),
    display: &str,
    settings: &[Setting],
    selected: &[&'static str],
    reason: &str,
) -> Vec<Reported> {
    let mut rows = unparsed(display, "!types", reason);
    let chosen = selected.iter().filter(|name| typed::TYPES_IF_AVAILABLE.contains(name));
    let rules: Vec<Rule> = chosen
        .filter_map(|wanted| typed::TYPED.iter().find(|(name, _)| name == wanted))
        .map(|(_, rule)| *rule)
        .chain(typed::deferred::rules(settings))
        .collect();
    if !rules.is_empty() {
        let types = std::cell::RefCell::new(typed::types::Types::blind(path, text));
        let found = lint_text((path, text), display, settings, (selected, &rules, true), &types);
        rows.extend(
            found
                .into_iter()
                .filter(|row| !row.finding.rule.starts_with('!') && !row.finding.rule.starts_with("custom/")),
        );
    }
    rows
}

/// The findings on a parsed file, or none when the file is to be parsed again as a module.
fn lint_parsed(
    file: &super::ParsedFile,
    display: &str,
    settings: &[Setting],
    (selected, rules, view): (&[&'static str], &[Rule], bool),
    types: &std::cell::RefCell<typed::types::Types>,
) -> Option<Vec<Reported>> {
    match support::early_errors::parsed(file) {
        support::early_errors::Verdict::Refused(reason) => return Some(unparsed(display, "!parse", &reason)),
        support::early_errors::Verdict::Module => return None,
        support::early_errors::Verdict::Linted => {}
    }
    let built = SemanticBuilder::new()
        .with_build_nodes(true)
        .with_check_syntax_error(true)
        .build(file.program);
    if let Some(reason) = support::early_errors::refused(&built) {
        return Some(unparsed(display, "!parse", &reason));
    }
    let semantic = built.semantic;
    let has_types = !types.borrow().is_blind();
    let custom = crate::custom::typescript::targets(file.path, display, has_types);
    let present = gates::Present::of(file.text);
    let checked = gates::is_checked();
    // Building the view costs more than the parse, and a run of few rules has none for most files.
    let beside = beside::waiting(file.path, &present);
    if !(custom || checked || beside.is_some() || rules.iter().any(|rule| present.allows(*rule))) {
        return Some(Vec::new());
    }
    let view = view || custom || beside.as_ref().is_some_and(beside::Waiting::needs_view);
    let view = view.then(|| support::view::View::of(file.program, file.halves));
    let scopes = view
        .as_ref()
        .map(|view| support::scope::Scopes::of(&semantic, view).with_types(types));
    let estree = view.as_ref().zip(scopes.as_ref());
    let mut context = Context {
        file,
        semantic: &semantic,
        estree,
        selected,
        settings,
        types: Some(types),
        display,
        scope: Default::default(),
        findings: Vec::new(),
        refused: None,
    };
    let mut deferred = Vec::new();
    for rule in rules {
        let left_out = !present.allows(*rule);
        if left_out && !checked {
            continue;
        }
        let before = context.findings.len();
        types.borrow_mut().forget_questions();
        rule_times::timed(*rule, || rule(&mut context));
        if left_out {
            gates::none_of(&context.findings[before..]);
        }
        if types.borrow().is_deferred() {
            context.findings.truncate(before);
            deferred.push(*rule);
        }
    }
    context.types = has_types.then_some(types);
    if custom {
        crate::custom::typescript::run(&mut context);
    }
    if let Some(beside) = &beside {
        beside.run((file, &semantic), estree, types);
    }
    if let Some(reason) = context.refused.take() {
        return Some(unparsed(display, "!parse", &reason));
    }
    for reported in &mut context.findings {
        reported.halves = halves::held(reported, file.halves);
    }
    context.findings.extend(typed::deferred::row(display, &deferred));
    Some(context.findings)
}

pub use halves::written;

/// A `key=value` setting of a file. Many files have the same one, so they share its text.
pub type Setting = std::sync::Arc<str>;

/// A file to lint: the path to read, the path to report, and settings for this file alone.
pub struct Listed {
    pub path: String,
    pub display: String,
    pub settings: Vec<Setting>,
}

/// `lint_untyped`, with a panic leaving the file to ESLint. A panic in the typed rules leaves
/// those rules to ESLint for that file and the files after it, whose compiler session may be half way through a
/// request.
fn guarded(file: &Listed, rules: (&[&'static str], &[Rule], bool), has_compiler: bool) -> Vec<Reported> {
    let linted = || lint_untyped(file, rules, has_compiler);
    crate::engine::guard::file("typescript-lint", &file.display, linted)
        .unwrap_or_else(|reason| unparsed(&file.display, "!parse", &reason))
}

/// Lints every file with the untyped rules, in parallel, then with the typed ones against `types`, one file after
/// another. Without `types` the typed rules are left to the caller.
pub fn lint_files(files: &[Listed], rules: &Selection, types: Option<typed::types::Types>) -> Vec<Reported> {
    let has_compiler = types.is_some();
    lint_files_typed_by(files, rules, has_compiler, |typed_files| match types {
        Some(types) => typed::sessions::typed_findings(typed_files, rules, &std::cell::RefCell::new(types)),
        None if rules.needs_types || crate::custom::typescript::needs_types() => without_types(
            typed_files,
            &rules.names,
            "the TypeScript 7 compiler did not open the project",
        ),
        None => Vec::new(),
    })
}

/// The findings of every rule, with the typed rules' findings on the files they run on from `typed`.
pub fn lint_files_typed_by(
    files: &[Listed],
    rules: &Selection,
    has_compiler: bool,
    typed: impl FnOnce(&[&Listed]) -> Vec<Reported>,
) -> Vec<Reported> {
    let (mut findings, deferred) = rules.untyped(files, has_compiler);
    let is_typed =
        |file: &&Listed| (rules.has_typed() && rules.runs_on(file, true)) || deferred.contains_key(&file.display);
    let typed_files: Vec<Listed> = files
        .iter()
        .filter(is_typed)
        .map(|file| typed::deferred::listed(file, deferred.get(&file.display)))
        .collect();
    if !typed_files.is_empty() {
        findings.extend(typed(&typed_files.iter().collect::<Vec<_>>()));
    }
    sorted(findings)
}

/// Lints with up to `sessions` compilers of this call's own. Where every file goes to one of them, it runs the untyped
/// rules there too, on the one tree the file is parsed to.
pub fn lint_files_in_sessions(
    files: &[Listed],
    rules: &mut Selection,
    compiler: (&std::path::Path, &str),
    sessions: usize,
    type_check: Option<&typed::type_check::TypeCheck>,
) -> Vec<Reported> {
    rules.together = !rules.typed.is_empty();
    let rules = &*rules;
    let findings = |files: &[&Listed]| {
        let sessions = typed::sessions::useful(sessions, files.len());
        typed::sessions::findings(|| Some((files, rules)), compiler, sessions, type_check).0
    };
    if rules.together {
        sorted(findings(&files.iter().collect::<Vec<_>>()))
    } else {
        lint_files_typed_by(files, rules, true, findings)
    }
}

/// `lint_files_in_sessions` for a caller that is still finding out what to lint: the sessions open the project and
/// check it meanwhile. The rules of `work` run in the sessions, and without work there are no findings. The session that
/// comes back is still open, for questions about the findings.
pub fn lint_in_waiting_sessions<'w>(
    work: impl FnOnce() -> Option<typed::sessions::Work<'w>> + Send,
    compiler: (&std::path::Path, &str),
    sessions: usize,
    type_check: Option<&typed::type_check::TypeCheck>,
) -> (Vec<Reported>, Option<super::types::session::Session>) {
    let (findings, open) = typed::sessions::findings(work, compiler, sessions, type_check);
    (sorted(findings), open)
}

/// A `!types` row for each file, and the findings of the typed rules that also answer without types.
pub fn without_types(files: &[&Listed], selected: &[&'static str], reason: &str) -> Vec<Reported> {
    let answers = |file: &Listed| {
        selected.iter().any(|name| typed::TYPES_IF_AVAILABLE.contains(name))
            || !typed::deferred::rules(&file.settings).is_empty()
    };
    let left = |file: &&Listed| match crate::engine::encoding::read_typescript(&file.path) {
        Ok(text) if answers(file) => {
            let linted = || left_without_types((&file.path, &text), &file.display, &file.settings, selected, reason);
            crate::engine::guard::file("typescript-lint without types", &file.display, linted)
                .unwrap_or_else(|problem| unparsed(&file.display, "!parse", &problem))
        }
        _ => unparsed(&file.display, "!types", reason),
    };
    files.par_iter().flat_map_iter(left).collect()
}

fn sorted(mut findings: Vec<Reported>) -> Vec<Reported> {
    findings.sort_by(|left, right| {
        let (left, right) = (&left.finding, &right.finding);
        left.file
            .cmp(&right.file)
            .then(left.line.cmp(&right.line))
            .then(left.column.cmp(&right.column))
    });
    findings.dedup_by(|later, earlier| {
        later.finding.rule.starts_with('!')
            && later.finding.file == earlier.finding.file
            && later.finding.rule == earlier.finding.rule
    });
    findings
}

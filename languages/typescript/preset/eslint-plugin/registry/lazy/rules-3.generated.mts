type RuleLoaders = Readonly<Record<string, () => Promise<{ readonly rule: unknown }>>>;

export const partLoaders: RuleLoaders = {
  'no-task-outliving-resource': () =>
    import('../../rules/lifetimes/no-task-outliving-resource.mts'),
  'no-test-helpers-in-source': () => import('../../test-placement/no-test-helpers-in-source.mts'),
  'no-test-retry': () => import('../../test-assertions/no-test-retry.mts'),
  'no-throw': () => import('../../rules/errors/no-throw.mts'),
  'no-time-only-unique-name': () => import('../../rules/unique-names/no-time-only-unique-name.mts'),
  'no-tri-state-boolean': () => import('../../rules/signatures/no-tri-state-boolean.mts'),
  'no-truncating-pair-split': () => import('../../rules/pair-splits/no-truncating-pair-split.mts'),
  'no-truncating-split-limit': () =>
    import('../../rules/split-limits/no-truncating-split-limit.mts'),
  'no-type-lookup-per-node': () => import('../../rules/type-lookups/no-type-lookup-per-node.mts'),
  'no-ui-framework-in-domain': () => import('../../rules/syntax/no-ui-framework-in-domain.mts'),
  'no-unanchored-affix-replace': () =>
    import('../../rules/affixes/no-unanchored-affix-replace.mts'),
  'no-unatomic-writes': () => import('../../rules/transactions/no-unatomic-writes.mts'),
  'no-unbatched-heavy-run': () => import('../../rules/heavy-steps/no-unbatched-heavy-run.mts'),
  'no-unbounded-query-array': () =>
    import('../../rules/queries/arrays/no-unbounded-query-array.mts'),
  'no-unchecked-positional-element': () =>
    import('../../rules/positional-elements/no-unchecked-positional-element.mts'),
  'no-unchecked-response-json': () =>
    import('../../rules/response-json/no-unchecked-response-json.mts'),
  'no-unchecked-url-sink': () => import('../../rules/urls/links/no-unchecked-url-sink.mts'),
  'no-uncleared-shared-mock': () =>
    import('../../test-quality/shared-mocks/no-uncleared-shared-mock.mts'),
  'no-uncleared-timeout': () => import('../../rules/lifecycles/timers/no-uncleared-timeout.mts'),
  'no-unclosed-file-descriptor': () =>
    import('../../rules/resources/descriptors/no-unclosed-file-descriptor.mts'),
  'no-uncoerced-request-input': () =>
    import('../../rules/request-inputs/no-uncoerced-request-input.mts'),
  'no-uncollected-tests': () => import('../../test-isolation/no-uncollected-tests.mts'),
  'no-undefined-only-env-check': () => import('../../rules/config/no-undefined-only-env-check.mts'),
  'no-undefined-orm-filter': () =>
    import('../../test-quality/teardown-filters/no-undefined-orm-filter.mts'),
  'no-unencoded-url-part': () => import('../../rules/urls/construction/no-unencoded-url-part.mts'),
  'no-unescaped-css-selector': () => import('../../rules/selectors/no-unescaped-css-selector.mts'),
  'no-unescaped-filter-value': () =>
    import('../../rules/patterns/filters/no-unescaped-filter-value.mts'),
  'no-unescaped-html-interpolation': () =>
    import('../../rules/patterns/html/no-unescaped-html-interpolation.mts'),
  'no-unescaped-pattern-translation': () =>
    import('../../rules/patterns/no-unescaped-pattern-translation.mts'),
  'no-unfiltered-soft-delete-read': () =>
    import('../../rules/queries/soft-delete/no-unfiltered-soft-delete-read.mts'),
  'no-unguarded-cyclic-recursion': () =>
    import('../../rules/recursion/no-unguarded-cyclic-recursion.mts'),
  'no-unguarded-deleted-items': () =>
    import('../../rules/deleted-items/no-unguarded-deleted-items.mts'),
  'no-unguarded-json-parse': () => import('../../rules/parsing/no-unguarded-json-parse.mts'),
  'no-unguarded-option-list': () =>
    import('../../rules/processes/arguments/no-unguarded-option-list.mts'),
  'no-unguarded-recursion-entry': () =>
    import('../../rules/recursion/guards/no-unguarded-recursion-entry.mts'),
  'no-unguarded-registry-delete': () =>
    import('../../rules/lifecycles/registry/no-unguarded-registry-delete.mts'),
  'no-unhandled-url-parse': () => import('../../rules/parsing/no-unhandled-url-parse.mts'),
  'no-unhandled-void-promise': () => import('../../rules/promises/no-unhandled-void-promise.mts'),
  'no-unindexed-foreign-key': () => import('../../rules/foreign-keys/no-unindexed-foreign-key.mts'),
  'no-uninjectable-delay': () =>
    import('../../rules/test-runtime/lifecycle/no-uninjectable-delay.mts'),
  'no-union-order-dependence': () =>
    import('../../rules/union-order/no-union-order-dependence.mts'),
  'no-unisolated-job-loop': () => import('../../rules/jobs/no-unisolated-job-loop.mts'),
  'no-unknown-in-domain': () => import('../../rules/boundaries/no-unknown-in-domain.mts'),
  'no-unknown-main-folder': () => import('../../rules/guards/no-unknown-main-folder.mts'),
  'no-unknown-tree-sitter-field': () =>
    import('../../rules/tree-sitter/no-unknown-tree-sitter-field.mts'),
  'no-unmapped-exception': () => import('../../rules/errors/unmapped/no-unmapped-exception.mts'),
  'no-unordered-query': () => import('../../rules/queries/order/no-unordered-query.mts'),
  'no-unowned-async-assertion': () =>
    import('../../test-assertions/unowned-async/no-unowned-async-assertion.mts'),
  'no-unpaged-listing': () => import('../../rules/listings/no-unpaged-listing.mts'),
  'no-unpinned-assertion': () => import('../../test-assertions/no-unpinned-assertion.mts'),
  'no-unreleased-solver': () => import('../../rules/native-handles/no-unreleased-solver.mts'),
  'no-unresolved-relative-url': () =>
    import('../../rules/urls/construction/no-unresolved-relative-url.mts'),
  'no-unsafe-deserialization': () =>
    import('../../rules/security/deserialization/no-unsafe-deserialization.mts'),
  'no-unsafe-path-join': () => import('../../rules/guards/no-unsafe-path-join.mts'),
  'no-unscoped-record-access': () =>
    import('../../rules/record-scope/no-unscoped-record-access.mts'),
  'no-unstripped-remote-text': () => import('../../rules/terminal/no-unstripped-remote-text.mts'),
  'no-untrimmed-request-text': () =>
    import('../../rules/request-text/no-untrimmed-request-text.mts'),
  'no-unused-dom-environment': () =>
    import('../../rules/test-runtime/environment/no-unused-dom-environment.mts'),
  'no-unvalidated-schema-field': () =>
    import('../../rules/boundaries/no-unvalidated-schema-field.mts'),
  'no-unversioned-orm-entity': () =>
    import('../../rules/database/versions/no-unversioned-orm-entity.mts'),
  'no-use-after-await-when-disposed': () =>
    import('../../rules/cancellation/disposal/no-use-after-await-when-disposed.mts'),
  'no-utc-date-as-local-date': () =>
    import('../../rules/time/utc-dates/no-utc-date-as-local-date.mts'),
  'no-wait-for-with-fake-timers': () =>
    import('../../rules/test-runtime/assertions/no-wait-for-with-fake-timers.mts'),
  'no-wall-clock-bound-in-tests': () =>
    import('../../rules/test-runtime/time-bounds/no-wall-clock-bound-in-tests.mts'),
  'no-wall-clock-elapsed': () => import('../../rules/wall-clock/no-wall-clock-elapsed.mts'),
  'no-wasted-collection-step': () =>
    import('../../rules/collections/pipelines/no-wasted-collection-step.mts'),
  'no-weak-assertion': () => import('../../test-assertions/weak-assertion/no-weak-assertion.mts'),
  'no-weak-hash': () => import('../../rules/security/hash/no-weak-hash.mts'),
  'no-whole-list-json-text': () => import('../../rules/whole-lists/no-whole-list-json-text.mts'),
  'no-whole-rows-for-one-value': () =>
    import('../../rules/queries/columns/no-whole-rows-for-one-value.mts'),
  'no-work-before-early-exit': () =>
    import('../../rules/repeated-work/early-exits/no-work-before-early-exit.mts'),
  'no-worker-state-in-concurrent-tests': () =>
    import('../../test-quality/concurrent-tests/no-worker-state-in-concurrent-tests.mts'),
  'no-wrapper-only-timeout': () =>
    import('../../rules/processes/wrappers/no-wrapper-only-timeout.mts'),
  'preserve-error-cause': () => import('../../rules/errors/preserve-error-cause.mts'),
  'promise-wait-deadline': () => import('../../rules/promises/executors/promise-wait-deadline.mts'),
  'react-controlled-input': () => import('../../rules/react/forms/react-controlled-input.mts'),
  'react-effect-needs-dependencies': () =>
    import('../../rules/react/effects/react-effect-needs-dependencies.mts'),
  'react-field-has-label': () => import('../../rules/react/forms/react-field-has-label.mts'),
  'react-i18next-escape-value': () =>
    import('../../rules/react/i18n/react-i18next-escape-value.mts'),
  'react-mutation-drops-failure': () =>
    import('../../rules/react/mutations/react-mutation-drops-failure.mts'),
  'react-no-direct-dom': () => import('../../rules/react/render/react-no-direct-dom.mts'),
  'react-no-dropped-effect-handle': () =>
    import('../../rules/react/handles/react-no-dropped-effect-handle.mts'),
  'react-no-eager-initial-value': () =>
    import('../../rules/react/initial-values/react-no-eager-initial-value.mts'),
  'react-no-effect-data-fetching': () =>
    import('../../rules/react/react-no-effect-data-fetching.mts'),
  'react-no-effect-derived-state': () =>
    import('../../rules/react/react-no-effect-derived-state.mts'),
  'react-no-effect-event-handling': () =>
    import('../../rules/react/render/react-no-effect-event-handling.mts'),
  'react-no-hardcoded-colors': () =>
    import('../../rules/react/theme/react-no-hardcoded-colors.mts'),
  'react-no-hydration-mismatch': () =>
    import('../../rules/react/hydration/react-no-hydration-mismatch.mts'),
  'react-no-leaked-effect-resource': () =>
    import('../../rules/react/effects/react-no-leaked-effect-resource.mts'),
  'react-no-literal-id-in-list-component': () =>
    import('../../rules/react/ids/react-no-literal-id-in-list-component.mts'),
  'react-no-random-key': () => import('../../rules/react/render/react-no-random-key.mts'),
  'react-no-render-side-effect': () =>
    import('../../rules/react/purity/react-no-render-side-effect.mts'),
  'react-no-stale-state-update': () =>
    import('../../rules/react/state/react-no-stale-state-update.mts'),
  'react-no-uncached-use-promise': () =>
    import('../../rules/react/purity/react-no-uncached-use-promise.mts'),
  'react-no-unstable-hook-dependency': () =>
    import('../../rules/react/hook-values/react-no-unstable-hook-dependency.mts'),
  'react-no-unstable-memo-props': () =>
    import('../../rules/react/memo-props/react-no-unstable-memo-props.mts'),
  'react-no-unstable-selector-result': () =>
    import('../../rules/react/stores/react-no-unstable-selector-result.mts'),
  'react-no-unstable-store-subscribe': () =>
    import('../../rules/react/stores/react-no-unstable-store-subscribe.mts'),
  'react-pure-state-updater': () => import('../../rules/react/state/react-pure-state-updater.mts'),
  'react-single-styling-approach': () =>
    import('../../rules/react/react-single-styling-approach.mts'),
  'react-test-no-implementation-details': () =>
    import('../../rules/react-tests/react-test-no-implementation-details.mts'),
};

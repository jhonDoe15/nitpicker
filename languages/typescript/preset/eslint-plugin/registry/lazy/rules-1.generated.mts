type RuleLoaders = Readonly<Record<string, () => Promise<{ readonly rule: unknown }>>>;

export const partLoaders: RuleLoaders = {
  'bounded-container-teardown': () =>
    import('../../rules/test-runtime/lifecycle/bounded-container-teardown.mts'),
  'cognitive-complexity': () => import('../../rules/analysis/cognitive-complexity.mts'),
  'container-pause-requires-finally-unpause': () =>
    import('../../rules/test-runtime/lifecycle/container-pause-requires-finally-unpause.mts'),
  'contract-infrastructure-type': () =>
    import('../../rules/contracts/contract-infrastructure-type.mts'),
  'effect-no-manual-error-tag': () =>
    import('../../rules/effect/tags/effect-no-manual-error-tag.mts'),
  'effect-no-manual-tag-comparison': () =>
    import('../../rules/effect/tags/effect-no-manual-tag-comparison.mts'),
  'effect-no-manual-tagged-construction': () =>
    import('../../rules/effect/tags/effect-no-manual-tagged-construction.mts'),
  'effect-no-service-constructor-imports': () =>
    import('../../rules/effect/effect-no-service-constructor-imports.mts'),
  'effect-prefer-match': () => import('../../rules/effect/effect-prefer-match.mts'),
  'exhaustive-union-predicate': () =>
    import('../../rules/api-shape/exhaustive-union-predicate.mts'),
  'fake-timers-require-restore': () => import('../../test-quality/fake-timers-require-restore.mts'),
  'file-name-casing': () => import('../../rules/naming/file-name-casing.mts'),
  'handler-entity-type': () => import('../../rules/handlers/handler-entity-type.mts'),
  'hermetic-git-in-tests': () =>
    import('../../rules/test-runtime/processes/hermetic-git-in-tests.mts'),
  'hover-test-needs-keyboard': () =>
    import('../../rules/react-tests/hover-test-needs-keyboard.mts'),
  'integration-test-uses-approved-harness': () =>
    import('../../rules/test-runtime/processes/integration-test-uses-approved-harness.mts'),
  'naming-convention': () => import('../../rules/wrapped/naming-convention.mts'),
  'no-accumulating-group-spread': () =>
    import('../../rules/repeated-work/groups/no-accumulating-group-spread.mts'),
  'no-accumulating-spread': () => import('../../rules/collections/no-accumulating-spread.mts'),
  'no-accumulator-concat': () => import('../../rules/collections/no-accumulator-concat.mts'),
  'no-add-only-collection': () =>
    import('../../rules/lifecycles/growth/no-add-only-collection.mts'),
  'no-aggregate-package-for-one-member': () =>
    import('../../rules/dependencies/no-aggregate-package-for-one-member.mts'),
  'no-all-or-nothing-batch': () => import('../../rules/batches/no-all-or-nothing-batch.mts'),
  'no-ambiguous-lookup-key': () => import('../../rules/lookup-keys/no-ambiguous-lookup-key.mts'),
  'no-array-spread-arguments': () =>
    import('../../rules/collections/call-spreads/no-array-spread-arguments.mts'),
  'no-assertion-in-loop': () =>
    import('../../test-assertions/loop-assertions/no-assertion-in-loop.mts'),
  'no-blank-number-coercion': () => import('../../rules/number-input/no-blank-number-coercion.mts'),
  'no-boolean-flag-parameter': () => import('../../rules/flags/no-boolean-flag-parameter.mts'),
  'no-branch-in-composition-root': () =>
    import('../../rules/boundaries/no-branch-in-composition-root.mts'),
  'no-btoa-on-runtime-text': () => import('../../rules/encoding/no-btoa-on-runtime-text.mts'),
  'no-buffered-growing-output': () =>
    import('../../rules/processes/output/no-buffered-growing-output.mts'),
  'no-cache-after-guard-fallback': () =>
    import('../../rules/recursion/guards/no-cache-after-guard-fallback.mts'),
  'no-cache-per-inner-unit': () => import('../../rules/rebuilt-work/no-cache-per-inner-unit.mts'),
  'no-cache-write-in-transaction': () =>
    import('../../rules/transactions/cache-writes/no-cache-write-in-transaction.mts'),
  'no-cached-rejection': () => import('../../rules/lifecycles/memo/no-cached-rejection.mts'),
  'no-case-mismatched-lookup': () => import('../../rules/lookups/no-case-mismatched-lookup.mts'),
  'no-case-mixed-header-merge': () =>
    import('../../rules/urls/requests/no-case-mixed-header-merge.mts'),
  'no-case-sensitive-path-compare': () =>
    import('../../rules/urls/paths/no-case-sensitive-path-compare.mts'),
  'no-check-then-write': () => import('../../rules/transactions/no-check-then-write.mts'),
  'no-child-exit-event': () => import('../../rules/processes/events/no-child-exit-event.mts'),
  'no-child-wait-after-local-work': () =>
    import('../../rules/heavy-steps/no-child-wait-after-local-work.mts'),
  'no-chunkwise-stream-text': () => import('../../rules/chunks/no-chunkwise-stream-text.mts'),
  'no-cleanup-skipped-on-failure': () =>
    import('../../rules/lifecycles/release/no-cleanup-skipped-on-failure.mts'),
  'no-collected-stream-rows': () => import('../../rules/streams/no-collected-stream-rows.mts'),
  'no-comments': () => import('../../rules/modules/no-comments.mts'),
  'no-compatibility-shim': () => import('../../rules/signatures/no-compatibility-shim.mts'),
  'no-constant-lookup-in-loop': () =>
    import('../../rules/repeated-work/constant-lookups/no-constant-lookup-in-loop.mts'),
  'no-copied-constant': () =>
    import('../../test-assertions/copied-constants/no-copied-constant.mts'),
  'no-copy-pasted-tests': () => import('../../test-quality/no-copy-pasted-tests.mts'),
  'no-costly-collection-form': () =>
    import('../../rules/collections/costly-forms/no-costly-collection-form.mts'),
  'no-dataloader-batch-mismatch': () =>
    import('../../rules/dataloaders/no-dataloader-batch-mismatch.mts'),
  'no-decided-condition': () => import('../../rules/decided/no-decided-condition.mts'),
  'no-default-export': () => import('../../rules/syntax/no-default-export.mts'),
  'no-depth-only-worklist': () => import('../../rules/worklists/no-depth-only-worklist.mts'),
  'no-dev-dependency-in-production': () =>
    import('../../rules/dependencies/no-dev-dependency-in-production.mts'),
  'no-directory-passing-existence-check': () =>
    import('../../rules/urls/files/no-directory-passing-existence-check.mts'),
  'no-disabled-tls-verification': () =>
    import('../../rules/security/tls/no-disabled-tls-verification.mts'),
  'no-double-decode': () => import('../../rules/urls/decoding/no-double-decode.mts'),
  'no-dropped-delegate-result': () =>
    import('../../rules/delegation/no-dropped-delegate-result.mts'),
  'no-dropped-log-arguments': () => import('../../rules/logging/no-dropped-log-arguments.mts'),
  'no-dropped-subscription-handle': () =>
    import('../../rules/lifecycles/subscriptions/no-dropped-subscription-handle.mts'),
  'no-dropped-test-callback': () =>
    import('../../test-assertions/dropped-callback/no-dropped-test-callback.mts'),
  'no-dual-write': () => import('../../rules/writes/no-dual-write.mts'),
  'no-dynamic-import-of-path': () => import('../../rules/urls/paths/no-dynamic-import-of-path.mts'),
  'no-eager-relation': () => import('../../rules/persistence/no-eager-relation.mts'),
  'no-early-wait-on-started-work': () =>
    import('../../rules/waterfalls/no-early-wait-on-started-work.mts'),
  'no-empty-every-signal': () => import('../../rules/empty-lists/no-empty-every-signal.mts'),
  'no-error-response-without-status': () =>
    import('../../rules/handlers/error-status/no-error-response-without-status.mts'),
  'no-expanding-replacement-string': () =>
    import('../../rules/patterns/replacements/no-expanding-replacement-string.mts'),
  'no-external-executables-in-unit-tests': () =>
    import('../../rules/test-runtime/processes/no-external-executables-in-unit-tests.mts'),
  'no-falsy-default': () => import('../../rules/signatures/no-falsy-default.mts'),
  'no-falsy-error-check': () => import('../../rules/errors/falsy-errors/no-falsy-error-check.mts'),
  'no-filtered-positional-pairing': () =>
    import('../../rules/repeated-work/pairings/no-filtered-positional-pairing.mts'),
  'no-first-test-charged-setup': () =>
    import('../../rules/test-runtime/lifecycle/no-first-test-charged-setup.mts'),
  'no-fixed-port-in-tests': () =>
    import('../../rules/test-runtime/ports/no-fixed-port-in-tests.mts'),
  'no-fixed-sleep-synchronization': () =>
    import('../../rules/test-runtime/lifecycle/no-fixed-sleep-synchronization.mts'),
  'no-float-equality-in-tests': () =>
    import('../../test-assertions/no-float-equality-in-tests.mts'),
  'no-forwarding-method-alias': () =>
    import('../../rules/api-shape/no-forwarding-method-alias.mts'),
  'no-forwarding-wrapper': () => import('../../rules/api-shape/no-forwarding-wrapper.mts'),
  'no-full-list-for-early-answer': () =>
    import('../../rules/equal-forms/no-full-list-for-early-answer.mts'),
  'no-generic-name': () => import('../../rules/naming/no-generic-name.mts'),
  'no-git-repository-per-test': () =>
    import('../../rules/test-runtime/processes/no-git-repository-per-test.mts'),
  'no-growing-process-arguments': () =>
    import('../../rules/processes/arguments/no-growing-process-arguments.mts'),
  'no-hand-quoted-generated-code': () =>
    import('../../rules/generated-code/no-hand-quoted-generated-code.mts'),
  'no-handwritten-boundary-guard': () =>
    import('../../rules/boundaries/no-handwritten-boundary-guard.mts'),
  'no-hardcoded-secret': () => import('../../rules/secrets/no-hardcoded-secret.mts'),
  'no-head-cut-error-output': () =>
    import('../../rules/processes/messages/no-head-cut-error-output.mts'),
  'no-host-port-colon-split': () => import('../../rules/host-splits/no-host-port-colon-split.mts'),
  'no-in-memory-query': () => import('../../rules/queries/no-in-memory-query.mts'),
  'no-in-presence-check': () => import('../../rules/presence/no-in-presence-check.mts'),
  'no-incomplete-cache-key': () => import('../../rules/caches/no-incomplete-cache-key.mts'),
  'no-incomplete-escaping': () => import('../../rules/escaping/no-incomplete-escaping.mts'),
  'no-inconsistent-comparator': () =>
    import('../../rules/comparisons/no-inconsistent-comparator.mts'),
  'no-index-bound-off-by-one': () =>
    import('../../rules/index-bounds/no-index-bound-off-by-one.mts'),
  'no-inherited-git-environment': () =>
    import('../../rules/processes/repository/no-inherited-git-environment.mts'),
  'no-internal-module-mocks': () =>
    import('../../rules/test-runtime/assertions/no-internal-module-mocks.mts'),
  'no-interpolated-log-message': () =>
    import('../../rules/logging/interpolation/no-interpolated-log-message.mts'),
  'no-interval-polling-in-tests': () =>
    import('../../rules/test-runtime/lifecycle/no-interval-polling-in-tests.mts'),
  'no-io-in-loop': () => import('../../rules/loops/no-io-in-loop.mts'),
  'no-keyword-regex-over-source': () =>
    import('../../rules/source-text/no-keyword-regex-over-source.mts'),
};

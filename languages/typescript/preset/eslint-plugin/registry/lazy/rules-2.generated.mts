type RuleLoaders = Readonly<Record<string, () => Promise<{ readonly rule: unknown }>>>;

export const partLoaders: RuleLoaders = {
  'no-lazy-relation-in-loop': () => import('../../rules/effects/no-lazy-relation-in-loop.mts'),
  'no-listen-on-all-interfaces': () =>
    import('../../rules/listeners/no-listen-on-all-interfaces.mts'),
  'no-listing-order-in-assertions': () =>
    import('../../rules/test-runtime/listing-order/no-listing-order-in-assertions.mts'),
  'no-loaded-rows-saved-back': () =>
    import('../../rules/queries/rows/no-loaded-rows-saved-back.mts'),
  'no-local-time-zone': () => import('../../rules/time/no-local-time-zone.mts'),
  'no-log-and-rethrow': () => import('../../rules/errors/catch-handling/no-log-and-rethrow.mts'),
  'no-lookup-as-presence': () => import('../../rules/presence/lookups/no-lookup-as-presence.mts'),
  'no-lookup-per-element': () =>
    import('../../rules/concurrency/reactive/no-lookup-per-element.mts'),
  'no-loop-invariant-copy': () =>
    import('../../rules/repeated-work/copies/no-loop-invariant-copy.mts'),
  'no-lossy-json-stringify': () => import('../../rules/json-values/no-lossy-json-stringify.mts'),
  'no-lossy-utf8-decode': () => import('../../rules/decoding/no-lossy-utf8-decode.mts'),
  'no-magic-numbers': () => import('../../rules/wrapped/no-magic-numbers.mts'),
  'no-malformed-query-text': () => import('../../rules/query-text/no-malformed-query-text.mts'),
  'no-managed-resource-construction-outside-composition-roots': () =>
    import('../../rules/boundaries/no-managed-resource-construction-outside-composition-roots.mts'),
  'no-many-to-many-cascade-remove': () =>
    import('../../rules/persistence/no-many-to-many-cascade-remove.mts'),
  'no-mapped-copy-for-single-pass': () =>
    import('../../rules/whole-lists/no-mapped-copy-for-single-pass.mts'),
  'no-mismatched-precondition-message': () =>
    import('../../rules/preconditions/no-mismatched-precondition-message.mts'),
  'no-misplaced-middleware': () =>
    import('../../rules/middleware-order/no-misplaced-middleware.mts'),
  'no-mocking-subject-under-test': () =>
    import('../../rules/test-runtime/assertions/no-mocking-subject-under-test.mts'),
  'no-module-level-let': () => import('../../rules/modules/no-module-level-let.mts'),
  'no-module-level-mutable-state': () =>
    import('../../rules/guards/no-module-level-mutable-state.mts'),
  'no-moving-image-in-tests': () =>
    import('../../rules/test-runtime/images/no-moving-image-in-tests.mts'),
  'no-multiple-collection-joins': () =>
    import('../../rules/joins/no-multiple-collection-joins.mts'),
  'no-mutating-method-in-domain': () =>
    import('../../rules/domain/no-mutating-method-in-domain.mts'),
  'no-nan-only-check': () => import('../../rules/numbers/no-nan-only-check.mts'),
  'no-negative-count': () => import('../../rules/counts/no-negative-count.mts'),
  'no-newline-only-line-split': () =>
    import('../../rules/line-splits/no-newline-only-line-split.mts'),
  'no-node-process-per-test': () =>
    import('../../rules/test-runtime/processes/no-node-process-per-test.mts'),
  'no-non-latin1-header-value': () => import('../../rules/encoding/no-non-latin1-header-value.mts'),
  'no-null': () => import('../../rules/syntax/no-null.mts'),
  'no-null-branch-fall-through': () =>
    import('../../rules/null-branches/no-null-branch-fall-through.mts'),
  'no-operand-depth-recursion': () =>
    import('../../rules/recursion/operands/no-operand-depth-recursion.mts'),
  'no-operand-slip': () => import('../../rules/operands/no-operand-slip.mts'),
  'no-orm-query-logging': () => import('../../rules/database/no-orm-query-logging.mts'),
  'no-orm-schema-sync': () => import('../../rules/database/no-orm-schema-sync.mts'),
  'no-overflowing-backoff': () => import('../../rules/backoff/no-overflowing-backoff.mts'),
  'no-overlapping-typescript-programs': () =>
    import('../../rules/program-lifetimes/no-overlapping-typescript-programs.mts'),
  'no-package-lookup-per-item': () =>
    import('../../rules/repeated-work/constant-lookups/no-package-lookup-per-item.mts'),
  'no-pair-generator-per-cell': () =>
    import('../../rules/repeated-work/pairings/no-pair-generator-per-cell.mts'),
  'no-parameter-mutation': () => import('../../rules/signatures/no-parameter-mutation.mts'),
  'no-parse-held-across-project-read': () =>
    import('../../rules/memory-peaks/no-parse-held-across-project-read.mts'),
  'no-partial-output-assertion': () =>
    import('../../rules/test-runtime/assertions/no-partial-output-assertion.mts'),
  'no-pattern-compiled-in-loop': () =>
    import('../../rules/repeated-work/patterns/no-pattern-compiled-in-loop.mts'),
  'no-per-call-debounce': () => import('../../rules/lifecycles/debounce/no-per-call-debounce.mts'),
  'no-per-call-registration': () =>
    import('../../rules/lifecycles/registrations/no-per-call-registration.mts'),
  'no-per-item-cache-growth': () =>
    import('../../rules/program-lifetimes/no-per-item-cache-growth.mts'),
  'no-pipe-dropping-errors': () => import('../../rules/streams/no-pipe-dropping-errors.mts'),
  'no-placeholder-implementation': () =>
    import('../../rules/placeholders/no-placeholder-implementation.mts'),
  'no-prefix-without-boundary': () => import('../../rules/affixes/no-prefix-without-boundary.mts'),
  'no-presence-truthiness': () => import('../../rules/truthiness/no-presence-truthiness.mts'),
  'no-process-access-outside-composition-root': () =>
    import('../../rules/guards/no-process-access-outside-composition-root.mts'),
  'no-process-globals-outside-main-guard': () =>
    import('../../rules/modules/no-process-globals-outside-main-guard.mts'),
  'no-production-console': () => import('../../rules/modules/no-production-console.mts'),
  'no-production-imports-in-setup-files': () =>
    import('../../test-isolation/no-production-imports-in-setup-files.mts'),
  'no-promise-chain': () => import('../../rules/syntax/no-promise-chain.mts'),
  'no-prototype-key-access': () => import('../../rules/prototype-keys/no-prototype-key-access.mts'),
  'no-query-per-parent': () => import('../../rules/resolvers/no-query-per-parent.mts'),
  'no-raised-test-timeout': () =>
    import('../../rules/test-runtime/assertions/no-raised-test-timeout.mts'),
  'no-raw-http-value': () => import('../../rules/http-values/no-raw-http-value.mts'),
  'no-read-all-before-pass': () =>
    import('../../rules/repeated-work/read-all/no-read-all-before-pass.mts'),
  'no-real-time-random-or-network': () =>
    import('../../test-isolation/no-real-time-random-or-network.mts'),
  'no-recursive-walk-per-visited-node': () =>
    import('../../rules/repeated-work/visited-walks/no-recursive-walk-per-visited-node.mts'),
  'no-release-outside-finally': () =>
    import('../../rules/resources/release/no-release-outside-finally.mts'),
  'no-remote-call-in-transaction': () =>
    import('../../rules/effects/no-remote-call-in-transaction.mts'),
  'no-remote-call-under-lock': () => import('../../rules/effects/no-remote-call-under-lock.mts'),
  'no-repeated-call': () => import('../../rules/repeated-work/repeated-calls/no-repeated-call.mts'),
  'no-repeated-keyed-scan': () =>
    import('../../rules/repeated-work/keyed-scans/no-repeated-keyed-scan.mts'),
  'no-repeated-parse-per-item': () =>
    import('../../rules/repeated-work/parses/no-repeated-parse-per-item.mts'),
  'no-repeated-string-literal': () => import('../../rules/literals/no-repeated-string-literal.mts'),
  'no-replacing-collection-merge': () =>
    import('../../rules/repeated-work/merges/no-replacing-collection-merge.mts'),
  'no-retry-without-idempotency': () =>
    import('../../rules/writes/no-retry-without-idempotency.mts'),
  'no-route-without-auth': () => import('../../rules/route-auth/no-route-without-auth.mts'),
  'no-runtime-exclusive-props-check': () =>
    import('../../rules/react-props/no-runtime-exclusive-props-check.mts'),
  'no-scan-per-call-over-fixed-collection': () =>
    import('../../rules/rebuilt-work/no-scan-per-call-over-fixed-collection.mts'),
  'no-secret-in-log': () => import('../../rules/secrets/no-secret-in-log.mts'),
  'no-self-recursion': () => import('../../rules/control/no-self-recursion.mts'),
  'no-send-without-return': () =>
    import('../../rules/handlers/fall-through/no-send-without-return.mts'),
  'no-sequential-independent-reads': () =>
    import('../../rules/waterfalls/no-sequential-independent-reads.mts'),
  'no-server-or-worker-per-test': () =>
    import('../../rules/test-runtime/processes/no-server-or-worker-per-test.mts'),
  'no-service-locator': () => import('../../rules/service-locator/no-service-locator.mts'),
  'no-shadowed-spread-key': () => import('../../rules/spreads/no-shadowed-spread-key.mts'),
  'no-shared-stateful-regex': () => import('../../rules/regex/no-shared-stateful-regex.mts'),
  'no-shared-temp-path-in-tests': () =>
    import('../../rules/test-runtime/temp-paths/no-shared-temp-path-in-tests.mts'),
  'no-shared-test-state': () => import('../../test-quality/no-shared-test-state.mts'),
  'no-shell-string-command': () => import('../../rules/guards/no-shell-string-command.mts'),
  'no-shrinking-worklist-join': () =>
    import('../../rules/worklists/no-shrinking-worklist-join.mts'),
  'no-silent-catch': () => import('../../rules/errors/no-silent-catch.mts'),
  'no-single-folder-config-lookup': () =>
    import('../../rules/config/no-single-folder-config-lookup.mts'),
  'no-single-shape-manifest-field': () =>
    import('../../rules/manifests/no-single-shape-manifest-field.mts'),
  'no-singular-and-plural-prop': () =>
    import('../../rules/api-shape/no-singular-and-plural-prop.mts'),
  'no-slash-only-redirect-guard': () =>
    import('../../rules/urls/requests/no-slash-only-redirect-guard.mts'),
  'no-sql-string-building': () => import('../../rules/security/sql/no-sql-string-building.mts'),
  'no-stale-retry-after-conflict': () =>
    import('../../rules/writes/stale-retries/no-stale-retry-after-conflict.mts'),
  'no-stat-per-listed-entry': () =>
    import('../../rules/repeated-work/listings/no-stat-per-listed-entry.mts'),
  'no-status-only-spawn-check': () =>
    import('../../rules/processes/results/no-status-only-spawn-check.mts'),
  'no-stderr-as-failure': () => import('../../rules/processes/results/no-stderr-as-failure.mts'),
  'no-string-as-regex': () => import('../../rules/regex/no-string-as-regex.mts'),
  'no-string-length-as-byte-count': () =>
    import('../../rules/byte-limits/no-string-length-as-byte-count.mts'),
  'no-subtree-search-per-ancestor': () =>
    import('../../rules/repeated-work/ancestors/no-subtree-search-per-ancestor.mts'),
  'no-surrogate-splitting-cut': () =>
    import('../../rules/text-truncation/no-surrogate-splitting-cut.mts'),
};

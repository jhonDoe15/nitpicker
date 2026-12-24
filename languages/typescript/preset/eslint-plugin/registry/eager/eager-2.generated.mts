import { rule as ruleNoLazyRelationInLoop } from '../../rules/effects/no-lazy-relation-in-loop.mts';
import { rule as ruleNoListenOnAllInterfaces } from '../../rules/listeners/no-listen-on-all-interfaces.mts';
import { rule as ruleNoListingOrderInAssertions } from '../../rules/test-runtime/listing-order/no-listing-order-in-assertions.mts';
import { rule as ruleNoLoadedRowsSavedBack } from '../../rules/queries/rows/no-loaded-rows-saved-back.mts';
import { rule as ruleNoLocalTimeZone } from '../../rules/time/no-local-time-zone.mts';
import { rule as ruleNoLogAndRethrow } from '../../rules/errors/catch-handling/no-log-and-rethrow.mts';
import { rule as ruleNoLookupAsPresence } from '../../rules/presence/lookups/no-lookup-as-presence.mts';
import { rule as ruleNoLookupPerElement } from '../../rules/concurrency/reactive/no-lookup-per-element.mts';
import { rule as ruleNoLoopInvariantCopy } from '../../rules/repeated-work/copies/no-loop-invariant-copy.mts';
import { rule as ruleNoLossyJsonStringify } from '../../rules/json-values/no-lossy-json-stringify.mts';
import { rule as ruleNoLossyUtf8Decode } from '../../rules/decoding/no-lossy-utf8-decode.mts';
import { rule as ruleNoMagicNumbers } from '../../rules/wrapped/no-magic-numbers.mts';
import { rule as ruleNoMalformedQueryText } from '../../rules/query-text/no-malformed-query-text.mts';
import { rule as ruleNoManagedResourceConstructionOutsideCompositionRoots } from '../../rules/boundaries/no-managed-resource-construction-outside-composition-roots.mts';
import { rule as ruleNoManyToManyCascadeRemove } from '../../rules/persistence/no-many-to-many-cascade-remove.mts';
import { rule as ruleNoMappedCopyForSinglePass } from '../../rules/whole-lists/no-mapped-copy-for-single-pass.mts';
import { rule as ruleNoMismatchedPreconditionMessage } from '../../rules/preconditions/no-mismatched-precondition-message.mts';
import { rule as ruleNoMisplacedMiddleware } from '../../rules/middleware-order/no-misplaced-middleware.mts';
import { rule as ruleNoMockingSubjectUnderTest } from '../../rules/test-runtime/assertions/no-mocking-subject-under-test.mts';
import { rule as ruleNoModuleLevelLet } from '../../rules/modules/no-module-level-let.mts';
import { rule as ruleNoModuleLevelMutableState } from '../../rules/guards/no-module-level-mutable-state.mts';
import { rule as ruleNoMovingImageInTests } from '../../rules/test-runtime/images/no-moving-image-in-tests.mts';
import { rule as ruleNoMultipleCollectionJoins } from '../../rules/joins/no-multiple-collection-joins.mts';
import { rule as ruleNoMutatingMethodInDomain } from '../../rules/domain/no-mutating-method-in-domain.mts';
import { rule as ruleNoNanOnlyCheck } from '../../rules/numbers/no-nan-only-check.mts';
import { rule as ruleNoNegativeCount } from '../../rules/counts/no-negative-count.mts';
import { rule as ruleNoNewlineOnlyLineSplit } from '../../rules/line-splits/no-newline-only-line-split.mts';
import { rule as ruleNoNodeProcessPerTest } from '../../rules/test-runtime/processes/no-node-process-per-test.mts';
import { rule as ruleNoNonLatin1HeaderValue } from '../../rules/encoding/no-non-latin1-header-value.mts';
import { rule as ruleNoNull } from '../../rules/syntax/no-null.mts';
import { rule as ruleNoNullBranchFallThrough } from '../../rules/null-branches/no-null-branch-fall-through.mts';
import { rule as ruleNoOperandDepthRecursion } from '../../rules/recursion/operands/no-operand-depth-recursion.mts';
import { rule as ruleNoOperandSlip } from '../../rules/operands/no-operand-slip.mts';
import { rule as ruleNoOrmQueryLogging } from '../../rules/database/no-orm-query-logging.mts';
import { rule as ruleNoOrmSchemaSync } from '../../rules/database/no-orm-schema-sync.mts';
import { rule as ruleNoOverflowingBackoff } from '../../rules/backoff/no-overflowing-backoff.mts';
import { rule as ruleNoOverlappingTypescriptPrograms } from '../../rules/program-lifetimes/no-overlapping-typescript-programs.mts';
import { rule as ruleNoPackageLookupPerItem } from '../../rules/repeated-work/constant-lookups/no-package-lookup-per-item.mts';
import { rule as ruleNoPairGeneratorPerCell } from '../../rules/repeated-work/pairings/no-pair-generator-per-cell.mts';
import { rule as ruleNoParameterMutation } from '../../rules/signatures/no-parameter-mutation.mts';
import { rule as ruleNoParseHeldAcrossProjectRead } from '../../rules/memory-peaks/no-parse-held-across-project-read.mts';
import { rule as ruleNoPartialOutputAssertion } from '../../rules/test-runtime/assertions/no-partial-output-assertion.mts';
import { rule as ruleNoPatternCompiledInLoop } from '../../rules/repeated-work/patterns/no-pattern-compiled-in-loop.mts';
import { rule as ruleNoPerCallDebounce } from '../../rules/lifecycles/debounce/no-per-call-debounce.mts';
import { rule as ruleNoPerCallRegistration } from '../../rules/lifecycles/registrations/no-per-call-registration.mts';
import { rule as ruleNoPerItemCacheGrowth } from '../../rules/program-lifetimes/no-per-item-cache-growth.mts';
import { rule as ruleNoPipeDroppingErrors } from '../../rules/streams/no-pipe-dropping-errors.mts';
import { rule as ruleNoPlaceholderImplementation } from '../../rules/placeholders/no-placeholder-implementation.mts';
import { rule as ruleNoPrefixWithoutBoundary } from '../../rules/affixes/no-prefix-without-boundary.mts';
import { rule as ruleNoPresenceTruthiness } from '../../rules/truthiness/no-presence-truthiness.mts';
import { rule as ruleNoProcessAccessOutsideCompositionRoot } from '../../rules/guards/no-process-access-outside-composition-root.mts';
import { rule as ruleNoProcessGlobalsOutsideMainGuard } from '../../rules/modules/no-process-globals-outside-main-guard.mts';
import { rule as ruleNoProductionConsole } from '../../rules/modules/no-production-console.mts';
import { rule as ruleNoProductionImportsInSetupFiles } from '../../test-isolation/no-production-imports-in-setup-files.mts';
import { rule as ruleNoPromiseChain } from '../../rules/syntax/no-promise-chain.mts';
import { rule as ruleNoPrototypeKeyAccess } from '../../rules/prototype-keys/no-prototype-key-access.mts';
import { rule as ruleNoQueryPerParent } from '../../rules/resolvers/no-query-per-parent.mts';
import { rule as ruleNoRaisedTestTimeout } from '../../rules/test-runtime/assertions/no-raised-test-timeout.mts';
import { rule as ruleNoRawHttpValue } from '../../rules/http-values/no-raw-http-value.mts';
import { rule as ruleNoReadAllBeforePass } from '../../rules/repeated-work/read-all/no-read-all-before-pass.mts';
import { rule as ruleNoRealTimeRandomOrNetwork } from '../../test-isolation/no-real-time-random-or-network.mts';
import { rule as ruleNoRecursiveWalkPerVisitedNode } from '../../rules/repeated-work/visited-walks/no-recursive-walk-per-visited-node.mts';
import { rule as ruleNoReleaseOutsideFinally } from '../../rules/resources/release/no-release-outside-finally.mts';
import { rule as ruleNoRemoteCallInTransaction } from '../../rules/effects/no-remote-call-in-transaction.mts';
import { rule as ruleNoRemoteCallUnderLock } from '../../rules/effects/no-remote-call-under-lock.mts';
import { rule as ruleNoRepeatedCall } from '../../rules/repeated-work/repeated-calls/no-repeated-call.mts';
import { rule as ruleNoRepeatedKeyedScan } from '../../rules/repeated-work/keyed-scans/no-repeated-keyed-scan.mts';
import { rule as ruleNoRepeatedParsePerItem } from '../../rules/repeated-work/parses/no-repeated-parse-per-item.mts';
import { rule as ruleNoRepeatedStringLiteral } from '../../rules/literals/no-repeated-string-literal.mts';
import { rule as ruleNoReplacingCollectionMerge } from '../../rules/repeated-work/merges/no-replacing-collection-merge.mts';
import { rule as ruleNoRetryWithoutIdempotency } from '../../rules/writes/no-retry-without-idempotency.mts';
import { rule as ruleNoRouteWithoutAuth } from '../../rules/route-auth/no-route-without-auth.mts';
import { rule as ruleNoRuntimeExclusivePropsCheck } from '../../rules/react-props/no-runtime-exclusive-props-check.mts';
import { rule as ruleNoScanPerCallOverFixedCollection } from '../../rules/rebuilt-work/no-scan-per-call-over-fixed-collection.mts';
import { rule as ruleNoSecretInLog } from '../../rules/secrets/no-secret-in-log.mts';
import { rule as ruleNoSelfRecursion } from '../../rules/control/no-self-recursion.mts';
import { rule as ruleNoSendWithoutReturn } from '../../rules/handlers/fall-through/no-send-without-return.mts';
import { rule as ruleNoSequentialIndependentReads } from '../../rules/waterfalls/no-sequential-independent-reads.mts';
import { rule as ruleNoServerOrWorkerPerTest } from '../../rules/test-runtime/processes/no-server-or-worker-per-test.mts';
import { rule as ruleNoServiceLocator } from '../../rules/service-locator/no-service-locator.mts';
import { rule as ruleNoShadowedSpreadKey } from '../../rules/spreads/no-shadowed-spread-key.mts';
import { rule as ruleNoSharedStatefulRegex } from '../../rules/regex/no-shared-stateful-regex.mts';
import { rule as ruleNoSharedTempPathInTests } from '../../rules/test-runtime/temp-paths/no-shared-temp-path-in-tests.mts';
import { rule as ruleNoSharedTestState } from '../../test-quality/no-shared-test-state.mts';
import { rule as ruleNoShellStringCommand } from '../../rules/guards/no-shell-string-command.mts';
import { rule as ruleNoShrinkingWorklistJoin } from '../../rules/worklists/no-shrinking-worklist-join.mts';
import { rule as ruleNoSilentCatch } from '../../rules/errors/no-silent-catch.mts';
import { rule as ruleNoSingleFolderConfigLookup } from '../../rules/config/no-single-folder-config-lookup.mts';
import { rule as ruleNoSingleShapeManifestField } from '../../rules/manifests/no-single-shape-manifest-field.mts';
import { rule as ruleNoSingularAndPluralProp } from '../../rules/api-shape/no-singular-and-plural-prop.mts';
import { rule as ruleNoSlashOnlyRedirectGuard } from '../../rules/urls/requests/no-slash-only-redirect-guard.mts';
import { rule as ruleNoSqlStringBuilding } from '../../rules/security/sql/no-sql-string-building.mts';
import { rule as ruleNoStaleRetryAfterConflict } from '../../rules/writes/stale-retries/no-stale-retry-after-conflict.mts';
import { rule as ruleNoStatPerListedEntry } from '../../rules/repeated-work/listings/no-stat-per-listed-entry.mts';
import { rule as ruleNoStatusOnlySpawnCheck } from '../../rules/processes/results/no-status-only-spawn-check.mts';
import { rule as ruleNoStderrAsFailure } from '../../rules/processes/results/no-stderr-as-failure.mts';
import { rule as ruleNoStringAsRegex } from '../../rules/regex/no-string-as-regex.mts';
import { rule as ruleNoStringLengthAsByteCount } from '../../rules/byte-limits/no-string-length-as-byte-count.mts';
import { rule as ruleNoSubtreeSearchPerAncestor } from '../../rules/repeated-work/ancestors/no-subtree-search-per-ancestor.mts';
import { rule as ruleNoSurrogateSplittingCut } from '../../rules/text-truncation/no-surrogate-splitting-cut.mts';

export const partRules = {
  'no-lazy-relation-in-loop': ruleNoLazyRelationInLoop,
  'no-listen-on-all-interfaces': ruleNoListenOnAllInterfaces,
  'no-listing-order-in-assertions': ruleNoListingOrderInAssertions,
  'no-loaded-rows-saved-back': ruleNoLoadedRowsSavedBack,
  'no-local-time-zone': ruleNoLocalTimeZone,
  'no-log-and-rethrow': ruleNoLogAndRethrow,
  'no-lookup-as-presence': ruleNoLookupAsPresence,
  'no-lookup-per-element': ruleNoLookupPerElement,
  'no-loop-invariant-copy': ruleNoLoopInvariantCopy,
  'no-lossy-json-stringify': ruleNoLossyJsonStringify,
  'no-lossy-utf8-decode': ruleNoLossyUtf8Decode,
  'no-magic-numbers': ruleNoMagicNumbers,
  'no-malformed-query-text': ruleNoMalformedQueryText,
  'no-managed-resource-construction-outside-composition-roots':
    ruleNoManagedResourceConstructionOutsideCompositionRoots,
  'no-many-to-many-cascade-remove': ruleNoManyToManyCascadeRemove,
  'no-mapped-copy-for-single-pass': ruleNoMappedCopyForSinglePass,
  'no-mismatched-precondition-message': ruleNoMismatchedPreconditionMessage,
  'no-misplaced-middleware': ruleNoMisplacedMiddleware,
  'no-mocking-subject-under-test': ruleNoMockingSubjectUnderTest,
  'no-module-level-let': ruleNoModuleLevelLet,
  'no-module-level-mutable-state': ruleNoModuleLevelMutableState,
  'no-moving-image-in-tests': ruleNoMovingImageInTests,
  'no-multiple-collection-joins': ruleNoMultipleCollectionJoins,
  'no-mutating-method-in-domain': ruleNoMutatingMethodInDomain,
  'no-nan-only-check': ruleNoNanOnlyCheck,
  'no-negative-count': ruleNoNegativeCount,
  'no-newline-only-line-split': ruleNoNewlineOnlyLineSplit,
  'no-node-process-per-test': ruleNoNodeProcessPerTest,
  'no-non-latin1-header-value': ruleNoNonLatin1HeaderValue,
  'no-null': ruleNoNull,
  'no-null-branch-fall-through': ruleNoNullBranchFallThrough,
  'no-operand-depth-recursion': ruleNoOperandDepthRecursion,
  'no-operand-slip': ruleNoOperandSlip,
  'no-orm-query-logging': ruleNoOrmQueryLogging,
  'no-orm-schema-sync': ruleNoOrmSchemaSync,
  'no-overflowing-backoff': ruleNoOverflowingBackoff,
  'no-overlapping-typescript-programs': ruleNoOverlappingTypescriptPrograms,
  'no-package-lookup-per-item': ruleNoPackageLookupPerItem,
  'no-pair-generator-per-cell': ruleNoPairGeneratorPerCell,
  'no-parameter-mutation': ruleNoParameterMutation,
  'no-parse-held-across-project-read': ruleNoParseHeldAcrossProjectRead,
  'no-partial-output-assertion': ruleNoPartialOutputAssertion,
  'no-pattern-compiled-in-loop': ruleNoPatternCompiledInLoop,
  'no-per-call-debounce': ruleNoPerCallDebounce,
  'no-per-call-registration': ruleNoPerCallRegistration,
  'no-per-item-cache-growth': ruleNoPerItemCacheGrowth,
  'no-pipe-dropping-errors': ruleNoPipeDroppingErrors,
  'no-placeholder-implementation': ruleNoPlaceholderImplementation,
  'no-prefix-without-boundary': ruleNoPrefixWithoutBoundary,
  'no-presence-truthiness': ruleNoPresenceTruthiness,
  'no-process-access-outside-composition-root': ruleNoProcessAccessOutsideCompositionRoot,
  'no-process-globals-outside-main-guard': ruleNoProcessGlobalsOutsideMainGuard,
  'no-production-console': ruleNoProductionConsole,
  'no-production-imports-in-setup-files': ruleNoProductionImportsInSetupFiles,
  'no-promise-chain': ruleNoPromiseChain,
  'no-prototype-key-access': ruleNoPrototypeKeyAccess,
  'no-query-per-parent': ruleNoQueryPerParent,
  'no-raised-test-timeout': ruleNoRaisedTestTimeout,
  'no-raw-http-value': ruleNoRawHttpValue,
  'no-read-all-before-pass': ruleNoReadAllBeforePass,
  'no-real-time-random-or-network': ruleNoRealTimeRandomOrNetwork,
  'no-recursive-walk-per-visited-node': ruleNoRecursiveWalkPerVisitedNode,
  'no-release-outside-finally': ruleNoReleaseOutsideFinally,
  'no-remote-call-in-transaction': ruleNoRemoteCallInTransaction,
  'no-remote-call-under-lock': ruleNoRemoteCallUnderLock,
  'no-repeated-call': ruleNoRepeatedCall,
  'no-repeated-keyed-scan': ruleNoRepeatedKeyedScan,
  'no-repeated-parse-per-item': ruleNoRepeatedParsePerItem,
  'no-repeated-string-literal': ruleNoRepeatedStringLiteral,
  'no-replacing-collection-merge': ruleNoReplacingCollectionMerge,
  'no-retry-without-idempotency': ruleNoRetryWithoutIdempotency,
  'no-route-without-auth': ruleNoRouteWithoutAuth,
  'no-runtime-exclusive-props-check': ruleNoRuntimeExclusivePropsCheck,
  'no-scan-per-call-over-fixed-collection': ruleNoScanPerCallOverFixedCollection,
  'no-secret-in-log': ruleNoSecretInLog,
  'no-self-recursion': ruleNoSelfRecursion,
  'no-send-without-return': ruleNoSendWithoutReturn,
  'no-sequential-independent-reads': ruleNoSequentialIndependentReads,
  'no-server-or-worker-per-test': ruleNoServerOrWorkerPerTest,
  'no-service-locator': ruleNoServiceLocator,
  'no-shadowed-spread-key': ruleNoShadowedSpreadKey,
  'no-shared-stateful-regex': ruleNoSharedStatefulRegex,
  'no-shared-temp-path-in-tests': ruleNoSharedTempPathInTests,
  'no-shared-test-state': ruleNoSharedTestState,
  'no-shell-string-command': ruleNoShellStringCommand,
  'no-shrinking-worklist-join': ruleNoShrinkingWorklistJoin,
  'no-silent-catch': ruleNoSilentCatch,
  'no-single-folder-config-lookup': ruleNoSingleFolderConfigLookup,
  'no-single-shape-manifest-field': ruleNoSingleShapeManifestField,
  'no-singular-and-plural-prop': ruleNoSingularAndPluralProp,
  'no-slash-only-redirect-guard': ruleNoSlashOnlyRedirectGuard,
  'no-sql-string-building': ruleNoSqlStringBuilding,
  'no-stale-retry-after-conflict': ruleNoStaleRetryAfterConflict,
  'no-stat-per-listed-entry': ruleNoStatPerListedEntry,
  'no-status-only-spawn-check': ruleNoStatusOnlySpawnCheck,
  'no-stderr-as-failure': ruleNoStderrAsFailure,
  'no-string-as-regex': ruleNoStringAsRegex,
  'no-string-length-as-byte-count': ruleNoStringLengthAsByteCount,
  'no-subtree-search-per-ancestor': ruleNoSubtreeSearchPerAncestor,
  'no-surrogate-splitting-cut': ruleNoSurrogateSplittingCut,
};

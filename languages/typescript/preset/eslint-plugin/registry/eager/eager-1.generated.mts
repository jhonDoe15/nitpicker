import { rule as ruleBoundedContainerTeardown } from '../../rules/test-runtime/lifecycle/bounded-container-teardown.mts';
import { rule as ruleCognitiveComplexity } from '../../rules/analysis/cognitive-complexity.mts';
import { rule as ruleContainerPauseRequiresFinallyUnpause } from '../../rules/test-runtime/lifecycle/container-pause-requires-finally-unpause.mts';
import { rule as ruleContractInfrastructureType } from '../../rules/contracts/contract-infrastructure-type.mts';
import { rule as ruleEffectNoManualErrorTag } from '../../rules/effect/tags/effect-no-manual-error-tag.mts';
import { rule as ruleEffectNoManualTagComparison } from '../../rules/effect/tags/effect-no-manual-tag-comparison.mts';
import { rule as ruleEffectNoManualTaggedConstruction } from '../../rules/effect/tags/effect-no-manual-tagged-construction.mts';
import { rule as ruleEffectNoServiceConstructorImports } from '../../rules/effect/effect-no-service-constructor-imports.mts';
import { rule as ruleEffectPreferMatch } from '../../rules/effect/effect-prefer-match.mts';
import { rule as ruleExhaustiveUnionPredicate } from '../../rules/api-shape/exhaustive-union-predicate.mts';
import { rule as ruleFakeTimersRequireRestore } from '../../test-quality/fake-timers-require-restore.mts';
import { rule as ruleFileNameCasing } from '../../rules/naming/file-name-casing.mts';
import { rule as ruleHandlerEntityType } from '../../rules/handlers/handler-entity-type.mts';
import { rule as ruleHermeticGitInTests } from '../../rules/test-runtime/processes/hermetic-git-in-tests.mts';
import { rule as ruleHoverTestNeedsKeyboard } from '../../rules/react-tests/hover-test-needs-keyboard.mts';
import { rule as ruleIntegrationTestUsesApprovedHarness } from '../../rules/test-runtime/processes/integration-test-uses-approved-harness.mts';
import { rule as ruleNamingConvention } from '../../rules/wrapped/naming-convention.mts';
import { rule as ruleNoAccumulatingGroupSpread } from '../../rules/repeated-work/groups/no-accumulating-group-spread.mts';
import { rule as ruleNoAccumulatingSpread } from '../../rules/collections/no-accumulating-spread.mts';
import { rule as ruleNoAccumulatorConcat } from '../../rules/collections/no-accumulator-concat.mts';
import { rule as ruleNoAddOnlyCollection } from '../../rules/lifecycles/growth/no-add-only-collection.mts';
import { rule as ruleNoAggregatePackageForOneMember } from '../../rules/dependencies/no-aggregate-package-for-one-member.mts';
import { rule as ruleNoAllOrNothingBatch } from '../../rules/batches/no-all-or-nothing-batch.mts';
import { rule as ruleNoAmbiguousLookupKey } from '../../rules/lookup-keys/no-ambiguous-lookup-key.mts';
import { rule as ruleNoArraySpreadArguments } from '../../rules/collections/call-spreads/no-array-spread-arguments.mts';
import { rule as ruleNoAssertionInLoop } from '../../test-assertions/loop-assertions/no-assertion-in-loop.mts';
import { rule as ruleNoBlankNumberCoercion } from '../../rules/number-input/no-blank-number-coercion.mts';
import { rule as ruleNoBooleanFlagParameter } from '../../rules/flags/no-boolean-flag-parameter.mts';
import { rule as ruleNoBranchInCompositionRoot } from '../../rules/boundaries/no-branch-in-composition-root.mts';
import { rule as ruleNoBtoaOnRuntimeText } from '../../rules/encoding/no-btoa-on-runtime-text.mts';
import { rule as ruleNoBufferedGrowingOutput } from '../../rules/processes/output/no-buffered-growing-output.mts';
import { rule as ruleNoCacheAfterGuardFallback } from '../../rules/recursion/guards/no-cache-after-guard-fallback.mts';
import { rule as ruleNoCachePerInnerUnit } from '../../rules/rebuilt-work/no-cache-per-inner-unit.mts';
import { rule as ruleNoCacheWriteInTransaction } from '../../rules/transactions/cache-writes/no-cache-write-in-transaction.mts';
import { rule as ruleNoCachedRejection } from '../../rules/lifecycles/memo/no-cached-rejection.mts';
import { rule as ruleNoCaseMismatchedLookup } from '../../rules/lookups/no-case-mismatched-lookup.mts';
import { rule as ruleNoCaseMixedHeaderMerge } from '../../rules/urls/requests/no-case-mixed-header-merge.mts';
import { rule as ruleNoCaseSensitivePathCompare } from '../../rules/urls/paths/no-case-sensitive-path-compare.mts';
import { rule as ruleNoCheckThenWrite } from '../../rules/transactions/no-check-then-write.mts';
import { rule as ruleNoChildExitEvent } from '../../rules/processes/events/no-child-exit-event.mts';
import { rule as ruleNoChildWaitAfterLocalWork } from '../../rules/heavy-steps/no-child-wait-after-local-work.mts';
import { rule as ruleNoChunkwiseStreamText } from '../../rules/chunks/no-chunkwise-stream-text.mts';
import { rule as ruleNoCleanupSkippedOnFailure } from '../../rules/lifecycles/release/no-cleanup-skipped-on-failure.mts';
import { rule as ruleNoCollectedStreamRows } from '../../rules/streams/no-collected-stream-rows.mts';
import { rule as ruleNoComments } from '../../rules/modules/no-comments.mts';
import { rule as ruleNoCompatibilityShim } from '../../rules/signatures/no-compatibility-shim.mts';
import { rule as ruleNoConstantLookupInLoop } from '../../rules/repeated-work/constant-lookups/no-constant-lookup-in-loop.mts';
import { rule as ruleNoCopiedConstant } from '../../test-assertions/copied-constants/no-copied-constant.mts';
import { rule as ruleNoCopyPastedTests } from '../../test-quality/no-copy-pasted-tests.mts';
import { rule as ruleNoCostlyCollectionForm } from '../../rules/collections/costly-forms/no-costly-collection-form.mts';
import { rule as ruleNoDataloaderBatchMismatch } from '../../rules/dataloaders/no-dataloader-batch-mismatch.mts';
import { rule as ruleNoDecidedCondition } from '../../rules/decided/no-decided-condition.mts';
import { rule as ruleNoDefaultExport } from '../../rules/syntax/no-default-export.mts';
import { rule as ruleNoDepthOnlyWorklist } from '../../rules/worklists/no-depth-only-worklist.mts';
import { rule as ruleNoDevDependencyInProduction } from '../../rules/dependencies/no-dev-dependency-in-production.mts';
import { rule as ruleNoDirectoryPassingExistenceCheck } from '../../rules/urls/files/no-directory-passing-existence-check.mts';
import { rule as ruleNoDisabledTlsVerification } from '../../rules/security/tls/no-disabled-tls-verification.mts';
import { rule as ruleNoDoubleDecode } from '../../rules/urls/decoding/no-double-decode.mts';
import { rule as ruleNoDroppedDelegateResult } from '../../rules/delegation/no-dropped-delegate-result.mts';
import { rule as ruleNoDroppedLogArguments } from '../../rules/logging/no-dropped-log-arguments.mts';
import { rule as ruleNoDroppedSubscriptionHandle } from '../../rules/lifecycles/subscriptions/no-dropped-subscription-handle.mts';
import { rule as ruleNoDroppedTestCallback } from '../../test-assertions/dropped-callback/no-dropped-test-callback.mts';
import { rule as ruleNoDualWrite } from '../../rules/writes/no-dual-write.mts';
import { rule as ruleNoDynamicImportOfPath } from '../../rules/urls/paths/no-dynamic-import-of-path.mts';
import { rule as ruleNoEagerRelation } from '../../rules/persistence/no-eager-relation.mts';
import { rule as ruleNoEarlyWaitOnStartedWork } from '../../rules/waterfalls/no-early-wait-on-started-work.mts';
import { rule as ruleNoEmptyEverySignal } from '../../rules/empty-lists/no-empty-every-signal.mts';
import { rule as ruleNoErrorResponseWithoutStatus } from '../../rules/handlers/error-status/no-error-response-without-status.mts';
import { rule as ruleNoExpandingReplacementString } from '../../rules/patterns/replacements/no-expanding-replacement-string.mts';
import { rule as ruleNoExternalExecutablesInUnitTests } from '../../rules/test-runtime/processes/no-external-executables-in-unit-tests.mts';
import { rule as ruleNoFalsyDefault } from '../../rules/signatures/no-falsy-default.mts';
import { rule as ruleNoFalsyErrorCheck } from '../../rules/errors/falsy-errors/no-falsy-error-check.mts';
import { rule as ruleNoFilteredPositionalPairing } from '../../rules/repeated-work/pairings/no-filtered-positional-pairing.mts';
import { rule as ruleNoFirstTestChargedSetup } from '../../rules/test-runtime/lifecycle/no-first-test-charged-setup.mts';
import { rule as ruleNoFixedPortInTests } from '../../rules/test-runtime/ports/no-fixed-port-in-tests.mts';
import { rule as ruleNoFixedSleepSynchronization } from '../../rules/test-runtime/lifecycle/no-fixed-sleep-synchronization.mts';
import { rule as ruleNoFloatEqualityInTests } from '../../test-assertions/no-float-equality-in-tests.mts';
import { rule as ruleNoForwardingMethodAlias } from '../../rules/api-shape/no-forwarding-method-alias.mts';
import { rule as ruleNoForwardingWrapper } from '../../rules/api-shape/no-forwarding-wrapper.mts';
import { rule as ruleNoFullListForEarlyAnswer } from '../../rules/equal-forms/no-full-list-for-early-answer.mts';
import { rule as ruleNoGenericName } from '../../rules/naming/no-generic-name.mts';
import { rule as ruleNoGitRepositoryPerTest } from '../../rules/test-runtime/processes/no-git-repository-per-test.mts';
import { rule as ruleNoGrowingProcessArguments } from '../../rules/processes/arguments/no-growing-process-arguments.mts';
import { rule as ruleNoHandQuotedGeneratedCode } from '../../rules/generated-code/no-hand-quoted-generated-code.mts';
import { rule as ruleNoHandwrittenBoundaryGuard } from '../../rules/boundaries/no-handwritten-boundary-guard.mts';
import { rule as ruleNoHardcodedSecret } from '../../rules/secrets/no-hardcoded-secret.mts';
import { rule as ruleNoHeadCutErrorOutput } from '../../rules/processes/messages/no-head-cut-error-output.mts';
import { rule as ruleNoHostPortColonSplit } from '../../rules/host-splits/no-host-port-colon-split.mts';
import { rule as ruleNoInMemoryQuery } from '../../rules/queries/no-in-memory-query.mts';
import { rule as ruleNoInPresenceCheck } from '../../rules/presence/no-in-presence-check.mts';
import { rule as ruleNoIncompleteCacheKey } from '../../rules/caches/no-incomplete-cache-key.mts';
import { rule as ruleNoIncompleteEscaping } from '../../rules/escaping/no-incomplete-escaping.mts';
import { rule as ruleNoInconsistentComparator } from '../../rules/comparisons/no-inconsistent-comparator.mts';
import { rule as ruleNoIndexBoundOffByOne } from '../../rules/index-bounds/no-index-bound-off-by-one.mts';
import { rule as ruleNoInheritedGitEnvironment } from '../../rules/processes/repository/no-inherited-git-environment.mts';
import { rule as ruleNoInternalModuleMocks } from '../../rules/test-runtime/assertions/no-internal-module-mocks.mts';
import { rule as ruleNoInterpolatedLogMessage } from '../../rules/logging/interpolation/no-interpolated-log-message.mts';
import { rule as ruleNoIntervalPollingInTests } from '../../rules/test-runtime/lifecycle/no-interval-polling-in-tests.mts';
import { rule as ruleNoIoInLoop } from '../../rules/loops/no-io-in-loop.mts';
import { rule as ruleNoKeywordRegexOverSource } from '../../rules/source-text/no-keyword-regex-over-source.mts';

export const partRules = {
  'bounded-container-teardown': ruleBoundedContainerTeardown,
  'cognitive-complexity': ruleCognitiveComplexity,
  'container-pause-requires-finally-unpause': ruleContainerPauseRequiresFinallyUnpause,
  'contract-infrastructure-type': ruleContractInfrastructureType,
  'effect-no-manual-error-tag': ruleEffectNoManualErrorTag,
  'effect-no-manual-tag-comparison': ruleEffectNoManualTagComparison,
  'effect-no-manual-tagged-construction': ruleEffectNoManualTaggedConstruction,
  'effect-no-service-constructor-imports': ruleEffectNoServiceConstructorImports,
  'effect-prefer-match': ruleEffectPreferMatch,
  'exhaustive-union-predicate': ruleExhaustiveUnionPredicate,
  'fake-timers-require-restore': ruleFakeTimersRequireRestore,
  'file-name-casing': ruleFileNameCasing,
  'handler-entity-type': ruleHandlerEntityType,
  'hermetic-git-in-tests': ruleHermeticGitInTests,
  'hover-test-needs-keyboard': ruleHoverTestNeedsKeyboard,
  'integration-test-uses-approved-harness': ruleIntegrationTestUsesApprovedHarness,
  'naming-convention': ruleNamingConvention,
  'no-accumulating-group-spread': ruleNoAccumulatingGroupSpread,
  'no-accumulating-spread': ruleNoAccumulatingSpread,
  'no-accumulator-concat': ruleNoAccumulatorConcat,
  'no-add-only-collection': ruleNoAddOnlyCollection,
  'no-aggregate-package-for-one-member': ruleNoAggregatePackageForOneMember,
  'no-all-or-nothing-batch': ruleNoAllOrNothingBatch,
  'no-ambiguous-lookup-key': ruleNoAmbiguousLookupKey,
  'no-array-spread-arguments': ruleNoArraySpreadArguments,
  'no-assertion-in-loop': ruleNoAssertionInLoop,
  'no-blank-number-coercion': ruleNoBlankNumberCoercion,
  'no-boolean-flag-parameter': ruleNoBooleanFlagParameter,
  'no-branch-in-composition-root': ruleNoBranchInCompositionRoot,
  'no-btoa-on-runtime-text': ruleNoBtoaOnRuntimeText,
  'no-buffered-growing-output': ruleNoBufferedGrowingOutput,
  'no-cache-after-guard-fallback': ruleNoCacheAfterGuardFallback,
  'no-cache-per-inner-unit': ruleNoCachePerInnerUnit,
  'no-cache-write-in-transaction': ruleNoCacheWriteInTransaction,
  'no-cached-rejection': ruleNoCachedRejection,
  'no-case-mismatched-lookup': ruleNoCaseMismatchedLookup,
  'no-case-mixed-header-merge': ruleNoCaseMixedHeaderMerge,
  'no-case-sensitive-path-compare': ruleNoCaseSensitivePathCompare,
  'no-check-then-write': ruleNoCheckThenWrite,
  'no-child-exit-event': ruleNoChildExitEvent,
  'no-child-wait-after-local-work': ruleNoChildWaitAfterLocalWork,
  'no-chunkwise-stream-text': ruleNoChunkwiseStreamText,
  'no-cleanup-skipped-on-failure': ruleNoCleanupSkippedOnFailure,
  'no-collected-stream-rows': ruleNoCollectedStreamRows,
  'no-comments': ruleNoComments,
  'no-compatibility-shim': ruleNoCompatibilityShim,
  'no-constant-lookup-in-loop': ruleNoConstantLookupInLoop,
  'no-copied-constant': ruleNoCopiedConstant,
  'no-copy-pasted-tests': ruleNoCopyPastedTests,
  'no-costly-collection-form': ruleNoCostlyCollectionForm,
  'no-dataloader-batch-mismatch': ruleNoDataloaderBatchMismatch,
  'no-decided-condition': ruleNoDecidedCondition,
  'no-default-export': ruleNoDefaultExport,
  'no-depth-only-worklist': ruleNoDepthOnlyWorklist,
  'no-dev-dependency-in-production': ruleNoDevDependencyInProduction,
  'no-directory-passing-existence-check': ruleNoDirectoryPassingExistenceCheck,
  'no-disabled-tls-verification': ruleNoDisabledTlsVerification,
  'no-double-decode': ruleNoDoubleDecode,
  'no-dropped-delegate-result': ruleNoDroppedDelegateResult,
  'no-dropped-log-arguments': ruleNoDroppedLogArguments,
  'no-dropped-subscription-handle': ruleNoDroppedSubscriptionHandle,
  'no-dropped-test-callback': ruleNoDroppedTestCallback,
  'no-dual-write': ruleNoDualWrite,
  'no-dynamic-import-of-path': ruleNoDynamicImportOfPath,
  'no-eager-relation': ruleNoEagerRelation,
  'no-early-wait-on-started-work': ruleNoEarlyWaitOnStartedWork,
  'no-empty-every-signal': ruleNoEmptyEverySignal,
  'no-error-response-without-status': ruleNoErrorResponseWithoutStatus,
  'no-expanding-replacement-string': ruleNoExpandingReplacementString,
  'no-external-executables-in-unit-tests': ruleNoExternalExecutablesInUnitTests,
  'no-falsy-default': ruleNoFalsyDefault,
  'no-falsy-error-check': ruleNoFalsyErrorCheck,
  'no-filtered-positional-pairing': ruleNoFilteredPositionalPairing,
  'no-first-test-charged-setup': ruleNoFirstTestChargedSetup,
  'no-fixed-port-in-tests': ruleNoFixedPortInTests,
  'no-fixed-sleep-synchronization': ruleNoFixedSleepSynchronization,
  'no-float-equality-in-tests': ruleNoFloatEqualityInTests,
  'no-forwarding-method-alias': ruleNoForwardingMethodAlias,
  'no-forwarding-wrapper': ruleNoForwardingWrapper,
  'no-full-list-for-early-answer': ruleNoFullListForEarlyAnswer,
  'no-generic-name': ruleNoGenericName,
  'no-git-repository-per-test': ruleNoGitRepositoryPerTest,
  'no-growing-process-arguments': ruleNoGrowingProcessArguments,
  'no-hand-quoted-generated-code': ruleNoHandQuotedGeneratedCode,
  'no-handwritten-boundary-guard': ruleNoHandwrittenBoundaryGuard,
  'no-hardcoded-secret': ruleNoHardcodedSecret,
  'no-head-cut-error-output': ruleNoHeadCutErrorOutput,
  'no-host-port-colon-split': ruleNoHostPortColonSplit,
  'no-in-memory-query': ruleNoInMemoryQuery,
  'no-in-presence-check': ruleNoInPresenceCheck,
  'no-incomplete-cache-key': ruleNoIncompleteCacheKey,
  'no-incomplete-escaping': ruleNoIncompleteEscaping,
  'no-inconsistent-comparator': ruleNoInconsistentComparator,
  'no-index-bound-off-by-one': ruleNoIndexBoundOffByOne,
  'no-inherited-git-environment': ruleNoInheritedGitEnvironment,
  'no-internal-module-mocks': ruleNoInternalModuleMocks,
  'no-interpolated-log-message': ruleNoInterpolatedLogMessage,
  'no-interval-polling-in-tests': ruleNoIntervalPollingInTests,
  'no-io-in-loop': ruleNoIoInLoop,
  'no-keyword-regex-over-source': ruleNoKeywordRegexOverSource,
};

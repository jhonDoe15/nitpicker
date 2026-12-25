import { rule as ruleReactNoRandomKey } from '../../rules/react/render/react-no-random-key.mts';
import { rule as ruleReactNoRenderSideEffect } from '../../rules/react/purity/react-no-render-side-effect.mts';
import { rule as ruleReactNoStaleStateUpdate } from '../../rules/react/state/react-no-stale-state-update.mts';
import { rule as ruleReactNoUncachedUsePromise } from '../../rules/react/purity/react-no-uncached-use-promise.mts';
import { rule as ruleReactNoUnstableHookDependency } from '../../rules/react/hook-values/react-no-unstable-hook-dependency.mts';
import { rule as ruleReactNoUnstableMemoProps } from '../../rules/react/memo-props/react-no-unstable-memo-props.mts';
import { rule as ruleReactNoUnstableSelectorResult } from '../../rules/react/stores/react-no-unstable-selector-result.mts';
import { rule as ruleReactNoUnstableStoreSubscribe } from '../../rules/react/stores/react-no-unstable-store-subscribe.mts';
import { rule as ruleReactPureStateUpdater } from '../../rules/react/state/react-pure-state-updater.mts';
import { rule as ruleReactSingleStylingApproach } from '../../rules/react/react-single-styling-approach.mts';
import { rule as ruleReactTestNoImplementationDetails } from '../../rules/react-tests/react-test-no-implementation-details.mts';
import { rule as ruleReleaseListenersOnClose } from '../../rules/lifecycles/handles/release-listeners-on-close.mts';
import { rule as ruleReportModuleLoadEffects } from '../../rules/modules/report-module-load-effects.mts';
import { rule as ruleRequireAbortSignalForwarding } from '../../rules/cancellation/abort-signal/require-abort-signal-forwarding.mts';
import { rule as ruleRequireAtomicUpdates } from '../../rules/wrapped/require-atomic-updates.mts';
import { rule as ruleRequireClientTimeout } from '../../rules/clients/require-client-timeout.mts';
import { rule as ruleRequireCompilerFileName } from '../../rules/compiler-api/require-compiler-file-name.mts';
import { rule as ruleRequireErrorListener } from '../../rules/events/require-error-listener.mts';
import { rule as ruleRequireGoCollectorSetting } from '../../rules/child-heaps/require-go-collector-setting.mts';
import { rule as ruleRequireHttpTimeout } from '../../rules/security/http/require-http-timeout.mts';
import { rule as ruleRequireJvmHeapGoal } from '../../rules/child-heaps/require-jvm-heap-goal.mts';
import { rule as ruleRequireMovedTsconfigTypeRoots } from '../../rules/temp-staging/require-moved-tsconfig-type-roots.mts';
import { rule as ruleRequireProcessTimeout } from '../../rules/processes/require-process-timeout.mts';
import { rule as ruleRequirePromiseReject } from '../../rules/promises/executors/require-promise-reject.mts';
import { rule as ruleRequireReadableSpacing } from '../../rules/spacing/require-readable-spacing.mts';
import { rule as ruleRequireStagedParentNodeModules } from '../../rules/temp-staging/require-staged-parent-node-modules.mts';
import { rule as ruleRequireTestProcessTimeout } from '../../rules/test-runtime/processes/timeouts/require-test-process-timeout.mts';
import { rule as ruleRequireTreeSitterErrorCheck } from '../../rules/tree-sitter/require-tree-sitter-error-check.mts';
import { rule as ruleReusableObjectPerCall } from '../../rules/reuse/reusable-object-per-call.mts';
import { rule as ruleSettlePendingOnClose } from '../../rules/lifecycles/pending/settle-pending-on-close.mts';
import { rule as ruleShorterBooleanLogic } from '../../rules/control/shorter-boolean-logic.mts';
import { rule as ruleSimplerBooleanLogic } from '../../rules/control/simpler-boolean-logic.mts';
import { rule as ruleStrictBooleanExpressions } from '../../rules/wrapped/strict-boolean-expressions.mts';
import { rule as ruleStructuredCatchLogging } from '../../rules/errors/structured-catch-logging.mts';
import { rule as ruleTestMustUseProductionRuntime } from '../../rules/test-runtime/assertions/test-must-use-production-runtime.mts';
import { rule as ruleTestTsconfigPinsLibAndTypes } from '../../rules/test-runtime/types/test-tsconfig-pins-lib-and-types.mts';
import { rule as ruleTimeUnitMismatch } from '../../rules/time/units/time-unit-mismatch.mts';
import { rule as ruleTimeoutAbandonsOperation } from '../../rules/async/timeout-abandons-operation.mts';
import { rule as ruleUnboundedFanOut } from '../../rules/concurrency/unbounded-fan-out.mts';
import { rule as ruleUnboundedReactiveFanOut } from '../../rules/concurrency/reactive/unbounded-reactive-fan-out.mts';
import { rule as ruleUntestedRoundTrip } from '../../rules/round-trips/untested-round-trip.mts';

export const partRules = {
  'react-no-random-key': ruleReactNoRandomKey,
  'react-no-render-side-effect': ruleReactNoRenderSideEffect,
  'react-no-stale-state-update': ruleReactNoStaleStateUpdate,
  'react-no-uncached-use-promise': ruleReactNoUncachedUsePromise,
  'react-no-unstable-hook-dependency': ruleReactNoUnstableHookDependency,
  'react-no-unstable-memo-props': ruleReactNoUnstableMemoProps,
  'react-no-unstable-selector-result': ruleReactNoUnstableSelectorResult,
  'react-no-unstable-store-subscribe': ruleReactNoUnstableStoreSubscribe,
  'react-pure-state-updater': ruleReactPureStateUpdater,
  'react-single-styling-approach': ruleReactSingleStylingApproach,
  'react-test-no-implementation-details': ruleReactTestNoImplementationDetails,
  'release-listeners-on-close': ruleReleaseListenersOnClose,
  'report-module-load-effects': ruleReportModuleLoadEffects,
  'require-abort-signal-forwarding': ruleRequireAbortSignalForwarding,
  'require-atomic-updates': ruleRequireAtomicUpdates,
  'require-client-timeout': ruleRequireClientTimeout,
  'require-compiler-file-name': ruleRequireCompilerFileName,
  'require-error-listener': ruleRequireErrorListener,
  'require-go-collector-setting': ruleRequireGoCollectorSetting,
  'require-http-timeout': ruleRequireHttpTimeout,
  'require-jvm-heap-goal': ruleRequireJvmHeapGoal,
  'require-moved-tsconfig-type-roots': ruleRequireMovedTsconfigTypeRoots,
  'require-process-timeout': ruleRequireProcessTimeout,
  'require-promise-reject': ruleRequirePromiseReject,
  'require-readable-spacing': ruleRequireReadableSpacing,
  'require-staged-parent-node-modules': ruleRequireStagedParentNodeModules,
  'require-test-process-timeout': ruleRequireTestProcessTimeout,
  'require-tree-sitter-error-check': ruleRequireTreeSitterErrorCheck,
  'reusable-object-per-call': ruleReusableObjectPerCall,
  'settle-pending-on-close': ruleSettlePendingOnClose,
  'shorter-boolean-logic': ruleShorterBooleanLogic,
  'simpler-boolean-logic': ruleSimplerBooleanLogic,
  'strict-boolean-expressions': ruleStrictBooleanExpressions,
  'structured-catch-logging': ruleStructuredCatchLogging,
  'test-must-use-production-runtime': ruleTestMustUseProductionRuntime,
  'test-tsconfig-pins-lib-and-types': ruleTestTsconfigPinsLibAndTypes,
  'time-unit-mismatch': ruleTimeUnitMismatch,
  'timeout-abandons-operation': ruleTimeoutAbandonsOperation,
  'unbounded-fan-out': ruleUnboundedFanOut,
  'unbounded-reactive-fan-out': ruleUnboundedReactiveFanOut,
  'untested-round-trip': ruleUntestedRoundTrip,
};

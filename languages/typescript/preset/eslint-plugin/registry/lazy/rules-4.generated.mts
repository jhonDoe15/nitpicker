type RuleLoaders = Readonly<Record<string, () => Promise<{ readonly rule: unknown }>>>;

export const partLoaders: RuleLoaders = {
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
  'release-listeners-on-close': () =>
    import('../../rules/lifecycles/handles/release-listeners-on-close.mts'),
  'report-module-load-effects': () => import('../../rules/modules/report-module-load-effects.mts'),
  'require-abort-signal-forwarding': () =>
    import('../../rules/cancellation/abort-signal/require-abort-signal-forwarding.mts'),
  'require-atomic-updates': () => import('../../rules/wrapped/require-atomic-updates.mts'),
  'require-client-timeout': () => import('../../rules/clients/require-client-timeout.mts'),
  'require-compiler-file-name': () =>
    import('../../rules/compiler-api/require-compiler-file-name.mts'),
  'require-error-listener': () => import('../../rules/events/require-error-listener.mts'),
  'require-go-collector-setting': () =>
    import('../../rules/child-heaps/require-go-collector-setting.mts'),
  'require-http-timeout': () => import('../../rules/security/http/require-http-timeout.mts'),
  'require-jvm-heap-goal': () => import('../../rules/child-heaps/require-jvm-heap-goal.mts'),
  'require-moved-tsconfig-type-roots': () =>
    import('../../rules/temp-staging/require-moved-tsconfig-type-roots.mts'),
  'require-process-timeout': () => import('../../rules/processes/require-process-timeout.mts'),
  'require-promise-reject': () =>
    import('../../rules/promises/executors/require-promise-reject.mts'),
  'require-readable-spacing': () => import('../../rules/spacing/require-readable-spacing.mts'),
  'require-staged-parent-node-modules': () =>
    import('../../rules/temp-staging/require-staged-parent-node-modules.mts'),
  'require-test-process-timeout': () =>
    import('../../rules/test-runtime/processes/timeouts/require-test-process-timeout.mts'),
  'require-tree-sitter-error-check': () =>
    import('../../rules/tree-sitter/require-tree-sitter-error-check.mts'),
  'reusable-object-per-call': () => import('../../rules/reuse/reusable-object-per-call.mts'),
  'settle-pending-on-close': () =>
    import('../../rules/lifecycles/pending/settle-pending-on-close.mts'),
  'shorter-boolean-logic': () => import('../../rules/control/shorter-boolean-logic.mts'),
  'simpler-boolean-logic': () => import('../../rules/control/simpler-boolean-logic.mts'),
  'strict-boolean-expressions': () => import('../../rules/wrapped/strict-boolean-expressions.mts'),
  'structured-catch-logging': () => import('../../rules/errors/structured-catch-logging.mts'),
  'test-must-use-production-runtime': () =>
    import('../../rules/test-runtime/assertions/test-must-use-production-runtime.mts'),
  'test-tsconfig-pins-lib-and-types': () =>
    import('../../rules/test-runtime/types/test-tsconfig-pins-lib-and-types.mts'),
  'time-unit-mismatch': () => import('../../rules/time/units/time-unit-mismatch.mts'),
  'timeout-abandons-operation': () => import('../../rules/async/timeout-abandons-operation.mts'),
  'unbounded-fan-out': () => import('../../rules/concurrency/unbounded-fan-out.mts'),
  'unbounded-reactive-fan-out': () =>
    import('../../rules/concurrency/reactive/unbounded-reactive-fan-out.mts'),
  'untested-round-trip': () => import('../../rules/round-trips/untested-round-trip.mts'),
};

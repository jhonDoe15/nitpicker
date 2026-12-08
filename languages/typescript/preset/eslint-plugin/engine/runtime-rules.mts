import type { EngineRule } from './typed/rule-facts.mts';

export const RUNTIME_ENGINE_RULES: readonly (readonly [string, EngineRule])[] = [
<<<<<<< HEAD
  ['no-buffered-growing-output', {}],
=======
  ['no-child-exit-event', {}],
>>>>>>> 9e6891af (Run the child process timeout and exit event rules on the engine)
  ['no-child-wait-after-local-work', {}],
  ['no-cleanup-skipped-on-failure', {}],
  ['no-growing-process-arguments', {}],
  ['no-head-cut-error-output', {}],
  ['no-overflowing-backoff', {}],
  ['no-per-call-debounce', {}],
  ['no-per-call-registration', {}],
  ['no-release-outside-finally', {}],
  ['no-status-only-spawn-check', {}],
  ['no-stderr-as-failure', {}],
  ['no-task-outliving-resource', {}],
  ['no-time-only-unique-name', {}],
  ['no-uncleared-timeout', {}],
  ['no-unclosed-file-descriptor', {}],
  ['no-unguarded-option-list', {}],
  ['no-unguarded-registry-delete', {}],
  ['no-use-after-await-when-disposed', {}],
  ['no-utc-date-as-local-date', {}],
  ['no-wrapper-only-timeout', {}],
  ['release-listeners-on-close', {}],
  ['require-go-collector-setting', {}],
  ['require-jvm-heap-goal', {}],
  ['require-process-timeout', {}],
];

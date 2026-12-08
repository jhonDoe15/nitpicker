import type { EngineRule } from './typed/rule-facts.mts';

export const RUNTIME_ENGINE_RULES: readonly (readonly [string, EngineRule])[] = [
  ['no-cleanup-skipped-on-failure', {}],
  ['no-growing-process-arguments', {}],
  ['no-head-cut-error-output', {}],
  ['no-overflowing-backoff', {}],
  ['no-release-outside-finally', {}],
  ['no-uncleared-timeout', {}],
  ['no-unguarded-registry-delete', {}],
  ['no-per-call-registration', {}],
  ['no-per-call-debounce', {}],
  ['release-listeners-on-close', {}],
  ['no-task-outliving-resource', {}],
  ['no-unclosed-file-descriptor', {}],
  ['no-use-after-await-when-disposed', {}],
  ['no-time-only-unique-name', {}],
  ['no-utc-date-as-local-date', {}],
];

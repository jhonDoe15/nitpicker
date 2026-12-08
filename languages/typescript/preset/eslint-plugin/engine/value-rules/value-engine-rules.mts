import type { EngineRule } from '../typed/rule-facts.mts';

export const VALUE_ENGINE_RULES: readonly (readonly [string, EngineRule])[] = [
  ['no-host-port-colon-split', {}],
  ['no-newline-only-line-split', {}],
  ['no-string-length-as-byte-count', {}],
  ['no-surrogate-splitting-cut', {}],
  ['no-truncating-pair-split', {}],
  ['no-truncating-split-limit', {}],
];

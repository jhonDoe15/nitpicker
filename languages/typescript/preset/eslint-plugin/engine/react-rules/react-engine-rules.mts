import type { EngineRule } from '../typed/rule-facts.mts';

export const REACT_ENGINE_RULES: readonly (readonly [string, EngineRule])[] = [
  ['react-no-stale-state-update', {}],
  ['react-pure-state-updater', {}],
];

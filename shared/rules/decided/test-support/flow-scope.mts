import { memo } from '../typed/memo.mts';
import type { Flow, FlowScope } from '../typed/decided-types.mts';

export function flowScope(overrides: Partial<FlowScope> = {}): FlowScope {
  return {
    integers: new Set(),
    looseBooleans: false,
    unbounded: false,
    kotlin: false,
    references: false,
    shadowed: new Set(),
    go: false,
    remainders: false,
    types: new Map(),
    enums: new Set(),
    ...overrides,
  };
}

export function flowOf(overrides: Partial<FlowScope> = {}): Flow {
  return {
    scope: flowScope(overrides),
    mutable: new Set(),
    effects: memo(),
    views: memo(),
    stable: new Set(),
    seen: new WeakSet(),
  };
}

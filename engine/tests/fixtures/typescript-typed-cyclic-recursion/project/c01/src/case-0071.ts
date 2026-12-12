import type { Route, Shape } from './store';
export function f(e: Error): number { return e.cause instanceof Error ? f(e.cause) : 0; }

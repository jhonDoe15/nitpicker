import type { Route, Shape } from './store';
export function f(r: { cause?: { cause?: unknown } }): number { return r.cause ? f(r.cause as { cause?: unknown }) : 0; }

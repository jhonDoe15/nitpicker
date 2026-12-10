import type { Route, Shape } from './store';
export function f(error: unknown): number { return error instanceof Error ? 1 + f(error.cause as any) : 0; }

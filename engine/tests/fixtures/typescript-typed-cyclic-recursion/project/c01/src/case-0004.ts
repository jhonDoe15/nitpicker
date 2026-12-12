import type { Route, Shape } from './store';
export function names(error: unknown): string[] { return error instanceof Error ? [error.message] : []; }

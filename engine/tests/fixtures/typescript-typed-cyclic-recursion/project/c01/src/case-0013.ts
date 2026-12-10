import type { Route, Shape } from './store';
export function collect(error: unknown): string[] { return error instanceof Error ? [error.message, ...collect(error.cause)] : []; }
